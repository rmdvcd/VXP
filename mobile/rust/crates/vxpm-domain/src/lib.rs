// RUST-02, ARQ-01, ARQ-06, ARQ-14, REG-02, REG-13
//! Modelos inmutables y contratos `UseCase` del dominio `VXPM`.
//!
//! Toda entidad de negocio exige `local_id: LocalId` desde el día uno (`ARQ-14`).
//! La aritmética de punto flotante está prohibida a nivel de compilador (`REG-02`).

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod model;
pub mod vxpm_politicas;
pub mod usecase;
pub(crate) mod validacion;

pub use usecase::{AdvertenciaDominio, ResultadoConAvisos, UseCase};
