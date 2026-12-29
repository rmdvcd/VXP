// SYN-01, SYN-02, SYN-03, ARQ-17, SEC-07
//! Descubrimiento LAN/hotspot (`mDNS` RFC 6762 + *broadcast* UDP) y asistente de hotspot.

use std::collections::BTreeMap;
use std::fmt;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use vxpm_core::{AppResult, Instante, VXPMError};
use vxpm_crypto::llenar_aleatorio;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::estado::ModoTransporte;

/// Nombre de servicio `mDNS` (`SYN-03`).
pub const SERVICIO_MDNS: &str = "_vxpm._tcp.local";

/// Puerto UDP por defecto para balizas de descubrimiento LAN/hotspot (`SYN-01`).
pub const PUERTO_DESCUBRIMIENTO_UDP: u16 = 47_831;

/// Puerto TCP sugerido por defecto para sincronización (`SYN-06`).
pub const PUERTO_SYNC_TCP_DEFECTO: u16 = 47_832;

/// Prefijo de consulta UDP de descubrimiento.
const CONSULTA_UDP: &[u8] = b"MVX_DISCOVER_V1";

/// Prefijo de respuesta/anuncio UDP JSON.
const PREFIJO_ANUNCIO_UDP: &[u8] = b"MVX_ANNOUNCE_V1:";

/// Anuncio de un dispositivo Principal detectable en hotspot o `Wi-Fi` (`SYN-01`, `SYN-03`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnuncioPrincipal {
    /// Nombre visible del negocio.
    pub negocio_nombre: String,
    /// Identificador del dispositivo Principal.
    pub principal_device_id: String,
    /// Dirección IPv4 o host accesible.
    pub host_ip: String,
    /// Puerto TCP donde escucha [`crate::canal::CanalCifrado`].
    pub puerto_tcp: u16,
    /// Transporte anunciado (`Hotspot` o `WifiMdns`).
    pub transporte: ModoTransporte,
    /// Versión del protocolo de sincronización (`1`).
    pub version_protocolo: u16,
    /// Instante de emisión UTC (ms).
    pub emitido_en_ms: i64,
}

