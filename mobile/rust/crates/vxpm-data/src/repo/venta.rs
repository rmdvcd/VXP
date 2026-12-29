// DB-06, DB-07, ARQ-06, LOC-02, RUST-03
//! Repositorio inmutable de ventas y líneas snapshot (`VentaRepo`).

use vxpm_core::{
    AppResult, Cantidad, Cup, EntidadId, Instante, LocalId, VXPMError, OperacionId,
};
use vxpm_domain::model::{DatosTransferencia, DetalleVenta, MetodoPago, Venta};
use rusqlite::{params, Connection, OptionalExtension as _, Row};

use crate::conexion::en_savepoint;
use crate::error_sql::mapear_error;

/// Repositorio de [`Venta`] y [`DetalleVenta`] (`DB-06`, `DB-07`).
///
/// Las ventas son inmutables tras registrarse; cualquier ajuste posterior se registra mediante
/// `MovimientoCaja` + `RegistroAuditoria` (`SEC-08`).
#[derive(Clone, Copy)]
pub struct VentaRepo<'a> {
    conn: &'a Connection,
}

impl<'a> VentaRepo<'a> {
    #[must_use]
    pub(crate) const fn nuevo(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Registra de forma atómica una venta y todas sus líneas snapshot.
    pub fn registrar(&self, venta: &Venta) -> AppResult<()> {
        let (metodo_sql, tx_json) = match venta.metodo_pago() {
            MetodoPago::Efectivo => ("EFECTIVO", None),
            MetodoPago::Transferencia(datos) => {
                let json =
                    serde_json::to_string(datos).map_err(|_| VXPMError::BaseDatosError)?;
                ("TRANSFERENCIA", Some(json))
            }
        };

        en_savepoint(self.conn, "sp_registrar_venta", |c| {
            c.execute(
                "INSERT INTO venta \
                 (id, operacion_id, local_id, turno_id, fecha, metodo_pago, total, \
                  transaccion_json, cliente_fijo_id, vendedor) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    venta.id().as_str(),
                    venta.operacion_id().as_str(),
                    venta.local_id().as_str(),
                    venta.turno_id().as_str(),
                    venta.fecha().epoch_ms(),
                    metodo_sql,
                    venta.total().centavos(),
                    tx_json,
                    venta.cliente_fijo_id().map(EntidadId::as_str),
                    venta.vendedor(),
                ],
            )
            .map_err(|e| mapear_error(&e, "venta"))?;

            for (idx, linea) in venta.detalles().iter().enumerate() {
                let orden = i64::try_from(idx).map_err(|_| VXPMError::BaseDatosError)?;
                c.execute(
                    "INSERT INTO detalle_venta \
                     (local_id, venta_id, orden, producto_id, nombre, categoria, cantidad, \
                      precio_base, precio_unitario, costo_unitario, subtotal) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        venta.local_id().as_str(),
                        venta.id().as_str(),
                        orden,
                        linea.producto_id().as_str(),
                        linea.nombre(),
                        linea.categoria(),
                        linea.cantidad().milesimas(),
                        linea.precio_base().centavos(),
                        linea.precio_unitario().centavos(),
                        linea.costo_unitario().centavos(),
                        linea.subtotal().centavos(),
                    ],
                )
                .map_err(|e| mapear_error(&e, "detalle_venta"))?;
            }
            Ok(())
        })
    }

    /// Obtiene una venta por `id` dentro de `local_id`, revalidando `total == suma(detalles)`.
    pub fn obtener(&self, local_id: &LocalId, id: &EntidadId) -> AppResult<Option<Venta>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, operacion_id, local_id, turno_id, fecha, metodo_pago, total, \
                 transaccion_json, cliente_fijo_id, vendedor \
                 FROM venta WHERE local_id = ?1 AND id = ?2",
                params![local_id.as_str(), id.as_str()],
                extraer_fila_venta,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "venta"))?;
        fila.map(|f| self.hidratar_venta(f)).transpose()
    }

    /// Busca una venta por su clave de idempotencia `operacion_id` dentro de `local_id`.
    pub fn obtener_por_operacion(
        &self,
        local_id: &LocalId,
        operacion_id: &OperacionId,
    ) -> AppResult<Option<Venta>> {
        let fila = self
            .conn
            .query_row(
                "SELECT id, operacion_id, local_id, turno_id, fecha, metodo_pago, total, \
                 transaccion_json, cliente_fijo_id, vendedor \
                 FROM venta WHERE local_id = ?1 AND operacion_id = ?2",
                params![local_id.as_str(), operacion_id.as_str()],
                extraer_fila_venta,
            )
            .optional()
            .map_err(|e| mapear_error(&e, "venta"))?;
        fila.map(|f| self.hidratar_venta(f)).transpose()
    }

    /// Lista las ventas de un turno dentro de `local_id` ordenadas cronológicamente.
    pub fn listar_por_turno(
        &self,
        local_id: &LocalId,
        turno_id: &EntidadId,
    ) -> AppResult<Vec<Venta>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, operacion_id, local_id, turno_id, fecha, metodo_pago, total, \
                 transaccion_json, cliente_fijo_id, vendedor \
                 FROM venta WHERE local_id = ?1 AND turno_id = ?2 \
                 ORDER BY fecha ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "venta"))?;
        let filas = stmt
            .query_map(
                params![local_id.as_str(), turno_id.as_str()],
                extraer_fila_venta,
            )
            .map_err(|e| mapear_error(&e, "venta"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(self.hidratar_venta(item.map_err(|e| mapear_error(&e, "venta"))?)?);
        }
        Ok(salida)
    }

    /// Lista las ventas de `local_id` en el intervalo cerrado `[desde, hasta]`.
    pub fn listar_por_rango(
        &self,
        local_id: &LocalId,
        desde: Instante,
        hasta: Instante,
    ) -> AppResult<Vec<Venta>> {
        if desde > hasta {
            return Err(VXPMError::RangoFechasInvalido);
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, operacion_id, local_id, turno_id, fecha, metodo_pago, total, \
                 transaccion_json, cliente_fijo_id, vendedor \
                 FROM venta WHERE local_id = ?1 AND fecha >= ?2 AND fecha <= ?3 \
                 ORDER BY fecha ASC, id ASC",
            )
            .map_err(|e| mapear_error(&e, "venta"))?;
        let filas = stmt
            .query_map(
                params![local_id.as_str(), desde.epoch_ms(), hasta.epoch_ms()],
                extraer_fila_venta,
            )
            .map_err(|e| mapear_error(&e, "venta"))?;
        let mut salida = Vec::new();
        for item in filas {
            salida.push(self.hidratar_venta(item.map_err(|e| mapear_error(&e, "venta"))?)?);
        }
        Ok(salida)
    }

    fn hidratar_venta(self, fila: FilaVenta) -> AppResult<Venta> {
        let (id, op_id, loc_id, turno_id, fecha_ms, metodo_sql, total_cts, tx_json, cli_id, vend) =
            fila;
        let metodo_pago = match metodo_sql.as_str() {
            "EFECTIVO" => MetodoPago::Efectivo,
            "TRANSFERENCIA" => {
                let raw = tx_json.ok_or(VXPMError::TransferenciaSinReferencia)?;
                let datos: DatosTransferencia =
                    serde_json::from_str(&raw).map_err(|_| VXPMError::BaseDatosError)?;
                MetodoPago::Transferencia(datos)
            }
            _ => return Err(VXPMError::BaseDatosError),
        };
        let detalles = self.cargar_detalles(&loc_id, &id)?;
        let cliente = cli_id.map(EntidadId::parsear).transpose()?;
        Venta::reconstruir(
            EntidadId::parsear(id)?,
            OperacionId::parsear(op_id)?,
            LocalId::parsear(loc_id)?,
            EntidadId::parsear(turno_id)?,
            Instante::desde_epoch_ms(fecha_ms)?,
            metodo_pago,
            detalles,
            Cup::desde_centavos(total_cts),
            cliente,
            &vend,
        )
    }

    fn cargar_detalles(self, local_id: &str, venta_id: &str) -> AppResult<Vec<DetalleVenta>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT producto_id, nombre, categoria, cantidad, precio_base, \
                 precio_unitario, costo_unitario, subtotal \
                 FROM detalle_venta WHERE local_id = ?1 AND venta_id = ?2 \
                 ORDER BY orden ASC",
            )
            .map_err(|e| mapear_error(&e, "detalle_venta"))?;
        let filas = stmt
            .query_map(params![local_id, venta_id], |f| {
                Ok((
                    f.get::<_, String>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, i64>(3)?,
                    f.get::<_, i64>(4)?,
                    f.get::<_, i64>(5)?,
                    f.get::<_, i64>(6)?,
                    f.get::<_, i64>(7)?,
                ))
            })
            .map_err(|e| mapear_error(&e, "detalle_venta"))?;
        let mut salida = Vec::new();
        for item in filas {
            let (prod_id, nom, categoria, cantidad_mil, p_base, p_unit, c_unit, sub_bd) =
                item.map_err(|e| mapear_error(&e, "detalle_venta"))?;
            let linea = DetalleVenta::nuevo(
                EntidadId::parsear(prod_id)?,
                &nom,
                &categoria,
                Cantidad::desde_milesimas(cantidad_mil),
                Cup::desde_centavos(p_base),
                Cup::desde_centavos(p_unit),
                Cup::desde_centavos(c_unit),
            )?;
            if linea.subtotal().centavos() != sub_bd {
                return Err(VXPMError::TotalInconsistente);
            }
            salida.push(linea);
        }
        Ok(salida)
    }
}

type FilaVenta = (
    String,
    String,
    String,
    String,
    i64,
    String,
    i64,
    Option<String>,
    Option<String>,
    String,
);

fn extraer_fila_venta(fila: &Row<'_>) -> rusqlite::Result<FilaVenta> {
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
        fila.get(9)?,
    ))
}
