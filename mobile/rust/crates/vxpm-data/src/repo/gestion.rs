// DB-14, LOC-02, RUST-03, ipv-pos.md §8.3
//! Repositorio *append-only* de gestión de inventario y libro mayor `movimiento_stock`.

use rusqlite::{params, Connection, OptionalExtension as _};
use vxpm_core::{
    AppResult, Cantidad, DispositivoId, EntidadId, Instante, LocalId, OperacionId, VXPMError,
};
use vxpm_domain::model::{
    GestionInventario, MovimientoStock, TipoGestionInventario, TipoMovimientoStock,
};

use crate::conexion::en_savepoint;
use crate::error_sql::mapear_error;

/// Repositorio de [`GestionInventario`] y [`MovimientoStock`] (`DB-14`, `ipv-pos.md` §8.3).
#[derive(Clone, Copy)]
pub struct GestionRepo<'a> {
    conn: &'a Connection,
}

impl<'a> GestionRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Inserta un evento *append-only* en `gestion_inventario` (`DB-14`).
    pub fn registrar_gestion(&self, evento: &GestionInventario) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO gestion_inventario (id, local_id, fecha, tipo, datos_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    evento.id().as_str(),
                    evento.local_id().as_str(),
                    evento.fecha().epoch_ms(),
                    tipo_gestion_a_sql(evento.tipo()),
                    evento.datos_json(),
                ],
            )
            .map_err(|e| mapear_error(&e, "gestion_inventario"))?;
        Ok(())
    }

    /// Lista eventos de `gestion_inventario` de `local_id` en `[desde, hasta]`.
    pub fn listar_gestiones(
        &self,
        local_id: &LocalId,
        desde: Instante,
        hasta: Instante,
    ) -> AppResult<Vec<GestionInventario>> {
        if desde > hasta {
            return Err(VXPMError::RangoFechasInvalido);
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, local_id, fecha, tipo, datos_json FROM gestion_inventario \
                 WHERE local_id = ?1 AND fecha >= ?2 AND fecha <= ?3 \
                 ORDER BY fecha ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "gestion_inventario"))?;
        let filas = stmt
            .query_map(
                params![local_id.as_str(), desde.epoch_ms(), hasta.epoch_ms()],
                |f| {
                    Ok((
                        f.get::<_, String>(0)?,
                        f.get::<_, String>(1)?,
                        f.get::<_, i64>(2)?,
                        f.get::<_, String>(3)?,
                        f.get::<_, String>(4)?,
                    ))
                },
            )
            .map_err(|e| mapear_error(&e, "gestion_inventario"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (id, loc, fecha_ms, tipo_s, json) =
                item.map_err(|e| mapear_error(&e, "gestion_inventario"))?;
            salida.push(GestionInventario::nuevo(
                EntidadId::parsear(id)?,
                LocalId::parsear(loc)?,
                Instante::desde_epoch_ms(fecha_ms)?,
                sql_a_tipo_gestion(&tipo_s)?,
                &json,
            )?);
        }
        Ok(salida)
    }

    /// Inserta un asiento inmutable en `movimiento_stock` con `operacion_id` único.
    pub fn registrar_movimiento_stock(&self, mov: &MovimientoStock) -> AppResult<()> {
        self.conn
            .execute(
                "INSERT INTO movimiento_stock \
                 (id, operacion_id, local_id, item_id, delta_milesimas, tipo, motivo, \
                  dispositivo_id, creado_en, sincronizado_en) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    mov.id().as_str(),
                    mov.operacion_id().as_str(),
                    mov.local_id().as_str(),
                    mov.item_id().as_str(),
                    mov.delta().milesimas(),
                    tipo_stock_a_sql(mov.tipo()),
                    mov.motivo(),
                    mov.dispositivo_id().as_str(),
                    mov.creado_en().epoch_ms(),
                    mov.sincronizado_en().map(Instante::epoch_ms),
                ],
            )
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        Ok(())
    }

    /// Asienta atómicamente `mov` en el libro mayor y actualiza la proyección `producto.cantidad`.
    ///
    /// Devuelve `Ok(nueva_cantidad)`. Si `operacion_id` ya existe, falla con
    /// [`VXPMError::RegistroDuplicado`]. Si el stock resultante sería negativo, revierte y
    /// devuelve [`VXPMError::StockInsuficiente`] (`DB-02`, `ipv-pos.md` §8.3).
    pub fn registrar_movimiento_y_actualizar_producto(
        &self,
        mov: &MovimientoStock,
    ) -> AppResult<Cantidad> {
        en_savepoint(self.conn, "sp_mov_stock_producto", |c| {
            let fila: Option<(String, i64)> = c
                .query_row(
                    "SELECT nombre, cantidad FROM producto WHERE local_id = ?1 AND id = ?2",
                    params![mov.local_id().as_str(), mov.item_id().as_str()],
                    |f| Ok((f.get(0)?, f.get(1)?)),
                )
                .optional()
                .map_err(|e| mapear_error(&e, "producto"))?;
            let (nombre, actual_mil) = fila.ok_or_else(|| VXPMError::NoEncontrado {
                entidad: "producto".to_owned(),
            })?;
            let actual = Cantidad::desde_milesimas(actual_mil);
            let nueva = actual.sumar(mov.delta())?;
            if nueva.es_negativa() {
                return Err(VXPMError::StockInsuficiente {
                    producto: nombre,
                    disponible: actual.formatear(),
                });
            }

            c.execute(
                "INSERT INTO movimiento_stock \
                 (id, operacion_id, local_id, item_id, delta_milesimas, tipo, motivo, \
                  dispositivo_id, creado_en, sincronizado_en) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    mov.id().as_str(),
                    mov.operacion_id().as_str(),
                    mov.local_id().as_str(),
                    mov.item_id().as_str(),
                    mov.delta().milesimas(),
                    tipo_stock_a_sql(mov.tipo()),
                    mov.motivo(),
                    mov.dispositivo_id().as_str(),
                    mov.creado_en().epoch_ms(),
                    mov.sincronizado_en().map(Instante::epoch_ms),
                ],
            )
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;

            c.execute(
                "UPDATE producto SET cantidad = ?3 WHERE local_id = ?1 AND id = ?2",
                params![
                    mov.local_id().as_str(),
                    mov.item_id().as_str(),
                    nueva.milesimas(),
                ],
            )
            .map_err(|e| mapear_error(&e, "producto"))?;

            Ok(nueva)
        })
    }

    /// Calcula la existencia exacta sumando `delta_milesimas` del libro mayor en `local_id`.
    pub fn calcular_stock_desde_libro(
        &self,
        local_id: &LocalId,
        item_id: &EntidadId,
    ) -> AppResult<Cantidad> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT delta_milesimas FROM movimiento_stock \
                 WHERE local_id = ?1 AND item_id = ?2",
            )
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        let filas = stmt
            .query_map(params![local_id.as_str(), item_id.as_str()], |f| {
                f.get::<_, i64>(0)
            })
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        let mut acumulado = Cantidad::CERO;
        for item in filas {
            let delta = item.map_err(|e| mapear_error(&e, "movimiento_stock"))?;
            acumulado = acumulado.sumar(Cantidad::desde_milesimas(delta))?;
        }
        Ok(acumulado)
    }

    /// Lista los asientos de `movimiento_stock` para `(local_id, item_id)` en orden cronológico.
    pub fn listar_movimientos_stock(
        &self,
        local_id: &LocalId,
        item_id: &EntidadId,
    ) -> AppResult<Vec<MovimientoStock>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, operacion_id, local_id, item_id, delta_milesimas, tipo, motivo, \
                 dispositivo_id, creado_en, sincronizado_en \
                 FROM movimiento_stock WHERE local_id = ?1 AND item_id = ?2 \
                 ORDER BY creado_en ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        let filas = stmt
            .query_map(params![local_id.as_str(), item_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, String>(3)?,
                    f.get::<_, i64>(4)?,
                    f.get::<_, String>(5)?,
                    f.get::<_, Option<String>>(6)?,
                    f.get::<_, String>(7)?,
                    f.get::<_, i64>(8)?,
                    f.get::<_, Option<i64>>(9)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (id, op, loc, itm, delta, tipo_s, mot, disp, creado_ms, sync_ms) =
                item.map_err(|e| mapear_error(&e, "movimiento_stock"))?;
            salida.push(MovimientoStock::nuevo(
                EntidadId::parsear(id)?,
                OperacionId::parsear(op)?,
                LocalId::parsear(loc)?,
                EntidadId::parsear(itm)?,
                Cantidad::desde_milesimas(delta),
                sql_a_tipo_stock(&tipo_s)?,
                mot.as_deref(),
                DispositivoId::parsear(disp)?,
                Instante::desde_epoch_ms(creado_ms)?,
                sync_ms.map(Instante::desde_epoch_ms).transpose()?,
            )?);
        }
        Ok(salida)
    }

    /// Lista todos los asientos de `movimiento_stock` de un local en orden cronológico (`BKP-10`).
    pub fn listar_todos_movimientos_stock(
        &self,
        local_id: &LocalId,
    ) -> AppResult<Vec<MovimientoStock>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, operacion_id, local_id, item_id, delta_milesimas, tipo, motivo, \
                 dispositivo_id, creado_en, sincronizado_en \
                 FROM movimiento_stock WHERE local_id = ?1 \
                 ORDER BY creado_en ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        let filas = stmt
            .query_map(params![local_id.as_str()], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, String>(3)?,
                    f.get::<_, i64>(4)?,
                    f.get::<_, String>(5)?,
                    f.get::<_, Option<String>>(6)?,
                    f.get::<_, String>(7)?,
                    f.get::<_, i64>(8)?,
                    f.get::<_, Option<i64>>(9)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (id, op, loc, itm, delta, tipo_s, mot, disp, creado_ms, sync_ms) =
                item.map_err(|e| mapear_error(&e, "movimiento_stock"))?;
            salida.push(MovimientoStock::nuevo(
                EntidadId::parsear(id)?,
                OperacionId::parsear(op)?,
                LocalId::parsear(loc)?,
                EntidadId::parsear(itm)?,
                Cantidad::desde_milesimas(delta),
                sql_a_tipo_stock(&tipo_s)?,
                mot.as_deref(),
                DispositivoId::parsear(disp)?,
                Instante::desde_epoch_ms(creado_ms)?,
                sync_ms.map(Instante::desde_epoch_ms).transpose()?,
            )?);
        }
        Ok(salida)
    }

    /// Marca un asiento como sincronizado por única vez (`NULL -> instante`).
    pub fn marcar_sincronizado(
        &self,
        local_id: &LocalId,
        operacion_id: &OperacionId,
        en: Instante,
    ) -> AppResult<()> {
        let filas = self
            .conn
            .execute(
                "UPDATE movimiento_stock SET sincronizado_en = ?3 \
                 WHERE local_id = ?1 AND operacion_id = ?2",
                params![local_id.as_str(), operacion_id.as_str(), en.epoch_ms()],
            )
            .map_err(|e| mapear_error(&e, "movimiento_stock"))?;
        if filas == 0 {
            return Err(VXPMError::NoEncontrado {
                entidad: "movimiento_stock".to_owned(),
            });
        }
        Ok(())
    }
}