impl AnuncioPrincipal {
    /// Dirección `host:puerto` lista para conexión TCP.
    #[must_use]
    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.host_ip, self.puerto_tcp)
    }

    /// Serializa como datagrama UDP compacto (`SYN-01`).
    pub fn a_datagrama_udp(&self) -> AppResult<Vec<u8>> {
        if self.transporte == ModoTransporte::RelayE2ee {
            return Err(crate::canal::relay_no_habilitado());
        }
        let json = serde_json::to_vec(self).map_err(|_| VXPMError::SyncFrameInvalido)?;
        let mut buf = Vec::with_capacity(PREFIJO_ANUNCIO_UDP.len() + json.len());
        buf.extend_from_slice(PREFIJO_ANUNCIO_UDP);
        buf.extend_from_slice(&json);
        Ok(buf)
    }

    /// Parsea un datagrama UDP emitido por un Principal.
    pub fn desde_datagrama_udp(bytes: &[u8]) -> AppResult<Self> {
        let Some(cuerpo) = bytes.strip_prefix(PREFIJO_ANUNCIO_UDP) else {
            return Err(VXPMError::SyncFrameInvalido);
        };
        serde_json::from_slice(cuerpo).map_err(|_| VXPMError::SyncFrameInvalido)
    }

    /// Codifica un paquete de respuesta `mDNS` (RFC 6762) con registros `PTR`, `SRV`, `TXT` y `A`.
    pub fn a_paquete_mdns(&self) -> AppResult<Vec<u8>> {
        if self.transporte == ModoTransporte::RelayE2ee {
            return Err(crate::canal::relay_no_habilitado());
        }
        let ipv4: Ipv4Addr = self.host_ip.parse().unwrap_or(Ipv4Addr::LOCALHOST);
        let instancia = sanitizar_etiqueta_dns(&self.principal_device_id);
        let fqdn_instancia = format!("{instancia}.{SERVICIO_MDNS}");
        let fqdn_host = format!("{instancia}.local");

        let mut pkt = Vec::with_capacity(256);
        // Cabecera DNS (12 bytes): ID=0, Flags=0x8400 (QR=1, AA=1), QD=0, AN=4, NS=0, AR=0.
        pkt.extend_from_slice(&0_u16.to_be_bytes());
        pkt.extend_from_slice(&0x8400_u16.to_be_bytes());
        pkt.extend_from_slice(&0_u16.to_be_bytes());
        pkt.extend_from_slice(&4_u16.to_be_bytes());
        pkt.extend_from_slice(&0_u16.to_be_bytes());
        pkt.extend_from_slice(&0_u16.to_be_bytes());

        // 1. PTR _vxpm._tcp.local -> <instancia>._vxpm._tcp.local
        let mut rdata_ptr = Vec::new();
        escribir_nombre_dns(&mut rdata_ptr, &fqdn_instancia)?;
        escribir_rr(&mut pkt, SERVICIO_MDNS, 12, 1, 120, &rdata_ptr)?;

        // 2. SRV <instancia>._vxpm._tcp.local -> puerto + <instancia>.local
        let mut rdata_srv = Vec::new();
        rdata_srv.extend_from_slice(&0_u16.to_be_bytes()); // priority
        rdata_srv.extend_from_slice(&0_u16.to_be_bytes()); // weight
        rdata_srv.extend_from_slice(&self.puerto_tcp.to_be_bytes());
        escribir_nombre_dns(&mut rdata_srv, &fqdn_host)?;
        escribir_rr(&mut pkt, &fqdn_instancia, 33, 0x8001, 120, &rdata_srv)?;

        // 3. TXT <instancia>._vxpm._tcp.local
        let modo = match self.transporte {
            ModoTransporte::Hotspot => "hotspot",
            ModoTransporte::WifiMdns => "wifi",
            ModoTransporte::RelayE2ee => return Err(crate::canal::relay_no_habilitado()),
        };
        let pares = [
            format!("v={}", self.version_protocolo),
            format!("id={}", self.principal_device_id),
            format!("neg={}", self.negocio_nombre),
            format!("modo={modo}"),
            format!("ts={}", self.emitido_en_ms),
        ];
        let mut rdata_txt = Vec::new();
        for p in pares {
            let b = p.as_bytes();
            let lim = b.len().min(255);
            let len_u8 = u8::try_from(lim).unwrap_or(255);
            rdata_txt.push(len_u8);
            rdata_txt.extend_from_slice(&b[..lim]);
        }
        escribir_rr(&mut pkt, &fqdn_instancia, 16, 0x8001, 120, &rdata_txt)?;

        // 4. A <instancia>.local -> IPv4
        escribir_rr(&mut pkt, &fqdn_host, 1, 0x8001, 120, &ipv4.octets())?;
        Ok(pkt)
    }

    /// Decodifica una respuesta `mDNS` (RFC 6762) sin compresión generada por [`Self::a_paquete_mdns`].
    #[allow(clippy::too_many_lines)]
    pub fn desde_paquete_mdns(pkt: &[u8]) -> AppResult<Self> {
        if pkt.len() < 12 {
            return Err(VXPMError::SyncFrameInvalido);
        }
        let flags = u16::from_be_bytes([pkt[2], pkt[3]]);
        if flags & 0x8000 == 0 {
            return Err(VXPMError::SyncFrameInvalido);
        }
        let qd = usize::from(u16::from_be_bytes([pkt[4], pkt[5]]));
        let an = usize::from(u16::from_be_bytes([pkt[6], pkt[7]]));
        let ar = usize::from(u16::from_be_bytes([pkt[10], pkt[11]]));
        let mut off = 12;
        for _ in 0..qd {
            let _ = leer_nombre_dns(pkt, &mut off)?;
            if off + 4 > pkt.len() {
                return Err(VXPMError::SyncFrameInvalido);
            }
            off += 4;
        }
        let mut tiene_ptr = false;
        let mut puerto_tcp: Option<u16> = None;
        let mut host_ip: Option<String> = None;
        let mut txt_map: BTreeMap<String, String> = BTreeMap::new();

        for _ in 0..an.saturating_add(ar) {
            if off >= pkt.len() {
                break;
            }
            let nombre = leer_nombre_dns(pkt, &mut off)?;
            if off + 10 > pkt.len() {
                return Err(VXPMError::SyncFrameInvalido);
            }
            let rtype = u16::from_be_bytes([pkt[off], pkt[off + 1]]);
            let rdlen = usize::from(u16::from_be_bytes([pkt[off + 8], pkt[off + 9]]));
            off += 10;
            if off + rdlen > pkt.len() {
                return Err(VXPMError::SyncFrameInvalido);
            }
            let rdata = &pkt[off..off + rdlen];
            off += rdlen;
            match rtype {
                12 if nombre.eq_ignore_ascii_case(SERVICIO_MDNS) => {
                    tiene_ptr = true;
                }
                33 if rdata.len() >= 6 => {
                    puerto_tcp = Some(u16::from_be_bytes([rdata[4], rdata[5]]));
                }
                1 if rdata.len() == 4 => {
                    let ip = Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]);
                    host_ip = Some(ip.to_string());
                }
                16 => {
                    let mut p = 0;
                    while p < rdata.len() {
                        let l = usize::from(rdata[p]);
                        p += 1;
                        if p + l > rdata.len() {
                            break;
                        }
                        if let Ok(s) = std::str::from_utf8(&rdata[p..p + l]) {
                            if let Some((k, v)) = s.split_once('=') {
                                txt_map.insert(k.to_owned(), v.to_owned());
                            }
                        }
                        p += l;
                    }
                }
                _ => {}
            }
        }
        if !tiene_ptr {
            return Err(VXPMError::SyncFrameInvalido);
        }
        let puerto = puerto_tcp.ok_or(VXPMError::SyncFrameInvalido)?;
        let ip = host_ip.ok_or(VXPMError::SyncFrameInvalido)?;
        let id = txt_map
            .remove("id")
            .ok_or(VXPMError::SyncFrameInvalido)?;
        let negocio = txt_map
            .remove("neg")
            .unwrap_or_else(|| "VXPM".to_owned());
        let transporte = match txt_map.get("modo").map(String::as_str) {
            Some("hotspot") => ModoTransporte::Hotspot,
            Some("relay") | Some("relay_e2ee") => ModoTransporte::RelayE2ee,
            _ => ModoTransporte::WifiMdns,
        };
        let version = txt_map
            .get("v")
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(1);
        let ts = txt_map
            .get("ts")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);
        Ok(Self {
            negocio_nombre: negocio,
            principal_device_id: id,
            host_ip: ip,
            puerto_tcp: puerto,
            transporte,
            version_protocolo: version,
            emitido_en_ms: ts,
        })
    }
}

