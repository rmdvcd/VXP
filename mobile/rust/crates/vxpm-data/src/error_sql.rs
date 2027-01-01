// RUST-03, ARQ-08, SEC-07
//! Traducción privada de errores `rusqlite`/`SQLCipher` a [`VXPMError`] sin filtrar SQL.

use rusqlite::{ffi, Error as SqlError, ErrorCode};
use vxpm_core::VXPMError;

/// Traduce un error de `rusqlite` a una variante estable `MVX-*`.
pub(crate) fn mapear_error(err: &SqlError, contexto: &str) -> VXPMError {
    match err {
        SqlError::SqliteFailure(ffi_err, mensaje) => {
            if ffi_err.code == ErrorCode::NotADatabase {
                return VXPMError::BaseDatosClaveInvalida;
            }
            let texto = mensaje.as_deref().unwrap_or("");
            if let Some(entidad) = texto.strip_prefix("MVX_INMUTABLE:") {
                return VXPMError::RegistroInmutable {
                    entidad: entidad.trim().to_owned(),
                };
            }
            if texto.contains("MVX_ULTIMO_LOCAL") {
                return VXPMError::UltimoLocalActivo;
            }
            match ffi_err.extended_code {
                ffi::SQLITE_CONSTRAINT_UNIQUE | ffi::SQLITE_CONSTRAINT_PRIMARYKEY => {
                    if texto.contains("turno.local_id")
                        || texto.contains("idx_turno_unico_abierto_por_local")
                    {
                        VXPMError::TurnoYaAbierto
                    } else if texto.contains("elaboracion.producto_id") {
                        VXPMError::RecetaDuplicada
                    } else {
                        VXPMError::RegistroDuplicado {
                            detalle: contexto.to_owned(),
                        }
                    }
                }
                ffi::SQLITE_CONSTRAINT_FOREIGNKEY => VXPMError::ReferenciaInvalida {
                    detalle: contexto.to_owned(),
                },
                ffi::SQLITE_CONSTRAINT_TRIGGER => {
                    if let Some((_, resto)) = texto.split_once("MVX_INMUTABLE:") {
                        VXPMError::RegistroInmutable {
                            entidad: resto.trim().to_owned(),
                        }
                    } else {
                        VXPMError::BaseDatosError
                    }
                }
                _ => VXPMError::BaseDatosError,
            }
        }
        SqlError::QueryReturnedNoRows => VXPMError::NoEncontrado {
            entidad: contexto.to_owned(),
        },
        _ => VXPMError::BaseDatosError,
    }
}
