// RUST-04, LIC-08, SYN-07
//! Hashing `SHA-256` con separación explícita de dominio para `DeviceId` y huellas de sync.

use vxpm_core::Hex;
use sha2::{Digest, Sha256};

const DOMINIO_DISPOSITIVO: &[u8] = b"VXPM-DEVICE-ID-V1";
const DOMINIO_COMANDO_SYNC: &[u8] = b"VXPM-SYNC-CMD-V1";

/// Resumen `SHA-256` de 32 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResumenSha256([u8; 32]);

impl ResumenSha256 {
    /// Devuelve los 32 bytes del resumen.
    #[must_use]
    pub const fn como_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Representación hexadecimal en minúsculas (64 caracteres).
    #[must_use]
    pub fn a_hex(&self) -> String {
        Hex::codificar(&self.0)
    }
}

/// Calcula `SHA-256` directo sobre `datos`.
#[must_use]
pub fn hash_sha256(datos: &[u8]) -> ResumenSha256 {
    let mut hasher = Sha256::new();
    hasher.update(datos);
    ResumenSha256(hasher.finalize().into())
}

/// Calcula `SHA-256(dominio || 0x00 || len_u64_be || datos)` evitando colisiones entre dominios.
#[must_use]
pub fn hash_con_dominio(dominio: &[u8], datos: &[u8]) -> ResumenSha256 {
    let mut hasher = Sha256::new();
    hasher.update(dominio);
    hasher.update([0x00]);
    let longitud = u64::try_from(datos.len()).unwrap_or(u64::MAX);
    hasher.update(longitud.to_be_bytes());
    hasher.update(datos);
    ResumenSha256(hasher.finalize().into())
}

/// Deriva una huella estable y sin PII del identificador crudo del dispositivo (`RUST-04`, `LIC-08`).
#[must_use]
pub fn hash_dispositivo(material_plataforma: &[u8]) -> ResumenSha256 {
    hash_con_dominio(DOMINIO_DISPOSITIVO, material_plataforma)
}

/// Calcula la huella canónica de un comando de sincronización (`DB-16`, `SYN-07`).
#[must_use]
pub fn huella_comando(payload_canonico: &[u8]) -> ResumenSha256 {
    hash_con_dominio(DOMINIO_COMANDO_SYNC, payload_canonico)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separacion_de_dominios_evita_colision() {
        let entrada = b"mismo-contenido";
        assert_ne!(hash_dispositivo(entrada), huella_comando(entrada));
        assert_ne!(hash_dispositivo(entrada), hash_sha256(entrada));
    }
}