/// Responde una consulta `MVX_DISCOVER_V1` recibida en `socket` (usado por el anunciante).
pub fn responder_si_consulta(socket: &UdpSocket, anuncio: &AnuncioPrincipal) -> AppResult<bool> {
    let mut buf = [0_u8; 256];
    match socket.recv_from(&mut buf) {
        Ok((n, origen)) if &buf[..n] == CONSULTA_UDP => {
            let resp = anuncio.a_datagrama_udp()?;
            let _ = socket.send_to(&resp, origen);
            Ok(true)
        }
        Ok(_) => Ok(false),
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) =>
        {
            Ok(false)
        }
        Err(e) => Err(VXPMError::SyncTransporte {
            detalle: e.kind().to_string(),
        }),
    }
}

/// Envía una consulta UDP de descubrimiento hacia `destinos` y recoge anuncios únicos (`SYN-01`).
pub fn descubrir_principales_en(
    destinos: &[SocketAddr],
    timeout_ms: u64,
    emitido_min_ms: Option<i64>,
) -> AppResult<Vec<AnuncioPrincipal>> {
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| VXPMError::SyncTransporte {
        detalle: e.kind().to_string(),
    })?;
    let _ = sock.set_broadcast(true);
    let espera = Duration::from_millis(timeout_ms.clamp(50, 3_000));
    let _ = sock.set_read_timeout(Some(espera));

    for dst in destinos {
        let _ = sock.send_to(CONSULTA_UDP, dst);
    }

    let mut encontrados: BTreeMap<String, AnuncioPrincipal> = BTreeMap::new();
    let mut buf = [0_u8; 2048];
    for _ in 0..32 {
        match sock.recv_from(&mut buf) {
            Ok((n, origen)) => {
                let raw = &buf[..n];
                let parsed = AnuncioPrincipal::desde_datagrama_udp(raw)
                    .or_else(|_| AnuncioPrincipal::desde_paquete_mdns(raw));
                if let Ok(mut anuncio) = parsed {
                    // Los anuncios relay heredados no se convierten en destinos LAN.
                    if anuncio.transporte == ModoTransporte::RelayE2ee {
                        continue;
                    }
                    if anuncio.host_ip.is_empty() || anuncio.host_ip == "0.0.0.0" {
                        anuncio.host_ip = origen.ip().to_string();
                    }
                    if let Some(min_ms) = emitido_min_ms {
                        if anuncio.emitido_en_ms > 0 && anuncio.emitido_en_ms < min_ms {
                            continue;
                        }
                    }
                    encontrados.insert(anuncio.principal_device_id.clone(), anuncio);
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(_) => break,
        }
    }
    Ok(encontrados.into_values().collect())
}

/// Descubre principales en `broadcast` IPv4 local y `127.0.0.1` (`SYN-01`, `SYN-03`).
pub fn descubrir_principales_lan(
    puerto_udp: u16,
    timeout_ms: u64,
) -> AppResult<Vec<AnuncioPrincipal>> {
    let bcast = SocketAddr::from((Ipv4Addr::BROADCAST, puerto_udp));
    let local = SocketAddr::from((Ipv4Addr::LOCALHOST, puerto_udp));
    descubrir_principales_en(&[bcast, local], timeout_ms, None)
}

/// Detecta una IPv4 LAN no-loopback probable sin abrir conexiones reales (`UDP connect`).
#[must_use]
pub fn detectar_ip_local_probable() -> String {
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("10.255.255.255:1").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                if !addr.ip().is_loopback() && !addr.ip().is_unspecified() {
                    return addr.ip().to_string();
                }
            }
        }
    }
    "127.0.0.1".to_owned()
}

