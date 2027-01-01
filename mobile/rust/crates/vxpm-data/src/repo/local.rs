// DB-01, LOC-01, RUST-03
//! Repositorio `CRUD` de locales comerciales exigiendo siempre mínimo 1 local activo.

use rusqlite::{params, Connection, OptionalExtension as _, Row};
use vxpm_core::{AppResult, Instante, LocalId, VXPMError};
use vxpm_domain::model::Local;

use crate::error_sql::mapear_error;
use crate::repo::{bool_a_sql, sql_a_bool};

/// Repositorio de [`Local`] (`DB-01`, `LOC-01`).
#[derive(Clone, Copy)]
pub struct LocalRepo<'a> {
    conn: &'a Connection,
}

impl<'a> LocalRepo<'a> {
    /// Crea una vista del repositorio sobre la conexión o transacción activa.
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta un nuevo local comercial.
    pub fn crear(&self, local: &Local) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO local (id, nombre, direccion, activo, creado_en) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    local.id().as_str(),
                    local.nombre(),
                    local.direccion(),
                    bool_a_sql(local.esta_activo()),
                    local.creado_en().epoch_ms(),
                ],
            )
            .map_err(|e| mapear_error(&e, "local"))?;
        Ok(())
    }

    /// Obtiene un local por identificador.
    pub fn obtener(&self, id: &LocalId) -> AppResult<Option<Local>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, nombre, direccion, activo, creado_en FROM local WHERE id = ?1",
                params![id.as_str()],
                extraer_fila_local,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "local"))?;
        fila.map(construir_local).transpose()
    }

    /// Lista todos los locales ordenados por nombre.
    pub fn listar(&self) -> AppResult<Vec<Local>> {
        self.listar_filtrado(false)
    }

    /// Lista únicamente los locales activos ordenados por nombre.
    pub fn listar_activos(&self) -> AppResult<Vec<Local>> {
        self.listar_filtrado(true)
    }

    /// Actualiza nombre, dirección y estado `activo` de un local existente.
    ///
    /// Rechaza desactivar el último local activo con [`VXPMError::UltimoLocalActivo`].
    pub fn actualizar(&self, local: &Local) -> AppResult<()> {
        if !local.esta_activo() {
            self.exigir_otro_local_activo(local.id())?;
        }
        let filas = self
            .conn
            .execute(
                "UPDATE local SET nombre = ?2, direccion = ?3, activo = ?4 WHERE id = ?1",
                params![
                    local.id().as_str(),
                    local.nombre(),
                    local.direccion(),
                    bool_a_sql(local.esta_activo()),
                ],
            )
            .map_err(|e| mapear_error(&e, "local"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "local".to_owned(),
            });
        }
        Ok(())
    }

    /// Desactiva lógicamente un local siempre que quede al menos otro local activo (`DB-01`).
    pub fn desactivar(&self, id: &LocalId) -> AppResult<()> {
        self.exigir_otro_local_activo(id)?;
        let filas = self
            .conn
            .execute(
                "UPDATE local SET activo = 0 WHERE id = ?1",
                params![id.as_str()],
            )
            .map_err(|e| mapear_error(&e, "local"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "local".to_owned(),
            });
        }
        Ok(())
    }

    fn exigir_otro_local_activo(self, id: &LocalId) -> AppResult<()> {
        let existe_y_activo: Option<i64> = self
            .conn
            .query_row(
                "SELECT activo FROM local WHERE id = ?1",
                params![id.as_str()],
                |f| f.get(0),
            )
            .optional()
            .map_err(|e| mapear_error(&e, "local"))?;
        if existe_y_activo != Some(1) {
            return Ok(());
        }
        let otros_activos: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM local WHERE activo = 1 AND id != ?1",
                params![id.as_str()],
                |f| f.get(0),
            )
            .map_err(|e| mapear_error(&e, "local"))?;
        if otros_activos == 0 {
            return Err(VXPMError::UltimoLocalActivo);
        }
        Ok(())
    }

    fn listar_filtrado(self, solo_activos: bool) -> AppResult<Vec<Local>> {
        let sql = if solo_activos {
            "SELECT id, nombre, direccion, activo, creado_en \
             FROM local WHERE activo = 1 ORDER BY nombre ASC, id ASC"
        } else {
            "SELECT id, nombre, direccion, activo, creado_en \
             FROM local ORDER BY nombre ASC, id ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| mapear_error(&e, "local"))?;
        let filas = stmt
            .query_map([], extraer_fila_local)
            .map_err(|e| mapear_error(&e, "local"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_local(
                item.map_err(|e| mapear_error(&e, "local"))?,
            )?);
        }
        Ok(salida)
    }
}

type FilaLocal = (String, String, Option<String>, i64, i64);

fn extraer_fila_local(fila: &Row<'_>) -> rusqlite::Result<FilaLocal> {
    Ok((
        fila.get(0)?,
        fila.get(1)?,
        fila.get(2)?,
        fila.get(3)?,
        fila.get(4)?,
    ))
}

fn construir_local(fila: FilaLocal) -> AppResult<Local> {
    let (id, nombre, direccion, activo, creado_en_ms) = fila;
    Local::nuevo(
        LocalId::parsear(id)?,
        &nombre,
        direccion.as_deref(),
        sql_a_bool(activo)?,
        Instante::desde_epoch_ms(creado_en_ms)?,
    )
}
