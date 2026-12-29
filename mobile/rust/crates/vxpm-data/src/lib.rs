// RUST-03, ARQ-02, ARQ-04, ARQ-15, DB-01..DB-22, LOC-01, LOC-02, SEC-01, SEC-08
//! Persistencia única cifrada con `SQLCipher` (`AES-256`), migraciones versionadas y
//! repositorios aislados por `local_id` para `VXPM`.
//!
//! Ningún tipo de `rusqlite` se expone en la API pública (`ARQ-02`).
//! La aritmética de punto flotante y el código `unsafe` están prohibidos a nivel de crate.

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod clave;
pub mod conexion;
pub(crate) mod error_sql;
pub mod migraciones;
pub mod repo;

pub use clave::{ClaveBaseDatos, ProveedorClaveBd, LONGITUD_CLAVE_BD};
pub use conexion::{BaseDatos, EstadoPragmas, TransaccionBd};
pub use migraciones::{Migracion, RegistroMigracion, VERSION_ESQUEMA_ACTUAL};
pub use repo::{
    AuditoriaRepo, ClienteRepo, ConfigRepo, GestionRepo, InsumoRepo, LicenciaRepo, LocalRepo,
    PerfilRepo, PrecioRepo, ProductoRepo, ServicioRepo, SyncRepo, TurnoRepo, VentaRepo,
};
