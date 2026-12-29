// RUST-05, LIC-01..17, SEC-03, REG-07, DIS-08
//! Crate de **verificación** de licencias `Ed25519` de `VXPM` (`FAS-03`).
//!
//! Este crate **nunca firma licencias ni contiene claves privadas** (`LIC-01`, `LIC-02`,
//! `REG-07`, `DIS-08`). La emisión de licencias vive en una aplicación privada Android Kotlin
//! exclusiva del dueño fuera de este repositorio (`LIC-18`, `docs/emisor-licencias-contrato.md`).

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod aad;
pub mod base;
pub mod codec;
pub mod dispositivo;
pub mod gestor;
pub mod redeem;
pub mod secundaria;
pub mod trust;

pub use aad::{
    construir_aad_licencia, construir_aad_revocaciones, construir_aad_solicitud,
    construir_aad_subtoken, CamposAadLicencia, VERSION_PROTOCOLO_LICENCIA,
};
pub use codec::{
    extraer_codigo_desde_entrada, CodigoLicencia, DatosSolicitudLicencia, LicenciaCorta,
    ListaRevocaciones, PayloadLicencia, PayloadRevocaciones, PayloadSubToken, SolicitudCifrada,
    SubToken,
};
pub use dispositivo::{DeviceId, ProveedorDeviceId, ProveedorDeviceIdFijo};
#[cfg(debug_assertions)]
pub use gestor::ModoDesarrollo;
pub use gestor::{
    modo_desarrollo_disponible, DestinoRaiz, LicenciaTransferida, LicenseManager, LicenseState,
    LicenseValidator, MotivoRechazo, RegistroTrial,
};
pub use redeem::{
    PeticionCanje, RedeemClient, RedeemClientOffline, RedeemContract, ResultadoCanje,
};
pub use secundaria::{PermisoSecundariaVerificado, VerificadorPermisoSecundaria};
pub use trust::{
    crear_emisor_confiable, EmisorConfiable, TrustDirectory, DIRECTORIO_BOOTSTRAP_JSON,
    VENTANA_FRESCURA_SOLICITUD_MS,
};
