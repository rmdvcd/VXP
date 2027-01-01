// DB-10, LOC-02, RUST-03
//! Repositorio de clientes fijos con unicidad `(local_id, ci)`.

use rusqlite::{params, Connection, OptionalExtension as _, Row};
use vxpm_core::{AppResult, EntidadId, LocalId, VXPMError};
use vxpm_domain::model::ClienteFijo;

use crate::error_sql::mapear_error;
use crate::repo::{bool_a_sql, sql_a_bool};

/// Repositorio de [`ClienteFijo`] (`DB-10`).
#[derive(Clone, Copy)]
pub struct ClienteRepo<'a> {
    conn: &'a Connection,
}

impl<'a> ClienteRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta un cliente fijo validando unicidad de carnet de identidad dentro de su local.
    pub fn crear(&self, cliente: &ClienteFijo) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO cliente_fijo (id, local_id, nombre, ci, telefono, activo) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    cliente.id().as_str(),
                    cliente.local_id().as_str(),
                    cliente.nombre(),
                    cliente.ci(),
                    cliente.telefono(),
                    bool_a_sql(cliente.esta_activo()),
                ],
            )
            .map_err(|e| mapear_error(&e, "cliente_fijo"))?;
        Ok(())
    }

    /// Obtiene un cliente por `id` dentro de `local_id`.
    pub fn obtener(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<Option<ClienteFijo>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, nombre, ci, telefono, activo \
                 FROM cliente_fijo WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
                extraer_fila_cliente,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "cliente_fijo"))?;
        fila.map(construir_cliente).transpose()
    }

    /// Busca un cliente por carnet de identidad (11 dígitos) dentro de `local_id`.
    pub fn buscar_por_ci(&self, local_id: &LocalId, ci: &str) -> AppResult<Option<ClienteFijo>> {
        let digitos: String = ci.chars().filter(|c| !c.is_whitespace()).collect();
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, nombre, ci, telefono, activo \
                 FROM cliente_fijo WHERE local_id = ?1 AND ci = ?2",
                params![local_id.as_str(), digitos],
                extraer_fila_cliente,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "cliente_fijo"))?;
        fila.map(construir_cliente).transpose()
    }

    /// Lista los clientes fijos de `local_id` ordenados por nombre.
    pub fn listar(&self, local_id: &LocalId, solo_activos: bool) -> AppResult<Vec<ClienteFijo>> {
        let sql = if solo_activos {
            "SELECT id, local_id, nombre, ci, telefono, activo \
             FROM cliente_fijo WHERE local_id = ?1 AND activo = 1 ORDER BY nombre ASC, id ASC"
        } else {
            "SELECT id, local_id, nombre, ci, telefono, activo \
             FROM cliente_fijo WHERE local_id = ?1 ORDER BY nombre ASC, id ASC"
        };
        let mut stmt = self
            .conn
            .prepare(sql)
            .map_err(|e| mapear_error(&e, "cliente_fijo"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], extraer_fila_cliente)
            .map_err(|e| mapear_error(&e, "cliente_fijo"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_cliente(
                item.map_err(|e| mapear_error(&e, "cliente_fijo"))?,
            )?);
        }
        Ok(salida)
    }

    /// Actualiza un cliente fijo dentro de su `local_id`.
    pub fn actualizar(&self, cliente: &ClienteFijo) -> AppResult<()> {
        let filas = self
            .conn
            .execute(
                "UPDATE cliente_fijo \
                 SET nombre = ?3, ci = ?4, telefono = ?5, activo = ?6 \
                 WHERE local_id = ?1 AND id = ?2",
                params![
                    cliente.local_id().as_str(),
                    cliente.id().as_str(),
                    cliente.nombre(),
                    cliente.ci(),
                    cliente.telefono(),
                    bool_a_sql(cliente.esta_activo()),
                ],
            )
            .map_err(|e| mapear_error(&e, "cliente_fijo"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "cliente_fijo".to_owned(),
            });
        }
        Ok(())
    }
}

type FilaCliente = (String, String, String, String, Option<String>, i64);

fn extraer_fila_cliente(fila: &Row<'_>) -> rusqlite::Result<FilaCliente> {
    Ok((
        fila.get(0)?,
        fila.get(1)?,
        fila.get(2)?,
        fila.get(3)?,
        fila.get(4)?,
        fila.get(5)?,
    ))
}

fn construir_cliente(fila: FilaCliente) -> AppResult<ClienteFijo> {
    let (id, local_id, nombre, ci, telefono, activo) = fila;
    ClienteFijo::nuevo(
        EntidadId::parsear(id)?,
        LocalId::parsear(local_id)?,
        &nombre,
        &ci,
        telefono.as_deref(),
        sql_a_bool(activo)?,
    )
}
