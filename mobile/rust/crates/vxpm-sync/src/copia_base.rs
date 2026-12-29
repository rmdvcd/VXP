// SYN-10, SYN-14, SEC-04
//! `CopiaBaseSync`: copia inicial cifrada y firmada **solo del local asignado**.

use vxpm_core::{AppResult, Hex, Instante, LocalId, VXPMError};
use vxpm_crypto::{
    hash_con_dominio, llenar_aleatorio, Aead, ClaveAead, ClavePublicaEd25519, FirmaEd25519,
    NonceAead, Signer, LONGITUD_CLAVE_ED25519, LONGITUD_FIRMA_ED25519,
};
use vxpm_data::BaseDatos;
use vxpm_domain::model::{
    ClienteFijo, Insumo, Local, Perfil, Producto, Servicio, TarjetaCobro, TelefonoCobro, Turno,
};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize as _;

use crate::qr::IdentidadSync;

/// Versión del formato de `CopiaBaseSync`.
pub const VERSION_COPIA_BASE: u16 = 1;

/// Dominio para derivar la clave AEAD de la copia inicial.
const DOMINIO_CLAVE_COPIA: &[u8] = b"VXPM-SYNC-SNAPSHOT-KEY-V1";

/// Dominio de firma `Ed25519` de `CopiaBaseSync`.
const DOMINIO_FIRMA_COPIA: &[u8] = b"VXPM-SYNC-SNAPSHOT-SIG-V1";

/// Carga útil en claro (solo dentro del AEAD) de un único local (`SYN-10`, `SYN-14`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContenidoCopiaLocal {
    /// Versión de la instantánea.
    pub v: u16,
    /// Instante de generación UTC (ms).
    pub generada_en_ms: i64,
    /// Perfil del negocio (si existe).
    pub perfil: Option<Perfil>,
    /// Único local incluido en la copia (`SYN-14`).
    pub local: Local,
    /// Productos del local asignado.
    pub productos: Vec<Producto>,
    /// Insumos del local asignado.
    pub insumos: Vec<Insumo>,
    /// Servicios del local asignado.
    pub servicios: Vec<Servicio>,
    /// Clientes fijos del local asignado.
    pub clientes: Vec<ClienteFijo>,
    /// Tarjetas de cobro electrónico del local asignado.
    pub tarjetas: Vec<TarjetaCobro>,
    /// Teléfonos de cobro del local asignado.
    pub telefonos: Vec<TelefonoCobro>,
    /// Turnos del local asignado (incluye abiertos / pendientes de cierre).
    pub turnos: Vec<Turno>,
    /// Huellas de comandos ya reflejados en esta copia inicial.
    pub huellas_base: Vec<String>,
}

/// Paquete cifrado (`XChaCha20-Poly1305`) y firmado (`Ed25519`) de copia inicial (`SYN-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopiaBaseSync {
    /// Versión del sobre (`1`).
    pub v: u16,
    /// Identificador del local contenido.
    pub local_id: String,
    /// Instante de generación UTC (ms).
    pub generada_en_ms: i64,
    /// Nonce AEAD de 24 bytes (48 hex).
    pub nonce_hex: String,
    /// Texto cifrado + tag Poly1305 en hexadecimal.
    pub ciphertext_hex: String,
    /// Hash `SHA-256` del texto cifrado (64 hex).
    pub checksum_hex: String,
    /// Clave pública `Ed25519` del Principal firmante (64 hex).
    pub principal_pub_hex: String,
    /// Firma `Ed25519` del Principal sobre metadatos + checksum (128 hex).
    pub firma_hex: String,
}

/// Estadísticas devueltas tras aplicar una copia inicial en la secundaria.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResumenCopiaAplicada {
    /// Productos importados/actualizados.
    pub productos: u64,
    /// Insumos importados/actualizados.
    pub insumos: u64,
    /// Servicios importados/actualizados.
    pub servicios: u64,
    /// Clientes importados/actualizados.
    pub clientes: u64,
    /// Turnos importados/actualizados.
    pub turnos: u64,
}

