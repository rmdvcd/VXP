// DB-13, DB-15, LOC-06, RUST-03
//! Repositorio de histórico de precios por local y fichas de costo *append-only* (`PrecioRepo`).

use vxpm_core::{AppResult, Cup, EntidadId, Instante, LocalId};
use vxpm_domain::model::{FichaCosto, PrecioHistorico};
use rusqlite::{params, Connection, OptionalExtension as _};

use crate::error_sql::mapear_error;

/// Repositorio de [`PrecioHistorico`] y [`FichaCosto`] (`DB-13`, `DB-15`).
#[derive(Clone, Copy)]
pub struct PrecioRepo<'a> {
    conn: &'a Connection,
}

impl<'a> PrecioRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Registra una nueva entrada histórica de precio para un producto en su local (`LOC-06`).
    pub fn registrar_precio(&self, precio: &PrecioHistorico) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO precio (id, local_id, producto_id, precio, vigente_desde) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    precio.id().as_str(),
                    precio.local_id().as_str(),
                    precio.producto_id().as_str(),
                    precio.precio().centavos(),
                    precio.vigente_desde().epoch_ms(),
                ],
            )
            .map_err(|e| mapear_error(&e, "precio"))?;
        Ok(())
    }

    /// Obtiene el precio vigente en `instante` (`vigente_desde <= instante`) dentro de `local_id`.
    pub fn obtener_vigente(
        &self,
        local_id: &LocalId,
        producto_id: &EntidadId,
        instante: Instante,
    ) -> AppResult<Option<PrecioHistorico>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, local_id, producto_id, precio, vigente_desde FROM precio \
                 WHERE local_id = ?1 AND producto_id = ?2 AND vigente_desde <= ?3 \
                 ORDER BY vigente_desde DESC, rowid DESC LIMIT 1",
                params![local_id.as_str(), producto_id.as_str(), instante.epoch_ms()],
                |f| {
                    Ok((
                        f.get::<_, String>(0)?,
                        f.get::<_, String>(1)?,
                        f.get::<_, String>(2)?,
                        f.get::<_, i64>(3)?,
                        f.get::<_, i64>(4)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| mapear_error(&e, "precio"))?;
        fila.map(construir_precio).transpose()
    }

    /// Lista todo el historial de precios de un producto en `local_id` (más reciente primero).
    pub fn listar_historial(
        &self,
        local_id: &LocalId,
        producto_id: &EntidadId,
    ) -> AppResult<Vec<PrecioHistorico>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, local_id, producto_id, precio, vigente_desde FROM precio \
                 WHERE local_id = ?1 AND producto_id = ?2 \
                 ORDER BY vigente_desde DESC, rowid DESC",
            )
            .map_err(|e| mapear_error(&e, "precio"))?;
        let filas = stmt
            .query_map(params![local_id.as_str(), producto_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, i64>(3)?,
                    f.get::<_, i64>(4)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "precio"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(construir_precio(
                item.map_err(|e| mapear_error(&e, "precio"))?,
            )?);
        }
        Ok(salida)
    }

    /// Inserta una ficha de costo *append-only* (`DB-15`).
    pub fn registrar_ficha_costo(&self, ficha: &FichaCosto) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO ficha_costo (id, local_id, producto_id, costo_calculado, fecha) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    ficha.id().as_str(),
                    ficha.local_id().as_str(),
                    ficha.producto_id().as_str(),
                    ficha.costo_calculado().centavos(),
                    ficha.fecha().epoch_ms(),
                ],
            )
            .map_err(|e| mapear_error(&e, "ficha_costo"))?;
        Ok(())
    }

    /// Lista las fichas de costo de un producto en `local_id` (más reciente primero).
    pub fn listar_fichas_costo(
        &self,
        local_id: &LocalId,
        producto_id: &EntidadId,
    ) -> AppResult<Vec<FichaCosto>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, local_id, producto_id, costo_calculado, fecha FROM ficha_costo \
                 WHERE local_id = ?1 AND producto_id = ?2 \
                 ORDER BY fecha DESC, rowid DESC",
            )
            .map_err(|e| mapear_error(&e, "ficha_costo"))?;
        let filas = stmt
            .query_map(params![local_id.as_str(), producto_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, i64>(3)?,
                    f.get::<_, i64>(4)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "ficha_costo"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (id, loc, prod, costo, fecha_ms) =
                item.map_err(|e| mapear_error(&e, "ficha_costo"))?;
            salida.push(FichaCosto::nuevo(
                EntidadId::parsear(id)?,
                LocalId::parsear(loc)?,
                EntidadId::parsear(prod)?,
                Cup::desde_centavos(costo),
                Instante::desde_epoch_ms(fecha_ms)?,
            )?);
        }
        Ok(salida)
    }
}

fn construir_precio(fila: (String, String, String, i64, i64)) -> AppResult<PrecioHistorico> {
    let (id, loc, prod, precio_cts, vigente_ms) = fila;
    PrecioHistorico::nuevo(
        EntidadId::parsear(id)?,
        LocalId::parsear(loc)?,
        EntidadId::parsear(prod)?,
        Cup::desde_centavos(precio_cts),
        Instante::desde_epoch_ms(vigente_ms)?,
    )
}
