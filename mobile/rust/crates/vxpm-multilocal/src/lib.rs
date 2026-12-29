// RUST-08, ARQ-14, LOC-01..08, TST-14
//! Crate multi-local de `VXPM`: `LocalManager`, `LocalActivo`, `Consolidado` y aislamiento
//! por rol (`Principal` vs `Secundaria`).

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod consolidado;
pub mod contexto;
pub mod gestor;

pub use consolidado::{Consolidado, ResumenLocal};
pub use contexto::{ContextoDispositivo, LocalActivo};
pub use gestor::LocalManager;