impl CopiaBaseSync {
    /// Genera en el Principal una copia inicial cifrada **solo** de `local_id` (`SYN-10`, `SYN-14`).
    pub fn generar_para_local(
        bd: &BaseDatos,
        local_id: &LocalId,
        identidad_principal: &IdentidadSync,
        secreto_vinculacion: &[u8; 32],
        ahora: Instante,
    ) -> AppResult<Self> {
        let local_opt = bd.locales().obtener(local_id)?;
        let local = local_opt.ok_or_else(|| VXPMError::NoEncontrado {
            entidad: "local".to_owned(),
        })?;
        let perfil = bd.perfil().obtener_perfil()?;
        let productos = bd.productos().listar(local_id, false)?;
        let insumos = bd.insumos().listar(local_id, false)?;
        let servicios = bd.servicios().listar(local_id, false)?;
        let clientes = bd.clientes().listar(local_id, false)?;
        let tarjetas = bd.perfil().listar_tarjetas(local_id)?;
        let telefonos = bd.perfil().listar_telefonos(local_id)?;
        let turnos = bd.turnos().listar(local_id)?;
        let huellas_base = bd
            .sync()
            .listar_comandos_por_estado(
                local_id,
                vxpm_domain::model::EstadoComandoSync::Aplicado,
            )?
            .into_iter()
            .map(|c| c.huella().as_str().to_owned())
            .collect();

        let contenido = ContenidoCopiaLocal {
            v: VERSION_COPIA_BASE,
            generada_en_ms: ahora.epoch_ms(),
            perfil,
            local,
            productos,
            insumos,
            servicios,
            clientes,
            tarjetas,
            telefonos,
            turnos,
            huellas_base,
        };
        let plano =
            serde_json::to_vec(&contenido).map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;
        let mut nonce_bytes = [0_u8; 24];
        llenar_aleatorio(&mut nonce_bytes)?;
        let clave = derivar_clave_copia(secreto_vinculacion, local_id.as_str(), &nonce_bytes);
        let aad = aad_copia(local_id.as_str(), ahora.epoch_ms());
        let ct = Aead::seal(&clave, &NonceAead::desde_bytes(nonce_bytes), &plano, &aad)?;
        let checksum = hash_con_dominio(b"VXPM-SYNC-SNAP-HASH-V1", &ct);
        let checksum_hex = checksum.a_hex();
        let nonce_hex = Hex::codificar(&nonce_bytes);
        let principal_pub_hex = identidad_principal.clave_publica_hex();
        let msg_firma = bytes_firma_copia(
            VERSION_COPIA_BASE,
            local_id.as_str(),
            ahora.epoch_ms(),
            &nonce_hex,
            &checksum_hex,
            &principal_pub_hex,
        );
        let firma = identidad_principal.firmar(&msg_firma);

        Ok(Self {
            v: VERSION_COPIA_BASE,
            local_id: local_id.as_str().to_owned(),
            generada_en_ms: ahora.epoch_ms(),
            nonce_hex,
            ciphertext_hex: Hex::codificar(&ct),
            checksum_hex,
            principal_pub_hex,
            firma_hex: Hex::codificar(firma.como_bytes()),
        })
    }

    /// Verifica firma `Ed25519`, local esperado, checksum y descifra el contenido (`SYN-10`, `SYN-14`).
    pub fn abrir_y_verificar(
        &self,
        local_esperado: &LocalId,
        principal_pub_esperada_hex: &str,
        secreto_vinculacion: &[u8; 32],
    ) -> AppResult<ContenidoCopiaLocal> {
        if self.v != VERSION_COPIA_BASE || self.local_id != local_esperado.as_str() {
            return Err(VXPMError::SyncCopiaBaseInvalida);
        }
        if !self
            .principal_pub_hex
            .eq_ignore_ascii_case(principal_pub_esperada_hex)
        {
            return Err(VXPMError::SyncCopiaBaseInvalida);
        }
        let pub_b = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(&self.principal_pub_hex)
            .map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;
        let pub_k = ClavePublicaEd25519::desde_bytes(pub_b)
            .map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;
        let sig_b = Hex::decodificar_fijo::<LONGITUD_FIRMA_ED25519>(&self.firma_hex)
            .map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;
        let msg_firma = bytes_firma_copia(
            self.v,
            &self.local_id,
            self.generada_en_ms,
            &self.nonce_hex,
            &self.checksum_hex,
            &self.principal_pub_hex,
        );
        Signer::verify(&pub_k, &msg_firma, &FirmaEd25519::desde_bytes(sig_b))
            .map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;

        let ct = Hex::decodificar(&self.ciphertext_hex)
            .map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;
        let checksum_real = hash_con_dominio(b"VXPM-SYNC-SNAP-HASH-V1", &ct).a_hex();
        if !checksum_real.eq_ignore_ascii_case(&self.checksum_hex) {
            return Err(VXPMError::SyncCopiaBaseInvalida);
        }
        let nonce_bytes = Hex::decodificar_fijo::<24>(&self.nonce_hex)
            .map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;
        let clave = derivar_clave_copia(secreto_vinculacion, &self.local_id, &nonce_bytes);
        let aad = aad_copia(&self.local_id, self.generada_en_ms);
        let plano = Aead::open(&clave, &NonceAead::desde_bytes(nonce_bytes), &ct, &aad)
            .map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;

        let contenido: ContenidoCopiaLocal =
            serde_json::from_slice(&plano).map_err(|_| VXPMError::SyncCopiaBaseInvalida)?;
        if contenido.v != VERSION_COPIA_BASE || contenido.local.id() != local_esperado {
            return Err(VXPMError::SyncCopiaBaseInvalida);
        }
        // Defensa en profundidad multi-local (`SYN-14`): ninguna entidad puede ser de otro local.
        let prod_ajeno = contenido
            .productos
            .iter()
            .any(|p| p.local_id() != local_esperado);
        let ins_ajeno = contenido
            .insumos
            .iter()
            .any(|i| i.local_id() != local_esperado);
        let srv_ajeno = contenido
            .servicios
            .iter()
            .any(|s| s.local_id() != local_esperado);
        let cli_ajeno = contenido
            .clientes
            .iter()
            .any(|c| c.local_id() != local_esperado);
        let trn_ajeno = contenido
            .turnos
            .iter()
            .any(|t| t.local_id() != local_esperado);
        if prod_ajeno || ins_ajeno || srv_ajeno || cli_ajeno || trn_ajeno {
            return Err(VXPMError::LocalNoAsignado);
        }
        Ok(contenido)
    }

