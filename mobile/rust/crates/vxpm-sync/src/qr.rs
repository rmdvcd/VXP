// SYN-05, SEC-04, SEC-07
//! Identidad criptográfica de sincronización y código QR de vinculación (`QrVinculacion`).

use std::fmt;

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, Hex, Instante, LocalId, VXPMError};
use vxpm_crypto::{
    llenar_aleatorio, ClavePublicaEd25519, ClaveSecretaEd25519, FirmaEd25519, Signer,
    LONGITUD_CLAVE_ED25519, LONGITUD_FIRMA_ED25519,
};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Prefijo canónico del texto contenido en un QR de vinculación (`SYN-05`).
pub const PREFIJO_QR_SYNC: &str = "MVXSYNC1:";

/// Versión del formato de `QrVinculacion`.
pub const VERSION_QR_SYNC: u16 = 1;

/// Duración por defecto de validez de un QR efímero (15 minutos).
pub const TTL_QR_DEFECTO_MS: i64 = 15 * 60 * 1_000;

/// Dominio de firma `Ed25519` para `QrVinculacion`.
const DOMINIO_FIRMA_QR: &[u8] = b"VXPM-SYNC-QR-V1";

/// Identidad `Ed25519` persistida del dispositivo dentro de `SQLCipher` (`SEC-01`, `SEC-07`).
///
/// Nunca expone bytes secretos en `Debug` y limpia la semilla al liberarse.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct IdentidadSync {
    semilla: [u8; LONGITUD_CLAVE_ED25519],
}

impl IdentidadSync {
    /// Genera una nueva identidad con el CSPRNG del sistema operativo.
    pub fn generar() -> AppResult<Self> {
        let mut semilla = [0_u8; LONGITUD_CLAVE_ED25519];
        llenar_aleatorio(&mut semilla)?;
        Ok(Self { semilla })
    }

    /// Reconstruye desde 32 bytes exactos (guardados cifrados en `SQLCipher`).
    #[must_use]
    pub const fn desde_semilla(semilla: [u8; LONGITUD_CLAVE_ED25519]) -> Self {
        Self { semilla }
    }

    /// Reconstruye desde 64 dígitos hexadecimales.
    pub fn desde_hex(hex: &str) -> AppResult<Self> {
        let semilla = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(hex.trim())?;
        Ok(Self { semilla })
    }

    /// Serializa la semilla en hex **exclusivamente** para guardarla en `SQLCipher`.
    #[must_use]
    pub fn semilla_hex_para_almacen_cifrado(&self) -> String {
        Hex::codificar(&self.semilla)
    }

    /// Clave pública `Ed25519` asociada.
    #[must_use]
    pub fn clave_publica(&self) -> ClavePublicaEd25519 {
        let sk = ClaveSecretaEd25519::desde_bytes(self.semilla);
        sk.clave_publica()
    }

    /// Clave pública `Ed25519` en hexadecimal minúscula (64 chars).
    #[must_use]
    pub fn clave_publica_hex(&self) -> String {
        Hex::codificar(self.clave_publica().como_bytes())
    }

    /// Firma `mensaje` usando `Ed25519` determinista.
    #[must_use]
    pub fn firmar(&self, mensaje: &[u8]) -> FirmaEd25519 {
        let sk = ClaveSecretaEd25519::desde_bytes(self.semilla);
        Signer::sign(&sk, mensaje)
    }
}

impl fmt::Debug for IdentidadSync {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentidadSync")
            .field("clave_publica_hex", &self.clave_publica_hex())
            .field("semilla", &"[REDACTADO]")
            .finish()
    }
}

/// Parámetros para emitir un nuevo QR de vinculación desde el Principal (`SYN-05`).
#[derive(Debug, Clone)]
pub struct ParametrosQrVinculacion {
    /// Nombre visible del negocio.
    pub negocio_nombre: String,
    /// Identificador del local asignado a la secundaria.
    pub local_id: LocalId,
    /// Nombre visible del local asignado.
    pub local_nombre: String,
    /// Identificador del dispositivo principal.
    pub principal_device_id: String,
    /// Direcciones `ip:puerto` LAN/hotspot alcanzables.
    pub endpoints: Vec<String>,
    /// Campo heredado; un valor no vacío se rechaza.
    pub relay_url: Option<String>,
    /// Campo heredado; un valor no vacío se rechaza.
    pub relay_sala: Option<String>,
    /// Vigencia en milisegundos (mínimo 60 s, máximo 24 h).
    pub ttl_ms: i64,
}

