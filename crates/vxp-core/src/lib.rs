//! Dominio compartible de VXP.
//!
//! Este crate no depende de Tauri, Axum ni de las interfaces nativas. Los
//! adaptadores de persistencia y red se implementan fuera de este módulo.

pub mod ffi;
pub mod model;
pub mod sync;

uniffi::setup_scaffolding!();
