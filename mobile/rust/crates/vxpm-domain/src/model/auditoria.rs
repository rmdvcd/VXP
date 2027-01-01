// DB-17, SEC-08
//! Registro de auditoría *append-only* (inmutable y no borrable desde la UI).

use serde::{Deserialize, Serialize};
use vxpm_core::{AppResult, EntidadId, Instante, LocalId};

use crate::validacion::{texto_opcional, texto_requerido};

const MAX_ENTIDAD: usize = 48;
const MAX_AUTOR: usize = 80;
const MAX_SNAPSHOT_JSON: usize = 65_536;

/// Acción registrada en la bitácora de auditoría.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AccionAuditoria {
    /// Alta de entidad.
    Crear,
    /// Modificación regular.
    Actualizar,
    /// Corrección auditada (p. ej. modificación de venta, `DB-06`).
    Corregir,
    /// Desactivación lógica.
    Desactivar,
    /// Cierre de turno.
    Cerrar,
    /// Revocación de secundaria o credencial.
    Revocar,
}

/// Entrada inmutable de la tabla `auditoria` (`DB-17`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistroAuditoria {
    id: EntidadId,
    entidad: String,
    entidad_id: EntidadId,
    local_id: LocalId,
    accion: AccionAuditoria,
    antes_json: Option<String>,
    despues_json: Option<String>,
    fecha: Instante,
    autor: String,
}

impl RegistroAuditoria {
    /// Crea un registro de auditoría validado.
    #[allow(clippy::too_many_arguments)]
    pub fn nuevo(
        id: EntidadId,
        entidad: &str,
        entidad_id: EntidadId,
        local_id: LocalId,
        accion: AccionAuditoria,
        antes_json: Option<&str>,
        despues_json: Option<&str>,
        fecha: Instante,
        autor: &str,
    ) -> AppResult<Self> {
        Ok(Self {
            id,
            entidad: texto_requerido(entidad, "entidad auditada", MAX_ENTIDAD)?,
            entidad_id,
            local_id,
            accion,
            antes_json: texto_opcional(antes_json, "estado anterior", MAX_SNAPSHOT_JSON)?,
            despues_json: texto_opcional(despues_json, "estado posterior", MAX_SNAPSHOT_JSON)?,
            fecha,
            autor: texto_requerido(autor, "autor", MAX_AUTOR)?,
        })
    }

    /// Identificador del asiento.
    #[must_use]
    pub const fn id(&self) -> &EntidadId {
        &self.id
    }

    /// Nombre lógico de la entidad (`venta`, `turno`, `producto`, etc.).
    #[must_use]
    pub fn entidad(&self) -> &str {
        &self.entidad
    }

    /// Identificador de la entidad afectada.
    #[must_use]
    pub const fn entidad_id(&self) -> &EntidadId {
        &self.entidad_id
    }

    /// Local donde ocurrió el cambio.
    #[must_use]
    pub const fn local_id(&self) -> &LocalId {
        &self.local_id
    }

    /// Acción ejecutada.
    #[must_use]
    pub const fn accion(&self) -> AccionAuditoria {
        self.accion
    }

    /// Snapshot JSON previo al cambio.
    #[must_use]
    pub fn antes_json(&self) -> Option<&str> {
        self.antes_json.as_deref()
    }

    /// Snapshot JSON posterior al cambio.
    #[must_use]
    pub fn despues_json(&self) -> Option<&str> {
        self.despues_json.as_deref()
    }

    /// Fecha UTC del evento.
    #[must_use]
    pub const fn fecha(&self) -> Instante {
        self.fecha
    }

    /// Autor del cambio.
    #[must_use]
    pub fn autor(&self) -> &str {
        &self.autor
    }
}