/// Cuerpo firmado de un QR de vinculación (`SYN-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PayloadQrCanonico {
    v: u16,
    negocio_nombre: String,
    local_id: String,
    local_nombre: String,
    principal_device_id: String,
    principal_pub_hex: String,
    token_efimero_hex: String,
    endpoints: Vec<String>,
    relay_url: Option<String>,
    relay_sala: Option<String>,
    emitido_en_ms: i64,
    expira_en_ms: i64,
}

/// QR de emparejamiento firmado por el dispositivo Principal (`SYN-05`, `SEC-04`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrVinculacion {
    /// Versión del esquema QR (`1`).
    pub v: u16,
    /// Nombre del negocio.
    pub negocio_nombre: String,
    /// Local asignado a la secundaria.
    pub local_id: String,
    /// Nombre legible del local.
    pub local_nombre: String,
    /// ID del dispositivo Principal.
    pub principal_device_id: String,
    /// Clave pública `Ed25519` del Principal (64 hex).
    pub principal_pub_hex: String,
    /// Token efímero de 32 bytes (64 hex) para derivación de clave de sesión.
    pub token_efimero_hex: String,
    /// Endpoints TCP `host:puerto` locales (hotspot / Wi-Fi).
    pub endpoints: Vec<String>,
    /// Campo heredado; los QR nuevos lo devuelven en `None`.
    pub relay_url: Option<String>,
    /// Campo heredado; los QR nuevos lo devuelven en `None`.
    pub relay_sala: Option<String>,
    /// Instante de emisión UTC (ms).
    pub emitido_en_ms: i64,
    /// Instante de expiración UTC (ms).
    pub expira_en_ms: i64,
    /// Firma `Ed25519` del Principal (128 hex).
    pub firma_hex: String,
}

impl fmt::Debug for QrVinculacion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QrVinculacion")
            .field("v", &self.v)
            .field("local_id", &self.local_id)
            .field("principal_device_id", &self.principal_device_id)
            .field("token_resumen", &self.token_resumen())
            .field("endpoints", &self.endpoints)
            .field("expira_en_ms", &self.expira_en_ms)
            .finish_non_exhaustive()
    }
}

impl QrVinculacion {
    /// Genera y firma un nuevo QR efímero de vinculación (`SYN-05`).
    pub fn generar(
        identidad: &IdentidadSync,
        params: ParametrosQrVinculacion,
        ahora: Instante,
    ) -> AppResult<Self> {
        if params
            .relay_url
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty())
            || params
                .relay_sala
                .as_deref()
                .is_some_and(|v| !v.trim().is_empty())
        {
            return Err(crate::canal::relay_no_habilitado());
        }
        let mut token = [0_u8; 32];
        llenar_aleatorio(&mut token)?;
        let token_hex = Hex::codificar(&token);
        token.zeroize();

        let ttl = params.ttl_ms.clamp(60_000, 86_400_000);
        let emitido_en_ms = ahora.epoch_ms();
        let expira_en_ms = emitido_en_ms
            .checked_add(ttl)
            .ok_or(VXPMError::RelojInvalido)?;
        let principal_pub_hex = identidad.clave_publica_hex();
        let negocio = params.negocio_nombre.trim().to_owned();
        let local_nom = params.local_nombre.trim().to_owned();
        let endpoints: Vec<String> = params
            .endpoints
            .into_iter()
            .map(|e| e.trim().to_owned())
            .filter(|e| !e.is_empty())
            .collect();

        let payload = PayloadQrCanonico {
            v: VERSION_QR_SYNC,
            negocio_nombre: if negocio.is_empty() {
                "Mi Negocio".to_owned()
            } else {
                negocio
            },
            local_id: params.local_id.as_str().to_owned(),
            local_nombre: if local_nom.is_empty() {
                params.local_id.as_str().to_owned()
            } else {
                local_nom
            },
            principal_device_id: params.principal_device_id.trim().to_owned(),
            principal_pub_hex,
            token_efimero_hex: token_hex,
            endpoints,
            // Los campos heredados se conservan en el tipo, pero VXP-M no emite
            // configuraciones relay ni sus credenciales.
            relay_url: None,
            relay_sala: None,
            emitido_en_ms,
            expira_en_ms,
        };
        let bytes_firma = bytes_a_firmar(&payload)?;
        let firma = identidad.firmar(&bytes_firma);