/// Nivel de soporte para crear hotspot desde la app según SO (`SYN-02`, `ARQ-17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CapacidadHotspot {
    /// El SO permite activar hotspot programáticamente (Windows `WinRT`, Linux `nmcli`, Android).
    Programatico,
    /// El SO requiere activación asistida desde Ajustes del Sistema (macOS, iOS).
    GuiadoSistema,
}

/// Configuración sugerida para levantar un hotspot del Principal (`SYN-02`, `ARQ-17`).
///
/// La clave WPA2 se redacta en `Debug` y se limpia de memoria al liberarse (`SEC-07`).
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct ConfigHotspot {
    /// Plataforma detectada (`linux`, `windows`, `macos`, `android`, `ios`).
    #[zeroize(skip)]
    pub plataforma: String,
    /// Capacidad real del SO (`ARQ-17`).
    #[zeroize(skip)]
    pub capacidad: CapacidadHotspot,
    /// Nombre de red `Wi-Fi` sugerido (`VXPM-...`).
    #[zeroize(skip)]
    pub ssid: String,
    /// Contraseña WPA2 sugerida (12 caracteres alfanuméricos sin ambigüedad).
    pub clave_wpa2: String,
    /// Comando o mecanismo nativo sugerido (solo informativo, sin ejecutar con root).
    #[zeroize(skip)]
    pub mecanismo: String,
    /// Pasos guiados en español (Cuba) para el usuario.
    #[zeroize(skip)]
    pub pasos: Vec<String>,
    /// Instante de generación UTC (ms).
    #[zeroize(skip)]
    pub generado_en_ms: i64,
}

