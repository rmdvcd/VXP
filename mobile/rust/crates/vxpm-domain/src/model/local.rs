// DB-01, LOC-01, ARQ-14
//! Entidad de primer nivel `Local` comercial.

use vxpm_core::{AppResult, Instante, LocalId, VXPMError};
use serde::{Deserialize, Serialize};

use crate::validacion::{texto_opcional, texto_requerido};

const MAX_NOMBRE_LOCAL: usize = 80;
const MAX_DIRECCION_LOCAL: usize = 160;

/// Sucursal o punto de venta del negocio (`DB-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Local {
    id: LocalId,
    nombre: String,
    direccion: Option<String>,
    activo: bool,
    creado_en: Instante,
}

impl Local {
    /// Crea un local validado (activo por defecto).
    pub fn nuevo(
        id: LocalId,
        nombre: &str,
        direccion: Option<&str>,
        activo: bool,
        creado_en: Instante,
    ) -> AppResult<Self> {
        Ok(Self {
            id,
            nombre: texto_requerido(nombre, "nombre del local", MAX_NOMBRE_LOCAL)?,
            direccion: texto_opcional(direccion, "dirección del local", MAX_DIRECCION_LOCAL)?,
            activo,
            creado_en,
        })
    }

    /// Identificador único del local.
    #[must_use]
    pub const fn id(&self) -> &LocalId {
        &self.id
    }

    /// Nombre visible del local.
    #[must_use]
    pub fn nombre(&self) -> &str {
        &self.nombre
    }

    /// Dirección física opcional.
    #[must_use]
    pub fn direccion(&self) -> Option<&str> {
        self.direccion.as_deref()
    }

    /// Indica si el local está activo.
    #[must_use]
    pub const fn esta_activo(&self) -> bool {
        self.activo
    }

    /// Instante de creación UTC.
    #[must_use]
    pub const fn creado_en(&self) -> Instante {
        self.creado_en
    }

    /// Exige que el local esté activo antes de registrar operaciones.
    pub const fn exigir_activo(&self) -> AppResult<()> {
        if self.activo {
            Ok(())
        } else {
            Err(VXPMError::LocalInactivo)
        }
    }

    /// Devuelve una copia inmutable con estado `activo` actualizado.
    #[must_use]
    pub fn con_activo(&self, activo: bool) -> Self {
        let mut copia = self.clone();
        copia.activo = activo;
        copia
    }
}