const fn tipo_gestion_a_sql(tipo: TipoGestionInventario) -> &'static str {
    match tipo {
        TipoGestionInventario::Entrada => "ENTRADA",
        TipoGestionInventario::Salida => "SALIDA",
        TipoGestionInventario::Ajuste => "AJUSTE",
        TipoGestionInventario::Conteo => "CONTEO",
    }
}

fn sql_a_tipo_gestion(valor: &str) -> AppResult<TipoGestionInventario> {
    match valor {
        "ENTRADA" => Ok(TipoGestionInventario::Entrada),
        "SALIDA" => Ok(TipoGestionInventario::Salida),
        "AJUSTE" => Ok(TipoGestionInventario::Ajuste),
        "CONTEO" => Ok(TipoGestionInventario::Conteo),
        _ => Err(VXPMError::BaseDatosError),
    }
}

const fn tipo_stock_a_sql(tipo: TipoMovimientoStock) -> &'static str {
    match tipo {
        TipoMovimientoStock::Venta => "VENTA",
        TipoMovimientoStock::Recepcion => "RECEPCION",
        TipoMovimientoStock::Ajuste => "AJUSTE",
        TipoMovimientoStock::Transferencia => "TRANSFERENCIA",
        TipoMovimientoStock::Elaboracion => "ELABORACION",
    }
}

fn sql_a_tipo_stock(valor: &str) -> AppResult<TipoMovimientoStock> {
    match valor {
        "VENTA" => Ok(TipoMovimientoStock::Venta),
        "RECEPCION" => Ok(TipoMovimientoStock::Recepcion),
        "AJUSTE" => Ok(TipoMovimientoStock::Ajuste),
        "TRANSFERENCIA" => Ok(TipoMovimientoStock::Transferencia),
        "ELABORACION" => Ok(TipoMovimientoStock::Elaboracion),
        _ => Err(VXPMError::BaseDatosError),
    }
}
