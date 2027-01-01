//! Capa de compatibilidad del modelo web de VXP.
//!
//! `vxp-core` expone el dominio heredado; este crate conserva temporalmente los
//! tipos que el servidor y la API ya consumen para migrarlos sin interrupción.

pub mod business;
pub mod extra;
pub mod model;
pub mod sync;

// Contrato público compartido también por los adaptadores móviles.
pub use business::BusinessRecord;
pub use model::{
    capabilities_for_legacy_permissions, legacy_permissions_for_capabilities, Capability, Permission,
    Role,
};
