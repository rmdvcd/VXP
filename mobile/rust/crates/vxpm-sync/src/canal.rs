// SYN-04, SYN-06, SEC-04, SEC-07
//! `CanalCifrado` sobre TCP con *frames* length-prefixed (`XChaCha20-Poly1305`).
//! El transporte relay heredado se conserva solo como API deshabilitada.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use vxpm_core::{AppResult, Hex, VXPMError};
use vxpm_crypto::{
    hash_con_dominio, llenar_aleatorio, Aead, ClaveAead, ClavePublicaEd25519, FirmaEd25519,
    NonceAead, Signer, LONGITUD_CLAVE_ED25519, LONGITUD_FIRMA_ED25519,
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq as _;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::qr::IdentidadSync;

/// Tamaño máximo de una trama TCP cifrada (4 MiB, suficiente para `CopiaBaseSync`).
pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

/// Tipo de trama: mensaje de handshake en claro autenticado.
const TIPO_HANDSHAKE: u8 = 0x01;

/// Tipo de trama: carga útil cifrada AEAD (`XChaCha20-Poly1305`).
const TIPO_DATOS_AEAD: u8 = 0x02;

/// Tipo de trama: cierre ordenado de sesión.
const TIPO_CIERRE: u8 = 0x03;

/// Dominio para prueba de conocimiento del secreto compartido (sin enviarlo plano).
const DOMINIO_PRUEBA_SECRETO: &[u8] = b"VXPM-SYNC-PROOF-V1";

/// Dominio de firma del `ClientHello`.
const DOMINIO_FIRMA_CLIENTE: &[u8] = b"VXPM-SYNC-CH-V1";

/// Dominio de firma del `ServerHello`.
const DOMINIO_FIRMA_SERVIDOR: &[u8] = b"VXPM-SYNC-SH-V1";

/// Timeout por defecto de lectura/escritura en sockets de sync.
const TIMEOUT_SOCKET: Duration = Duration::from_secs(10);

/// Claves efímeras de sesión en memoria (`SEC-04`), limpiadas al cerrar el canal.
#[derive(ZeroizeOnDrop)]
struct ClavesSesion {
    tx: ClaveAead,
    rx: ClaveAead,
    sal_tx: [u8; 16],
    sal_rx: [u8; 16],
    dir_tx: u8,
    dir_rx: u8,
    seq_tx: u64,
    seq_rx: u64,
}

impl ClavesSesion {
    fn derivar(
        secreto: &[u8; 32],
        nonce_c: &[u8; 24],
        nonce_s: &[u8; 24],
        pub_prin: &[u8; 32],
        pub_sec: &[u8; 32],
        es_cliente: bool,
    ) -> Self {
        let mut mat = Vec::with_capacity(32 + 24 + 24 + 32 + 32);
        mat.extend_from_slice(secreto);
        mat.extend_from_slice(nonce_c);
        mat.extend_from_slice(nonce_s);
        mat.extend_from_slice(pub_prin);
        mat.extend_from_slice(pub_sec);

        let k_c2s = hash_con_dominio(b"VXPM-SYNC-KEY-C2S-V1", &mat);
        let k_s2c = hash_con_dominio(b"VXPM-SYNC-KEY-S2C-V1", &mat);
        let s_c2s = hash_con_dominio(b"VXPM-SYNC-SALT-C2S-V1", &mat);
        let s_s2c = hash_con_dominio(b"VXPM-SYNC-SALT-S2C-V1", &mat);
        mat.zeroize();

        let mut sal_c2s = [0_u8; 16];
        sal_c2s.copy_from_slice(&s_c2s.como_bytes()[..16]);
        let mut sal_s2c = [0_u8; 16];
        sal_s2c.copy_from_slice(&s_s2c.como_bytes()[..16]);

        if es_cliente {
            Self {
                tx: ClaveAead::desde_bytes(*k_c2s.como_bytes()),
                rx: ClaveAead::desde_bytes(*k_s2c.como_bytes()),
                sal_tx: sal_c2s,
                sal_rx: sal_s2c,
                dir_tx: 0x01,
                dir_rx: 0x02,
                seq_tx: 0,
                seq_rx: 0,
            }
        } else {
            Self {
                tx: ClaveAead::desde_bytes(*k_s2c.como_bytes()),
                rx: ClaveAead::desde_bytes(*k_c2s.como_bytes()),
                sal_tx: sal_s2c,
                sal_rx: sal_c2s,
                dir_tx: 0x02,
                dir_rx: 0x01,
                seq_tx: 0,
                seq_rx: 0,
            }
        }
    }

    fn nonce_y_aad(sal: &[u8; 16], dir: u8, seq: u64, tipo: u8) -> (NonceAead, [u8; 22]) {
        let mut n = [0_u8; 24];
        n[..16].copy_from_slice(sal);
        n[16..24].copy_from_slice(&seq.to_be_bytes());
        let mut aad = [0_u8; 22];
        aad[..12].copy_from_slice(b"MVX-FRAME-V1");
        aad[12] = dir;
        aad[13..21].copy_from_slice(&seq.to_be_bytes());
        aad[21] = tipo;
        (NonceAead::desde_bytes(n), aad)
    }
}

/// Datos autenticados del par remoto obtenidos durante el handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerAutenticado {
    /// Identificador del dispositivo remoto.
    pub dispositivo_id: String,
    /// Local solicitado/asignado.
    pub local_id: String,
    /// Clave pública `Ed25519` verificada (64 hex).
    pub clave_publica_hex: String,
    /// Nombre sugerido del empleado (en primer emparejamiento).
    pub nombre_empleado: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ClientHello {
    v: u16,
    dispositivo_id: String,
    local_id: String,
    nombre_empleado: Option<String>,
    clave_pub_hex: String,
    nonce_cliente_hex: String,
    prueba_secreto_hex: String,
    firma_hex: String,
}

#[derive(Serialize, Deserialize)]
struct ServerHello {
    v: u16,
    principal_device_id: String,
    principal_pub_hex: String,
    nonce_servidor_hex: String,
    prueba_servidor_hex: String,
    firma_hex: String,
}

/// Canal cifrado TCP bidireccional con tramas *length-prefixed* (`SYN-06`, `SEC-04`).
pub struct CanalCifrado<S: Read + Write> {
    stream: S,
    claves: ClavesSesion,
    peer: PeerAutenticado,
    cerrado: bool,
}

impl<S: Read + Write> CanalCifrado<S> {
    /// Inicia handshake como cliente (`Secundaria`) con `secreto_compartido` de 32 bytes.
    pub fn handshake_cliente(
        mut stream: S,
        identidad_sec: &IdentidadSync,
        dispositivo_id: &str,
        local_id: &str,
        nombre_empleado: Option<&str>,
        principal_pub_esperada: &ClavePublicaEd25519,
        secreto_compartido: &[u8; 32],
    ) -> AppResult<Self> {
        let mut nonce_c = [0_u8; 24];
        llenar_aleatorio(&mut nonce_c)?;
        let pub_sec = identidad_sec.clave_publica();
        let pub_sec_hex = Hex::codificar(pub_sec.como_bytes());

        let prueba_c = calcular_prueba(secreto_compartido, &nonce_c, dispositivo_id, local_id);
        let msg_c = bytes_firma_cliente(
            dispositivo_id,
            local_id,
            pub_sec.como_bytes(),
            &nonce_c,
            &prueba_c,
        );
        let firma_c = identidad_sec.firmar(&msg_c);

        let hello = ClientHello {
            v: 1,
            dispositivo_id: dispositivo_id.to_owned(),
            local_id: local_id.to_owned(),
            nombre_empleado: nombre_empleado.map(ToOwned::to_owned),
            clave_pub_hex: pub_sec_hex,
            nonce_cliente_hex: Hex::codificar(&nonce_c),
            prueba_secreto_hex: Hex::codificar(&prueba_c),
            firma_hex: Hex::codificar(firma_c.como_bytes()),
        };
        let hello_bytes =
            serde_json::to_vec(&hello).map_err(|_| VXPMError::SyncHandshakeFallido)?;
        escribir_frame_crudo(&mut stream, TIPO_HANDSHAKE, &hello_bytes)?;

        let (tipo, resp_bytes) = leer_frame_crudo(&mut stream)?;
        if tipo != TIPO_HANDSHAKE {
            return Err(VXPMError::SyncHandshakeFallido);
        }
        let srv_res = serde_json::from_slice::<ServerHello>(&resp_bytes);
        let srv = srv_res.map_err(|_| VXPMError::SyncHandshakeFallido)?;
        if srv.v != 1 {
            return Err(VXPMError::SyncHandshakeFallido);
        }
        let srv_pub_bytes = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(&srv.principal_pub_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        if !bool::from(srv_pub_bytes.ct_eq(principal_pub_esperada.como_bytes())) {
            return Err(VXPMError::SyncHandshakeFallido);
        }
        let nonce_s = Hex::decodificar_fijo::<24>(&srv.nonce_servidor_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        let prueba_s = Hex::decodificar_fijo::<32>(&srv.prueba_servidor_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        let prueba_s_esp = calcular_prueba(
            secreto_compartido,
            &nonce_s,
            &srv.principal_device_id,
            local_id,
        );
        if !bool::from(prueba_s.ct_eq(&prueba_s_esp)) {
            return Err(VXPMError::SyncHandshakeFallido);
        }
        let firma_s_bytes = Hex::decodificar_fijo::<LONGITUD_FIRMA_ED25519>(&srv.firma_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        let msg_s = bytes_firma_servidor(
            &srv.principal_device_id,
            &nonce_c,
            &nonce_s,
            dispositivo_id,
            local_id,
            &prueba_s,
        );
        Signer::verify(
            principal_pub_esperada,
            &msg_s,
            &FirmaEd25519::desde_bytes(firma_s_bytes),
        )
        .map_err(|_| VXPMError::SyncHandshakeFallido)?;

        let claves = ClavesSesion::derivar(
            secreto_compartido,
            &nonce_c,
            &nonce_s,
            principal_pub_esperada.como_bytes(),
            pub_sec.como_bytes(),
            true,
        );
        Ok(Self {
            stream,
            claves,
            peer: PeerAutenticado {
                dispositivo_id: srv.principal_device_id,
                local_id: local_id.to_owned(),
                clave_publica_hex: srv.principal_pub_hex,
                nombre_empleado: None,
            },
            cerrado: false,
        })
    }

    /// Acepta handshake como servidor (`Principal`), resolviendo secretos válidos con `resolver`.
    ///
    /// `resolver` recibe `(dispositivo_id, local_id, clave_pub_hex)` y devuelve los secretos
    /// candidatos (secreto de vinculación guardado y/o tokens QR efímeros activos).
    pub fn handshake_servidor<F>(
        mut stream: S,
        identidad_principal: &IdentidadSync,
        principal_device_id: &str,
        resolver: F,
    ) -> AppResult<Self>
    where
        F: FnOnce(&str, &str, &str) -> AppResult<Vec<[u8; 32]>>,
    {
        let (tipo, req_bytes) = leer_frame_crudo(&mut stream)?;
        if tipo != TIPO_HANDSHAKE {
            return Err(VXPMError::SyncHandshakeFallido);
        }
        let cli: ClientHello =
            serde_json::from_slice(&req_bytes).map_err(|_| VXPMError::SyncHandshakeFallido)?;
        if cli.v != 1 || cli.dispositivo_id.trim().is_empty() || cli.local_id.trim().is_empty() {
            return Err(VXPMError::SyncHandshakeFallido);
        }
        let pub_bytes = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(&cli.clave_pub_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        let pub_cli = ClavePublicaEd25519::desde_bytes(pub_bytes)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        let nonce_c = Hex::decodificar_fijo::<24>(&cli.nonce_cliente_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        let prueba_c = Hex::decodificar_fijo::<32>(&cli.prueba_secreto_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;
        let firma_c_bytes = Hex::decodificar_fijo::<LONGITUD_FIRMA_ED25519>(&cli.firma_hex)
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;

        let msg_c = bytes_firma_cliente(
            &cli.dispositivo_id,
            &cli.local_id,
            &pub_bytes,
            &nonce_c,
            &prueba_c,
        );
        Signer::verify(&pub_cli, &msg_c, &FirmaEd25519::desde_bytes(firma_c_bytes))
            .map_err(|_| VXPMError::SyncHandshakeFallido)?;

        let mut candidatos = resolver(&cli.dispositivo_id, &cli.local_id, &cli.clave_pub_hex)?;
        let mut secreto_ok: Option<[u8; 32]> = None;
        for cand in &candidatos {
            let esp = calcular_prueba(cand, &nonce_c, &cli.dispositivo_id, &cli.local_id);
            if bool::from(esp.ct_eq(&prueba_c)) {
                secreto_ok = Some(*cand);
                break;
            }
        }
        for cand in &mut candidatos {
            cand.zeroize();
        }
        let mut secreto = secreto_ok.ok_or(VXPMError::SyncHandshakeFallido)?;

        let mut nonce_s = [0_u8; 24];
        llenar_aleatorio(&mut nonce_s)?;
        let prueba_s = calcular_prueba(&secreto, &nonce_s, principal_device_id, &cli.local_id);
        let msg_s = bytes_firma_servidor(
            principal_device_id,
            &nonce_c,
            &nonce_s,
            &cli.dispositivo_id,
            &cli.local_id,
            &prueba_s,
        );
        let firma_s = identidad_principal.firmar(&msg_s);
        let pub_prin = identidad_principal.clave_publica();

        let resp = ServerHello {
            v: 1,
            principal_device_id: principal_device_id.to_owned(),
            principal_pub_hex: Hex::codificar(pub_prin.como_bytes()),
            nonce_servidor_hex: Hex::codificar(&nonce_s),
            prueba_servidor_hex: Hex::codificar(&prueba_s),
            firma_hex: Hex::codificar(firma_s.como_bytes()),
        };
        let resp_bytes =
            serde_json::to_vec(&resp).map_err(|_| VXPMError::SyncHandshakeFallido)?;
        escribir_frame_crudo(&mut stream, TIPO_HANDSHAKE, &resp_bytes)?;

        let claves = ClavesSesion::derivar(
            &secreto,
            &nonce_c,
            &nonce_s,
            pub_prin.como_bytes(),
            &pub_bytes,
            false,
        );
        secreto.zeroize();

        Ok(Self {
            stream,
            claves,
            peer: PeerAutenticado {
                dispositivo_id: cli.dispositivo_id,
                local_id: cli.local_id,
                clave_publica_hex: cli.clave_pub_hex,
                nombre_empleado: cli.nombre_empleado,
            },
            cerrado: false,
        })
    }

    /// Información autenticada del dispositivo remoto.
    #[must_use]
    pub const fn peer(&self) -> &PeerAutenticado {
        &self.peer
    }

    /// Cifra y envía `texto_plano` como trama autenticada AEAD con secuencia monótona (`SYN-06`).
    pub fn enviar_bytes(&mut self, texto_plano: &[u8]) -> AppResult<()> {
        if self.cerrado {
            return Err(VXPMError::SyncTransporte {
                detalle: "canal cerrado".to_owned(),
            });
        }
        let seq = self.claves.seq_tx;
        let (nonce, aad) = ClavesSesion::nonce_y_aad(
            &self.claves.sal_tx,
            self.claves.dir_tx,
            seq,
            TIPO_DATOS_AEAD,
        );
        let ct = Aead::seal(&self.claves.tx, &nonce, texto_plano, &aad)?;
        let mut cuerpo = Vec::with_capacity(8 + ct.len());
        cuerpo.extend_from_slice(&seq.to_be_bytes());
        cuerpo.extend_from_slice(&ct);
        if cuerpo.len() > MAX_FRAME_BYTES {
            return Err(VXPMError::SyncFrameInvalido);
        }
        escribir_frame_crudo(&mut self.stream, TIPO_DATOS_AEAD, &cuerpo)?;
        self.claves.seq_tx = self
            .claves
            .seq_tx
            .checked_add(1)
            .ok_or(VXPMError::SyncFrameInvalido)?;
        Ok(())
    }

    /// Recibe, verifica secuencia anti-*replay* y descifra una trama AEAD.
    ///
    /// Ante cualquier alteración (*tamper*) cierra lógicamente el canal y retorna `MVX-SYN-003`.
    pub fn recibir_bytes(&mut self) -> AppResult<Vec<u8>> {
        if self.cerrado {
            return Err(VXPMError::SyncTransporte {
                detalle: "canal cerrado".to_owned(),
            });
        }
        let (tipo, cuerpo) = leer_frame_crudo(&mut self.stream)?;
        if tipo == TIPO_CIERRE {
            self.cerrado = true;
            return Err(VXPMError::SyncTransporte {
                detalle: "sesión cerrada por par".to_owned(),
            });
        }
        if tipo != TIPO_DATOS_AEAD || cuerpo.len() < 8 {
            self.cerrado = true;
            return Err(VXPMError::SyncFrameInvalido);
        }
        let mut seq_bytes = [0_u8; 8];
        seq_bytes.copy_from_slice(&cuerpo[..8]);
        let seq = u64::from_be_bytes(seq_bytes);
        if seq != self.claves.seq_rx {
            self.cerrado = true;
            return Err(VXPMError::SyncFrameInvalido);
        }
        let (nonce, aad) = ClavesSesion::nonce_y_aad(
            &self.claves.sal_rx,
            self.claves.dir_rx,
            seq,
            TIPO_DATOS_AEAD,
        );
        let Ok(plano) = Aead::open(&self.claves.rx, &nonce, &cuerpo[8..], &aad) else {
            self.cerrado = true;
            return Err(VXPMError::SyncFrameInvalido);
        };
        self.claves.seq_rx = self
            .claves
            .seq_rx
            .checked_add(1)
            .ok_or(VXPMError::SyncFrameInvalido)?;
        Ok(plano)
    }

    /// Envía un mensaje serializable en JSON sobre el canal cifrado.
    pub fn enviar_json<T: Serialize>(&mut self, msg: &T) -> AppResult<()> {
        let bytes = serde_json::to_vec(msg).map_err(|_| VXPMError::SyncFrameInvalido)?;
        self.enviar_bytes(&bytes)
    }

    /// Recibe y deserializa un mensaje JSON desde el canal cifrado.
    pub fn recibir_json<T: for<'de> Deserialize<'de>>(&mut self) -> AppResult<T> {
        let bytes = self.recibir_bytes()?;
        serde_json::from_slice(&bytes).map_err(|_| VXPMError::SyncFrameInvalido)
    }

    /// Envía aviso de cierre ordenado e invalida el canal en memoria.
    pub fn cerrar(&mut self) {
        if !self.cerrado {
            let _ = escribir_frame_crudo(&mut self.stream, TIPO_CIERRE, &[]);
            self.cerrado = true;
        }
    }
}

fn err_transporte(detalle: String) -> VXPMError {
    VXPMError::SyncTransporte { detalle }
}

/// Conecta un `TcpStream` con timeout seguro (`SYN-06`).
pub fn conectar_tcp(direccion: &str, timeout_ms: u64) -> AppResult<TcpStream> {
    let parsed = direccion.trim().parse::<SocketAddr>();
    let addr = parsed.map_err(|_| err_transporte("dirección inválida".to_owned()))?;
    let espera = Duration::from_millis(timeout_ms.clamp(200, 15_000));
    let conn = TcpStream::connect_timeout(&addr, espera);
    let stream = conn.map_err(|e| err_transporte(e.kind().to_string()))?;
    let _ = stream.set_read_timeout(Some(TIMEOUT_SOCKET));
    let _ = stream.set_write_timeout(Some(TIMEOUT_SOCKET));
    Ok(stream)
}

/// Error consistente para cualquier intento de usar el relay deshabilitado.
pub fn relay_no_habilitado() -> VXPMError {
    VXPMError::SyncTransporte {
        detalle: "relay no habilitado en VXP-M; usa Wi-Fi/LAN o hotspot".to_owned(),
    }
}

/// API heredada de conexión por relay. No abre sockets en VXP-M.
pub fn conectar_via_relay(
    _relay_addr: &str,
    _sala_hex: &str,
    _timeout_ms: u64,
) -> AppResult<TcpStream> {
    Err(relay_no_habilitado())
}

/// Tipo heredado de servidor relay. Su constructor está deshabilitado y no escucha.
pub struct RelayTcpServidor {
    direccion: SocketAddr,
}

impl RelayTcpServidor {
    /// Rechaza la creación del servidor relay.
    pub fn iniciar(_bind_addr: &str, _capturar_muestra: bool) -> AppResult<Self> {
        Err(relay_no_habilitado())
    }

    /// Dirección heredada; no hay un listener activo en VXP-M.
    #[must_use]
    pub const fn direccion(&self) -> SocketAddr {
        self.direccion
    }

    /// No se captura tráfico relay.
    #[must_use]
    pub fn muestra_trafico(&self) -> Vec<u8> {
        Vec::new()
    }

    /// Operación idempotente conservada por compatibilidad.
    pub fn detener(&self) {}
}

fn escribir_frame_crudo<W: Write>(w: &mut W, tipo: u8, payload: &[u8]) -> AppResult<()> {
    let total = 1_usize
        .checked_add(payload.len())
        .ok_or(VXPMError::SyncFrameInvalido)?;
    if total > MAX_FRAME_BYTES + 1 {
        return Err(VXPMError::SyncFrameInvalido);
    }
    let len_u32 = u32::try_from(total).map_err(|_| VXPMError::SyncFrameInvalido)?;
    w.write_all(&len_u32.to_be_bytes())
        .map_err(|e| VXPMError::SyncTransporte {
            detalle: e.kind().to_string(),
        })?;
    w.write_all(&[tipo])
        .map_err(|e| VXPMError::SyncTransporte {
            detalle: e.kind().to_string(),
        })?;
    if !payload.is_empty() {
        w.write_all(payload)
            .map_err(|e| VXPMError::SyncTransporte {
                detalle: e.kind().to_string(),
            })?;
    }
    w.flush().map_err(|e| VXPMError::SyncTransporte {
        detalle: e.kind().to_string(),
    })
}

fn leer_frame_crudo<R: Read>(r: &mut R) -> AppResult<(u8, Vec<u8>)> {
    let mut len_buf = [0_u8; 4];
    r.read_exact(&mut len_buf)
        .map_err(|e| VXPMError::SyncTransporte {
            detalle: e.kind().to_string(),
        })?;
    let total = usize::try_from(u32::from_be_bytes(len_buf))
        .map_err(|_| VXPMError::SyncFrameInvalido)?;
    if total == 0 || total > MAX_FRAME_BYTES + 1 {
        return Err(VXPMError::SyncFrameInvalido);
    }
    let mut tipo_buf = [0_u8; 1];
    r.read_exact(&mut tipo_buf)
        .map_err(|e| VXPMError::SyncTransporte {
            detalle: e.kind().to_string(),
        })?;
    let mut payload = vec![0_u8; total - 1];
    if !payload.is_empty() {
        r.read_exact(&mut payload)
            .map_err(|e| VXPMError::SyncTransporte {
                detalle: e.kind().to_string(),
            })?;
    }
    Ok((tipo_buf[0], payload))
}

fn calcular_prueba(secreto: &[u8; 32], nonce: &[u8; 24], disp: &str, local_id: &str) -> [u8; 32] {
    let mut buf = Vec::with_capacity(32 + 24 + disp.len() + local_id.len() + 2);
    buf.extend_from_slice(secreto);
    buf.extend_from_slice(nonce);
    buf.extend_from_slice(disp.as_bytes());
    buf.push(0x00);
    buf.extend_from_slice(local_id.as_bytes());
    let res = *hash_con_dominio(DOMINIO_PRUEBA_SECRETO, &buf).como_bytes();
    buf.zeroize();
    res
}

fn bytes_firma_cliente(
    disp: &str,
    local_id: &str,
    pub_sec: &[u8; 32],
    nonce_c: &[u8; 24],
    prueba_c: &[u8; 32],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(128 + disp.len() + local_id.len());
    out.extend_from_slice(DOMINIO_FIRMA_CLIENTE);
    out.push(0x00);
    out.extend_from_slice(disp.as_bytes());
    out.push(0x00);
    out.extend_from_slice(local_id.as_bytes());
    out.push(0x00);
    out.extend_from_slice(pub_sec);
    out.extend_from_slice(nonce_c);
    out.extend_from_slice(prueba_c);
    out
}

fn bytes_firma_servidor(
    prin_id: &str,
    nonce_c: &[u8; 24],
    nonce_s: &[u8; 24],
    disp_sec: &str,
    local_id: &str,
    prueba_s: &[u8; 32],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(128 + prin_id.len() + disp_sec.len() + local_id.len());
    out.extend_from_slice(DOMINIO_FIRMA_SERVIDOR);
    out.push(0x00);
    out.extend_from_slice(prin_id.as_bytes());
    out.push(0x00);
    out.extend_from_slice(nonce_c);
    out.extend_from_slice(nonce_s);
    out.extend_from_slice(disp_sec.as_bytes());
    out.push(0x00);
    out.extend_from_slice(local_id.as_bytes());
    out.push(0x00);
    out.extend_from_slice(prueba_s);
    out
}
