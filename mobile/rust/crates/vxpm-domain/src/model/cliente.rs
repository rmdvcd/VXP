// DB-10, MOD-09
//! Entidad `ClienteFijo` con validación de carnet de identidad cubano (11 dígitos).

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, EntidadId, LocalId};

use crate::validacion::{texto_requerido, validar_ci_cubano, validar_telefono_cuba};

const MAX_NOMBRE_CLIENTE: usize = 120;

/// Cliente habitual registrado en un local (`DB-10`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClienteFijo {
    id: EntidadId,
    local_id: LocalId,
    nombre: String,
    ci: String,
    telefono: Option<String>,
    activo: bool,
}

impl ClienteFijo {
    /// Crea un cliente fijo validando nombre no vacío, CI de 11 dígitos y teléfono cubano opcional.
    pub fn nuevo(
        id: EntidadId,
        local_id: LocalId,
        nombre: &str,
        ci: &str,
        telefono: Option<&str>,
        activo: bool,
    ) -> AppResult<Self> {
        let tel_validado = match telefono.map(str::trim).filter(|s| !s.is_empty()) {
            Some(t) => Some(validar_telefono_cuba(t)?),
            None => None,
        };
        Ok(Self {
            id,
            local_id,
            nombre: texto_requerido(nombre, "nombre del cliente", MAX_NOMBRE_CLIENTE)?,
            ci: validar_ci_cubano(ci)?,
            telefono: tel_validado,
            activo,
        })
    }

    /// Identificador del cliente.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Local donde está registrado.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Nombre completo.
    #[must_use]
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Carnet de identidad cubano (11 dígitos normalizados).
    #[must_use]
    pub fn ci(&self) -> &str {
        &self.ci
    }

    /// Teléfono normalizado (`+53XXXXXXXX`), si se informó.
    #[must_use]
    pub fn telefono(&self) -> Option<&str> {
        self.telefono.as_deref()
    }

    /// Estado activo.
    #[must_use]
    pub const fn esta_activo(&self) -> bool {
        self.activo
    }
}