impl fmt::Debug for ConfigHotspot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigHotspot")
            .field("plataforma", &self.plataforma)
            .field("capacidad", &self.capacidad)
            .field("ssid", &self.ssid)
            .field("clave_wpa2", &"[REDACTADO]")
            .field("mecanismo", &self.mecanismo)
            .finish_non_exhaustive()
    }
}

/// Prepara configuración y guía de hotspot adaptada al sistema operativo (`SYN-02`, `ARQ-17`).
pub fn preparar_config_hotspot(
    nombre_negocio: &str,
    ssid_opcional: Option<&str>,
    ahora: Instante,
) -> AppResult<ConfigHotspot> {
    preparar_config_hotspot_para_os(std::env::consts::OS, nombre_negocio, ssid_opcional, ahora)
}

/// Variante parametrizable por SO para pruebas deterministas (`ARQ-17`, `TST-13`).
pub fn preparar_config_hotspot_para_os(
    os: &str,
    nombre_negocio: &str,
    ssid_opcional: Option<&str>,
    ahora: Instante,
) -> AppResult<ConfigHotspot> {
    let base_ssid = ssid_opcional
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map_or_else(
            || {
                let limpio: String = nombre_negocio
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .take(16)
                    .collect();
                if limpio.is_empty() {
                    "VXPM-Local".to_owned()
                } else {
                    format!("VXPM-{limpio}")
                }
            },
            |s| s.chars().take(30).collect(),
        );

    let clave_wpa2 = generar_clave_wpa2()?;
    let (capacidad, mecanismo, pasos) = match os {
        "linux" => (
            CapacidadHotspot::Programatico,
            "NetworkManager (nmcli / D-Bus)".to_owned(),
            vec![
                "Activa el receptor LAN en VXPM.".to_owned(),
                format!("Crea el punto de acceso Wi-Fi «{base_ssid}» desde NetworkManager."),
                "Conecta cada dispositivo secundario a esa red y escanea el QR.".to_owned(),
            ],
        ),
        "windows" => (
            CapacidadHotspot::Programatico,
            "WinRT NetworkOperatorTetheringManager".to_owned(),
            vec![
                "Activa la Zona con cobertura inalámbrica móvil en Windows.".to_owned(),
                format!("Configura el nombre de red «{base_ssid}» con la clave generada."),
                "Conecta las cajas secundarias y escanea el QR de vinculación.".to_owned(),
            ],
        ),
        "android" => (
            CapacidadHotspot::Programatico,
            "Android WifiManager LocalOnlyHotspot".to_owned(),
            vec![
                "Activa Zona Wi-Fi portátil (no consume datos móviles).".to_owned(),
                format!("Usa el SSID «{base_ssid}» o el que muestre tu teléfono."),
                "En la secundaria, conéctate al hotspot y pulsa «Sincronizar ahora».".to_owned(),
            ],
        ),
        "macos" => (
            CapacidadHotspot::GuiadoSistema,
            "Ajustes del Sistema → Compartir Internet (restricción Apple)".to_owned(),
            vec![
                "Abre Ajustes del Sistema → General → Compartir → Compartir Internet.".to_owned(),
                format!("Asigna el nombre «{base_ssid}» y activa el punto Wi-Fi."),
                "Alternativamente conecta ambos equipos al mismo router Wi-Fi (mDNS).".to_owned(),
            ],
        ),
        _ => (
            CapacidadHotspot::GuiadoSistema,
            "Ajustes → Punto de acceso personal (restricción iOS)".to_owned(),
            vec![
                "Abre Ajustes → Punto de acceso personal y actívalo.".to_owned(),
                "Conecta los dispositivos secundarios a esta red Wi-Fi.".to_owned(),
                "Vuelve a VXPM y muestra el QR de vinculación.".to_owned(),
            ],
        ),
    };

    Ok(ConfigHotspot {
        plataforma: os.to_owned(),
        capacidad,
        ssid: base_ssid,
        clave_wpa2,
        mecanismo,
        pasos,
        generado_en_ms: ahora.epoch_ms(),
    })
}

