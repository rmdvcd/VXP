// ARQ-11, ARQ-12, ARQ-13, RUST-01, USR-01..04
//! Roles en runtime y modos de uso de `VXPM`.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{AppResult, VXPMError};

/// Rol del dispositivo decidido en runtime (mismo binario en las 3 plataformas, `ARQ-11`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Rol {
    /// Dueño del negocio: autoridad de BD, licencia, respaldo, locales y empleados (`USR-03`).
    Principal,
    /// Empleado: opera en su local asignado y envía comandos al principal (`USR-04`).
    Secundaria,
}

impl Rol {
    /// Etiqueta legible en español (Cuba).
    #[must_use]
    pub const fn etiqueta(self) -> &'static str {
        match self {
            Self::Principal => "Principal (dueño)",
            Self::Secundaria => "Secundaria (empleado)",
        }
    }

    /// Indica si el rol puede administrar licencia, respaldos, locales y empleados.
    #[must_use]
    pub const fn puede_administrar(self) -> bool {
        matches!(self, Self::Principal)
    }

    /// Exige rol [`Rol::Principal`], devolviendo [`VXPMError::PermisoDenegado`] en caso contrario.
    pub fn exigir_principal(self) -> AppResult<()> {
        match self {
            Self::Principal => Ok(()),
            Self::Secundaria => Err(VXPMError::PermisoDenegado {
                rol: self.etiqueta().to_owned(),
            }),
        }
    }
}

impl fmt::Display for Rol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.etiqueta())
    }
}

/// Modo de operación del negocio (`ARQ-13`, `USR-01`, `USR-02`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModoUso {
    /// Un solo dispositivo completamente offline, sin sincronización.
    MonoUsuario,
    /// Dispositivo principal más N secundarias vinculadas.
    Multiusuario,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permisos_de_rol() {
        assert!(Rol::Principal.puede_administrar());
        assert!(Rol::Principal.exigir_principal().is_ok());
        assert!(!Rol::Secundaria.puede_administrar());
        assert!(matches!(
            Rol::Secundaria.exigir_principal(),
            Err(VXPMError::PermisoDenegado { .. })
        ));
    }
}
