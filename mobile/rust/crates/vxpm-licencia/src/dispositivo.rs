// LIC-08, RUST-05, SEC-07
//! Identificador de dispositivo estable, normalizado y sin PII (`DeviceId`).

use std::fmt;

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, Hex, VXPMError};
use vxpm_crypto::hash_dispositivo;

/// Longitud exacta en caracteres hexadecimales de un [`DeviceId`] (`SHA-256`).
pub const LONGITUD_DEVICE_ID_HEX: usize = 64;

/// Huella `SHA-256` (64 hex minúsculas) derivada del identificador nativo de la plataforma.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeviceId(String);

impl DeviceId {
    /// Deriva un [`DeviceId`] canónico a partir del material estable aportado por la plataforma.
    ///
    /// Rechaza material vacío o solo espacios para evitar vinculaciones triviales.
    pub fn desde_material_plataforma(material: &[u8]) -> AppResult<Self> {
        if material.iter().all(u8::is_ascii_whitespace) {
            return Err(VXPMError::CampoVacio {
                campo: "identificador de dispositivo".to_owned(),
            });
        }
        Ok(Self(hash_dispositivo(material).a_hex()))
    }

    /// Parsea un [`DeviceId`] ya derivado (64 caracteres hexadecimales; normaliza a minúsculas).
    pub fn parsear(hex: &str) -> AppResult<Self> {
        let bytes = Hex::decodificar_fijo::<32>(hex.trim())?;
        Ok(Self(Hex::codificar(&bytes)))
    }

    /// Devuelve los 64 caracteres hexadecimales en minúsculas.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Código corto legible para soporte técnico (`XXXX-XXXX`, primeros 8 hex en mayúsculas).
    #[must_use]
    pub fn resumen_soporte(&self) -> String {
        let prefijo = &self.0[..8].to_ascii_uppercase();
        format!("{}-{}", &prefijo[..4], &prefijo[4..])
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Contrato que cada plataforma móvil (`Android`, `iOS`) implementa para aportar su `DeviceId`.
///
/// La verificación criptográfica permanece 100 % en Rust (`LIC-13`).
pub trait ProveedorDeviceId: Send + Sync {
    /// Devuelve el [`DeviceId`] estable del dispositivo actual.
    fn obtener_device_id(&self) -> AppResult<DeviceId>;
}

/// Proveedor fijo para pruebas deterministas y entornos de integración.
#[derive(Debug, Clone)]
pub struct ProveedorDeviceIdFijo(DeviceId);

impl ProveedorDeviceIdFijo {
    /// Construye un proveedor que siempre devuelve `id`.
    #[must_use]
    pub const fn nuevo(id: DeviceId) -> Self {
        Self(id)
    }
}

impl ProveedorDeviceId for ProveedorDeviceIdFijo {
    fn obtener_device_id(&self) -> AppResult<DeviceId> {
        Ok(self.0.clone())
    }
}
