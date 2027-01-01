// LOC-03, LOC-05, USR-03, USR-04, USR-06, RUST-08
//! Selección de [`LocalActivo`] y [`ContextoDispositivo`] (principal vs secundaria atada a local).

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, LocalId, Rol, VXPMError};

/// Selección activa en la barra superior de la aplicación (`LOC-03`, `LOC-04`, `UI-12`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LocalActivo {
    /// Vista filtrada a un único local.
    Unico(LocalId),
    /// Vista consolidada `"Todos los locales"` (**solo `Rol::Principal`**, `LOC-04`).
    TodosLosLocales,
}

impl LocalActivo {
    pub(crate) const MARCADOR_TODOS: &'static str = "__TODOS__";

    /// Serializa para `ConfigRepo` (`local_activo_id`).
    #[must_use]
    pub fn a_valor_config(&self) -> &str {
        match self {
            Self::Unico(id) => id.as_str(),
            Self::TodosLosLocales => Self::MARCADOR_TODOS,
        }
    }

    /// Parsea el valor guardado en `ConfigRepo`.
    pub fn desde_valor_config(valor: &str) -> AppResult<Self> {
        let limpio = valor.trim();
        if limpio == Self::MARCADOR_TODOS {
            Ok(Self::TodosLosLocales)
        } else {
            Ok(Self::Unico(LocalId::parsear(limpio.to_owned())?))
        }
    }
}

/// Identidad de autorización del dispositivo en tiempo de ejecución (`ARQ-12`, `LOC-05`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContextoDispositivo {
    /// Dueño del negocio: acceso completo a todos los locales y vista consolidada (`USR-03`).
    Principal,
    /// Empleado: atado estrictamente a un `local_id` asignado (`USR-04`, `USR-06`, `LOC-05`).
    Secundaria {
        /// Único local autorizado para este dispositivo.
        local_asignado: LocalId,
    },
}

impl ContextoDispositivo {
    /// Rol canónico del dispositivo (`FFI-10`).
    #[must_use]
    pub const fn rol(&self) -> Rol {
        match self {
            Self::Principal => Rol::Principal,
            Self::Secundaria { .. } => Rol::Secundaria,
        }
    }

    /// Exige que el dispositivo sea `Principal`.
    pub fn exigir_principal(&self) -> AppResult<()> {
        match self {
            Self::Principal => Ok(()),
            Self::Secundaria { .. } => Err(VXPMError::PermisoDenegado {
                rol: "Secundaria".to_owned(),
            }),
        }
    }

    /// Verifica si el dispositivo tiene permiso para consultar/operar sobre `local_id`.
    pub fn exigir_acceso_local(&self, local_id: &LocalId) -> AppResult<()> {
        match self {
            Self::Principal => Ok(()),
            Self::Secundaria { local_asignado } if local_asignado == local_id => Ok(()),
            Self::Secundaria { .. } => Err(VXPMError::LocalNoAsignado),
        }
    }

    /// Indica si la interfaz debe mostrar el selector de local (`UI-12`, `LOC-05`).
    #[must_use]
    pub const fn puede_cambiar_de_local(&self) -> bool {
        matches!(self, Self::Principal)
    }
}
