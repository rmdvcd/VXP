// RUST-04, ARQ-02, SEC-02, SEC-03, SEC-06, SEC-07, LIC-02
//! Primitivas criptográficas de `VXPM` encapsuladas detrás de tipos propios.
//!
//! Ningún tipo de `chacha20poly1305`, `argon2` ni `ed25519-dalek` se expone en la API pública.
//! Este crate **no** contiene claves privadas ni lógica de emisión de licencias (`REG-07`).

#![forbid(unsafe_code)]

pub mod aead;
pub mod almacen;
pub mod firma;
pub mod hash;
pub mod kdf;

pub use aead::{
    Aead, ClaveAead, NonceAead, LONGITUD_CLAVE_AEAD, LONGITUD_NONCE_AEAD, LONGITUD_TAG_AEAD,
};
pub use almacen::{AlmacenArchivo, AlmacenBytes, AlmacenMemoria, SecureDataStore};
pub use firma::{
    ClavePublicaEd25519, ClaveSecretaEd25519, FirmaEd25519, Signer, LONGITUD_CLAVE_ED25519,
    LONGITUD_FIRMA_ED25519,
};
pub use hash::{hash_con_dominio, hash_dispositivo, hash_sha256, huella_comando, ResumenSha256};
pub use kdf::{
    ClaveDerivada, Kdf, ParametrosKdf, SalKdf, LONGITUD_SAL_MIN, MEMORIA_KIB_MIN,
    MEMORIA_KIB_POR_DEFECTO,
};

use vxpm_core::{AppResult, VXPMError};

/// Llena un búfer con bytes criptográficamente seguros del sistema operativo.
pub fn llenar_aleatorio(destino: &mut [u8]) -> AppResult<()> {
    getrandom::getrandom(destino).map_err(|_| VXPMError::CriptoAleatoriedad)
}