fn generar_clave_wpa2() -> AppResult<String> {
    const ALFABETO: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut rnd = [0_u8; 12];
    llenar_aleatorio(&mut rnd)?;
    let mut out = String::with_capacity(12);
    for b in rnd {
        let idx = usize::from(b) % ALFABETO.len();
        out.push(char::from(ALFABETO[idx]));
    }
    rnd.zeroize();
    Ok(out)
}

fn sanitizar_etiqueta_dns(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .take(40)
        .collect();
    let rec = s.trim_matches('-');
    if rec.is_empty() {
        "principal".to_owned()
    } else {
        rec.to_owned()
    }
}

fn escribir_nombre_dns(dst: &mut Vec<u8>, fqdn: &str) -> AppResult<()> {
    for etiqueta in fqdn.trim_end_matches('.').split('.') {
        let b = etiqueta.as_bytes();
        if b.is_empty() || b.len() > 63 {
            return Err(VXPMError::SyncFrameInvalido);
        }
        let len_u8 = u8::try_from(b.len()).map_err(|_| VXPMError::SyncFrameInvalido)?;
        dst.push(len_u8);
        dst.extend_from_slice(b);
    }
    dst.push(0);
    Ok(())
}

fn leer_nombre_dns(pkt: &[u8], off: &mut usize) -> AppResult<String> {
    let mut partes = Vec::new();
    let mut saltos = 0_u8;
    let mut pos = *off;
    let mut avanzo = false;
    loop {
        if pos >= pkt.len() || saltos > 16 {
            return Err(VXPMError::SyncFrameInvalido);
        }
        let len = pkt[pos];
        if len == 0 {
            if !avanzo {
                *off = pos + 1;
            }
            break;
        }
        if len & 0xC0 == 0xC0 {
            if pos + 1 >= pkt.len() {
                return Err(VXPMError::SyncFrameInvalido);
            }
            let ptr = usize::from(u16::from_be_bytes([len & 0x3F, pkt[pos + 1]]));
            if !avanzo {
                *off = pos + 2;
                avanzo = true;
            }
            pos = ptr;
            saltos = saltos.saturating_add(1);
            continue;
        }
        let l = usize::from(len);
        pos += 1;
        if pos + l > pkt.len() {
            return Err(VXPMError::SyncFrameInvalido);
        }
        let utf8 = std::str::from_utf8(&pkt[pos..pos + l]);
        let txt = utf8.map_err(|_| VXPMError::SyncFrameInvalido)?;
        partes.push(txt.to_owned());
        pos += l;
    }
    Ok(partes.join("."))
}

fn escribir_rr(
    dst: &mut Vec<u8>,
    nombre: &str,
    rtype: u16,
    rclass: u16,
    ttl: u32,
    rdata: &[u8],
) -> AppResult<()> {
    escribir_nombre_dns(dst, nombre)?;
    dst.extend_from_slice(&rtype.to_be_bytes());
    dst.extend_from_slice(&rclass.to_be_bytes());
    dst.extend_from_slice(&ttl.to_be_bytes());
    let rdlen = u16::try_from(rdata.len()).map_err(|_| VXPMError::SyncFrameInvalido)?;
    dst.extend_from_slice(&rdlen.to_be_bytes());
    dst.extend_from_slice(rdata);
    Ok(())
}
