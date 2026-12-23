//! Dominio compartido de VXP.
//!
//! Este crate no depende de Axum ni de las interfaces web. Los adaptadores de
//! persistencia y red se implementan fuera de este módulo.

pub mod extra;
pub mod model;
pub mod sync;
