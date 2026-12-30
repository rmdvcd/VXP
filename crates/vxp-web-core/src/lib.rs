//! Capa de compatibilidad del modelo web de VXP.
//!
//! `vxp-core` expone el dominio heredado; este crate conserva temporalmente los
//! tipos que el servidor y la API ya consumen para migrarlos sin interrupción.

pub mod extra;
pub mod model;
pub mod sync;

// Contrato público compartido también por los adaptadores móviles.
pub use model::{Permission, Role};
