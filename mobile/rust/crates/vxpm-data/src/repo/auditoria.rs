// DB-17, SEC-08, LOC-02, RUST-03
//! Repositorio estrictamente *append-only* de la bitácora de auditoría (`AuditoriaRepo`).
//!
//! No expone operaciones `UPDATE` ni `DELETE`; además los triggers de `SQLCipher`
//! abortan cualquier intento de alteración directa (`MVX_INMUTABLE:auditoria`).

use vxpm_core::{AppResult, EntidadId, Instante, LocalId, VXPMError};
use vxpm_domain::model::{AccionAuditoria, RegistroAuditoria};
use rusqlite::{params, Connection, Row};

use crate::error_sql::mapear_error;

/// Repositorio *append-only* de [`RegistroAuditoria`] (`DB-17`, `SEC-08`).
#[derive(Clone, Copy)]
pub struct AuditoriaRepo<'a> {
    conn: &'a Connection,
}

impl<'a> AuditoriaRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta una entrada inmutable en `auditoria`.
    pub fn registrar(&self, registro: &RegistroAuditoria) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO auditoria \
                 (id, entidad, entidad_id, local_id, accion, antes_json, despues_json, \
                  fecha, autor) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    registro.id().as_str(),
                    registro.entidad(),
                    registro.entidad_id().as_str(),
                    registro.local_id().as_str(),
                    accion_a_sql(registro.accion()),
                    registro.antes_json(),
                    registro.despues_json(),
                    registro.fecha().epoch_ms(),
                    registro.autor(),
                ],
            )
            .map_err(|e| mapear_error(&e, "auditoria"))?;
        Ok(())
    }

    /// Lista el historial completo de una entidad específica dentro de `local_id`.
    pub fn listar_por_entidad(
        &self,
        local_id: &LocalId,
        entidad: &str,
        entidad_id: &EntidadId,
    ) -> AppResult<Vec<RegistroAuditoria>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, entidad, entidad_id, local_id, accion, antes_json, despues_json, \
                 fecha, autor \
                 FROM auditoria \
                 WHERE local_id = ?1 AND entidad = ?2 AND entidad_id = ?3 \
                 ORDER BY fecha ASC, rowid ASC",
            )
            .map_err(|e| mapear_error(&e, "auditoria"))?;
        let filas = stmt
            .query_map(
                params![local_id.as_str(), entidad.trim(), entidad_id.as_str()],
                extraer_fila_auditoria,
            )
            .map_err(|e| mapear_error(&e, "auditoria"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_auditoria(
                item.map_err(|e| mapear_error(&e, "auditoria"))?,
            )?);
        }
        Ok(salida)
    }

    /// Lista las últimas `limite` entradas de auditoría de `local_id` (más recientes primero).
    pub fn listar_por_local(
        &self,
        local_id: &LocalId,
        limite: u32,
    ) -> AppResult<Vec<RegistroAuditoria>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, entidad, entidad_id, local_id, accion, antes_json, despues_json, \
                 fecha, autor \
                 FROM auditoria WHERE local_id = ?1 \
                 ORDER BY fecha DESC, rowid DESC LIMIT ?2",
            )
            .map_err(|e| mapear_error(&e, "auditoria"))?;
        let filas = stmt
            .query_map(
                params![local_id.as_str(), i64::from(limite)],
                extraer_fila_auditoria,
            )
            .map_err(|e| mapear_error(&e, "auditoria"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_auditoria(
                item.map_err(|e| mapear_error(&e, "auditoria"))?,
            )?);
        }
        Ok(salida)
    }
}

type FilaAuditoria = (
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    i64,
    String,
);

fn extraer_fila_auditoria(fila: &Row<'_>) -> rusqlite::Result<FilaAuditoria> {
    Ok((
        fila.get(0)?,
        fila.get(1)?,
        fila.get(2)?,
        fila.get(3)?,
        fila.get(4)?,
        fila.get(5)?,
        fila.get(6)?,
        fila.get(7)?,
        fila.get(8)?,
    ))
}

fn construir_auditoria(fila: FilaAuditoria) -> AppResult<RegistroAuditoria> {
    let (id, entidad, ent_id, loc_id, accion_s, antes, despues, fecha_ms, autor) = fila;
    RegistroAuditoria::nuevo(
        EntidadId::parsear(id)?,
        &entidad,
        EntidadId::parsear(ent_id)?,
        LocalId::parsear(loc_id)?,
        sql_a_accion(&accion_s)?,
        antes.as_deref(),
        despues.as_deref(),
        Instante::desde_epoch_ms(fecha_ms)?,
        &autor,
    )
}

const fn accion_a_sql(accion: AccionAuditoria) -> &'static str {
    match accion {
        AccionAuditoria::Crear => "CREAR",
        AccionAuditoria::Actualizar => "ACTUALIZAR",
        AccionAuditoria::Corregir => "CORREGIR",
        AccionAuditoria::Desactivar => "DESACTIVAR",
        AccionAuditoria::Cerrar => "CERRAR",
        AccionAuditoria::Revocar => "REVOCAR",
    }
}

fn sql_a_accion(valor: &str) -> AppResult<AccionAuditoria> {
    match valor {
        "CREAR" => Ok(AccionAuditoria::Crear),
        "ACTUALIZAR" => Ok(AccionAuditoria::Actualizar),
        "CORREGIR" => Ok(AccionAuditoria::Corregir),
        "DESACTIVAR" => Ok(AccionAuditoria::Desactivar),
        "CERRAR" => Ok(AccionAuditoria::Cerrar),
        "REVOCAR" => Ok(AccionAuditoria::Revocar),
        _ => Err(VXPMError::BaseDatosError),
    }
}