    /// Aplica idempotentemente la copia inicial en la base local de la Secundaria (`SYN-10`).
    pub fn aplicar_en_bd(
        bd: &BaseDatos,
        contenido: &ContenidoCopiaLocal,
    ) -> AppResult<ResumenCopiaAplicada> {
        let local_id = contenido.local.id();
        if bd.locales().obtener(local_id)?.is_some() {
            bd.locales().actualizar(&contenido.local)?;
        } else {
            bd.locales().crear(&contenido.local)?;
        }
        if let Some(ref perfil) = contenido.perfil {
            bd.perfil().guardar_perfil(perfil)?;
        }
        let mut res = ResumenCopiaAplicada::default();
        for p in &contenido.productos {
            if bd.productos().obtener(local_id, p.id())?.is_some() {
                bd.productos().actualizar(p)?;
            } else {
                bd.productos().crear(p)?;
            }
            res.productos = res.productos.saturating_add(1);
        }
        for i in &contenido.insumos {
            if bd.insumos().obtener(local_id, i.id())?.is_some() {
                bd.insumos().actualizar(i)?;
            } else {
                bd.insumos().crear(i)?;
            }
            res.insumos = res.insumos.saturating_add(1);
        }
        for s in &contenido.servicios {
            if bd.servicios().obtener(local_id, s.id())?.is_some() {
                bd.servicios().actualizar(s)?;
            } else {
                bd.servicios().crear(s)?;
            }
            res.servicios = res.servicios.saturating_add(1);
        }
        for c in &contenido.clientes {
            if bd.clientes().obtener(local_id, c.id())?.is_some() {
                bd.clientes().actualizar(c)?;
            } else {
                bd.clientes().crear(c)?;
            }
            res.clientes = res.clientes.saturating_add(1);
        }
        for t in &contenido.tarjetas {
            bd.perfil().guardar_tarjeta(t)?;
        }
        for tel in &contenido.telefonos {
            bd.perfil().guardar_telefono(tel)?;
        }
        for turno in &contenido.turnos {
            if bd.turnos().obtener(local_id, turno.id())?.is_none() {
                bd.turnos().abrir(turno)?;
                if matches!(
                    turno.estado(),
                    vxpm_domain::model::EstadoTurno::PendienteConfirmacionCierre
                ) {
                    let _ = bd.turnos().solicitar_cierre_offline(turno);
                } else if turno.estado() == vxpm_domain::model::EstadoTurno::Cerrado {
                    let _ = bd.turnos().cerrar(turno);
                }
            }
            res.turnos = res.turnos.saturating_add(1);
        }
        bd.config().establecer_local_activo(local_id)?;
        Ok(res)
    }
}

fn derivar_clave_copia(secreto: &[u8; 32], local_id: &str, nonce: &[u8; 24]) -> ClaveAead {
    let mut mat = Vec::with_capacity(32 + local_id.len() + 24 + 1);
    mat.extend_from_slice(secreto);
    mat.push(0x00);
    mat.extend_from_slice(local_id.as_bytes());
    mat.extend_from_slice(nonce);
    let h = hash_con_dominio(DOMINIO_CLAVE_COPIA, &mat);
    mat.zeroize();
    ClaveAead::desde_bytes(*h.como_bytes())
}

fn aad_copia(local_id: &str, generada_en_ms: i64) -> Vec<u8> {
    let mut out = Vec::with_capacity(24 + local_id.len());
    out.extend_from_slice(b"MVX-SNAP-V1:");
    out.extend_from_slice(local_id.as_bytes());
    out.push(b':');
    out.extend_from_slice(&generada_en_ms.to_be_bytes());
    out
}

fn bytes_firma_copia(
    v: u16,
    local_id: &str,
    generada_en_ms: i64,
    nonce_hex: &str,
    checksum_hex: &str,
    principal_pub_hex: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(DOMINIO_FIRMA_COPIA);
    out.push(0x00);
    out.extend_from_slice(&v.to_be_bytes());
    out.extend_from_slice(local_id.as_bytes());
    out.push(0x00);
    out.extend_from_slice(&generada_en_ms.to_be_bytes());
    out.extend_from_slice(nonce_hex.as_bytes());
    out.push(0x00);
    out.extend_from_slice(checksum_hex.as_bytes());
    out.push(0x00);
    out.extend_from_slice(principal_pub_hex.as_bytes());
    out
}