        Ok(Self {
            v: payload.v,
            negocio_nombre: payload.negocio_nombre,
            local_id: payload.local_id,
            local_nombre: payload.local_nombre,
            principal_device_id: payload.principal_device_id,
            principal_pub_hex: payload.principal_pub_hex,
            token_efimero_hex: payload.token_efimero_hex,
            endpoints: payload.endpoints,
            relay_url: payload.relay_url,
            relay_sala: payload.relay_sala,
            emitido_en_ms: payload.emitido_en_ms,
            expira_en_ms: payload.expira_en_ms,
            firma_hex: Hex::codificar(firma.como_bytes()),
        })
    }

    /// Codifica el QR en texto portable `MVXSYNC1:<json>`.
    pub fn codificar(&self) -> AppResult<String> {
        if self
            .relay_url
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty())
            || self
                .relay_sala
                .as_deref()
                .is_some_and(|v| !v.trim().is_empty())
        {
            return Err(crate::canal::relay_no_habilitado());
        }
        let json = serde_json::to_string(self).map_err(|_| VXPMError::SyncQrInvalido)?;
        Ok(format!("{PREFIJO_QR_SYNC}{json}"))
    }

    /// Decodifica una cadena `MVXSYNC1:<json>` sin validar expiración todavía.
    pub fn decodificar(entrada: &str) -> AppResult<Self> {
        let limpio = entrada.trim();
        let Some(cuerpo) = limpio.strip_prefix(PREFIJO_QR_SYNC) else {
            return Err(VXPMError::SyncQrInvalido);
        };
        let qr: Self = serde_json::from_str(cuerpo).map_err(|_| VXPMError::SyncQrInvalido)?;
        if qr.v != VERSION_QR_SYNC {
            return Err(VXPMError::SyncQrInvalido);
        }
        Ok(qr)
    }

    /// Verifica versión, longitudes, vigencia y firma `Ed25519` estricta (`SYN-05`).
    pub fn verificar(&self, ahora: Instante) -> AppResult<[u8; 32]> {
        if self
            .relay_url
            .as_deref()
            .is_some_and(|v| !v.trim().is_empty())
            || self
                .relay_sala
                .as_deref()
                .is_some_and(|v| !v.trim().is_empty())
        {
            return Err(crate::canal::relay_no_habilitado());
        }
        if self.v != VERSION_QR_SYNC || self.principal_device_id.trim().is_empty() {
            return Err(VXPMError::SyncQrInvalido);
        }
        let loc_res = LocalId::parsear(self.local_id.clone());
        let _ = loc_res.map_err(|_| VXPMError::SyncQrInvalido)?;
        if self.expira_en_ms <= self.emitido_en_ms || ahora.epoch_ms() > self.expira_en_ms {
            return Err(VXPMError::SyncQrInvalido);
        }
        let token = Hex::decodificar_fijo::<32>(&self.token_efimero_hex)
            .map_err(|_| VXPMError::SyncQrInvalido)?;
        let pub_bytes = Hex::decodificar_fijo::<LONGITUD_CLAVE_ED25519>(&self.principal_pub_hex)
            .map_err(|_| VXPMError::SyncQrInvalido)?;
        let firma_bytes = Hex::decodificar_fijo::<LONGITUD_FIRMA_ED25519>(&self.firma_hex)
            .map_err(|_| VXPMError::SyncQrInvalido)?;
        let clave_pub =
            ClavePublicaEd25519::desde_bytes(pub_bytes).map_err(|_| VXPMError::SyncQrInvalido)?;
        let firma = FirmaEd25519::desde_bytes(firma_bytes);

        let canon = PayloadQrCanonico {
            v: self.v,
            negocio_nombre: self.negocio_nombre.clone(),
            local_id: self.local_id.clone(),
            local_nombre: self.local_nombre.clone(),
            principal_device_id: self.principal_device_id.clone(),
            principal_pub_hex: self.principal_pub_hex.clone(),
            token_efimero_hex: self.token_efimero_hex.clone(),
            endpoints: self.endpoints.clone(),
            relay_url: self.relay_url.clone(),
            relay_sala: self.relay_sala.clone(),
            emitido_en_ms: self.emitido_en_ms,
            expira_en_ms: self.expira_en_ms,
        };
        let msg = bytes_a_firmar(&canon)?;
        Signer::verify(&clave_pub, &msg, &firma).map_err(|_| VXPMError::SyncQrInvalido)?;
        Ok(token)
    }

    /// Resumen visual corto del token (8 chars hex) seguro para soporte y UI (`SEC-07`).
    #[must_use]
    pub fn token_resumen(&self) -> String {
        self.token_efimero_hex.chars().take(8).collect()
    }
}

fn bytes_a_firmar(payload: &PayloadQrCanonico) -> AppResult<Vec<u8>> {
    let json = serde_json::to_vec(payload).map_err(|_| VXPMError::SyncQrInvalido)?;
    let mut salida = Vec::with_capacity(DOMINIO_FIRMA_QR.len() + 1 + json.len());
    salida.extend_from_slice(DOMINIO_FIRMA_QR);
    salida.push(0x00);
    salida.extend_from_slice(&json);
    Ok(salida)
}
