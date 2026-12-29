// RUST-03, LOC-02, REG-13
//! Repositorios `SQLCipher` aislados por `local_id` para todas las entidades `DB-01..DB-19`.

pub mod auditoria;
pub mod catalogo;
pub mod cliente;
pub mod config;
pub mod gestion;
pub mod licencia;
pub mod local;
pub mod perfil;
pub mod precio;
pub mod sync;
pub mod turno;
pub mod venta;

pub use auditoria::AuditoriaRepo;
pub use catalogo::{InsumoRepo, ProductoRepo, ServicioRepo};
pub use cliente::ClienteRepo;
pub use config::ConfigRepo;
pub use gestion::GestionRepo;
pub use licencia::LicenciaRepo;
pub use local::LocalRepo;
pub use perfil::PerfilRepo;
pub use precio::PrecioRepo;
pub use sync::SyncRepo;
pub use turno::TurnoRepo;
pub use venta::VentaRepo;

use vxpm_core::{AppResult, VXPMError, ModoUso, Rol};

/// Convierte `bool` a entero `SQLite` (`0` o `1`).
pub(crate) const fn bool_a_sql(valor: bool) -> i64 {
    if valor {
        1
    } else {
        0
    }
}

/// Convierte entero `SQLite` (`0` o `1`) a `bool`.
pub(crate) const fn sql_a_bool(valor: i64) -> AppResult<bool> {
    match valor {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(VXPMError::BaseDatosError),
    }
}

/// Serializa [`Rol`] a su código canónico en `SQLite`.
pub(crate) const fn rol_a_sql(rol: Rol) -> &'static str {
    match rol {
        Rol::Principal => "PRINCIPAL",
        Rol::Secundaria => "SECUNDARIA",
    }
}

/// Parsea [`Rol`] desde su código canónico en `SQLite`.
pub(crate) fn sql_a_rol(valor: &str) -> AppResult<Rol> {
    match valor {
        "PRINCIPAL" => Ok(Rol::Principal),
        "SECUNDARIA" => Ok(Rol::Secundaria),
        _ => Err(VXPMError::BaseDatosError),
    }
}

/// Serializa [`ModoUso`] a su código canónico en `SQLite`.
pub(crate) const fn modo_uso_a_sql(modo: ModoUso) -> &'static str {
    match modo {
        ModoUso::MonoUsuario => "MONO_USUARIO",
        ModoUso::Multiusuario => "MULTIUSUARIO",
    }
}

/// Parsea [`ModoUso`] desde su código canónico en `SQLite`.
pub(crate) fn sql_a_modo_uso(valor: &str) -> AppResult<ModoUso> {
    match valor {
        "MONO_USUARIO" => Ok(ModoUso::MonoUsuario),
        "MULTIUSUARIO" => Ok(ModoUso::Multiusuario),
        _ => Err(VXPMError::BaseDatosError),
    }
}
