//! Núcleo canónico heredado de VXP.
//!
//! Esta fachada reúne los tipos base y los modelos de dominio que ya usa VXP-M.
//! Android e iOS siguen consumiendo `vxpm-ffi`; el servidor migrará a estas
//! entidades sin duplicar sus modelos ni cambiar la frontera native.
//!
//! La dependencia del código heredado es `PROPRIETARY`. La capa `vxp-web-core`
//! conserva por separado la compatibilidad MIT del servidor actual.

// Compatibilidad temporal para el servidor; se sustituirá por entidades
// heredadas sin cambiar los DTO HTTP ni la frontera UniFFI.
pub use vxp_web_core::{extra, model, sync};
pub use vxpm_core::*;
pub use vxpm_domain::model::*;
pub use vxpm_domain::usecase::*;
pub use vxpm_domain::vxpm_politicas::*;

pub mod conversiones;

/// Modelos heredados accesibles explícitamente para adaptadores de migración.
pub mod legacy {
    pub use vxpm_core::*;
    pub use vxpm_domain::model::*;
}
