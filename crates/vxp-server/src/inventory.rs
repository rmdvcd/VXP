use std::collections::BTreeMap;

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde_json::Value;
use uuid::Uuid;
use vxp_web_core::{
    extra::{ReservationConsumption, StockReservation, StockTransfer},
    model::{Capability, CoreError, Product, Role},
};

use crate::{
    auth::capabilities_for,
    db::{db_revision, get_product_any_conn, Database},
    error::{AppError, AppResult},
    extended::{record_audit_conn, write_operation},
};

fn timestamp(value: i64) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(value)
        .single()
        .unwrap_or_else(Utc::now)
}

fn reservation_from_row(row: &Row<'_>) -> rusqlite::Result<StockReservation> {
    Ok(StockReservation {
        id: row.get(0)?,
        product_id: row.get(1)?,
        branch_id: row.get(2)?,
        quantity: row.get(3)?,
        consumed_quantity: row.get(4)?,
        status: row.get(5)?,
        sale_id: row.get(6)?,
        created_at: timestamp(row.get(7)?),
        updated_at: timestamp(row.get(8)?),
    })
}

fn transfer_from_row(row: &Row<'_>) -> rusqlite::Result<StockTransfer> {
    Ok(StockTransfer {
        id: row.get(0)?,
        product_id: row.get(1)?,
        from_branch_id: row.get(2)?,
        to_branch_id: row.get(3)?,
        quantity: row.get(4)?,
        status: row.get(5)?,
        created_at: timestamp(row.get(6)?),
        completed_at: row.get::<_, Option<i64>>(7)?.map(timestamp),
    })
}

const RESERVATION_COLUMNS: &str =
    "id,product_id,branch_id,quantity,consumed_quantity,status,sale_id,created_at,updated_at";
const TRANSFER_COLUMNS: &str =
    "id,product_id,from_branch_id,to_branch_id,quantity,status,created_at,completed_at";

fn get_reservation_conn(conn: &Connection, id: &str) -> AppResult<Option<StockReservation>> {
    let sql = format!("SELECT {RESERVATION_COLUMNS} FROM stock_reservations WHERE id=?1");
    Ok(conn
        .query_row(&sql, params![id], reservation_from_row)
        .optional()?)
}

fn get_transfer_conn(conn: &Connection, id: &str) -> AppResult<Option<StockTransfer>> {
    let sql = format!("SELECT {TRANSFER_COLUMNS} FROM stock_transfers WHERE id=?1");
    Ok(conn
        .query_row(&sql, params![id], transfer_from_row)
        .optional()?)
}

fn ensure_actor_branch_access(tx: &Transaction, actor_id: &str, branch_id: &str) -> AppResult<()> {
    let user: Option<(String, Option<String>)> = tx
        .query_row(
            "SELECT role,permission_overrides FROM users WHERE id=?1 AND active=1",
            params![actor_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((role, overrides)) = user else {
        return Err(AppError::Forbidden);
    };
    let role = Role::parse(&role).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
    // Validar el override también detecta configuraciones dañadas antes de
    // conceder cualquier operación sobre la sucursal solicitada.
    let _ = capabilities_for(role, overrides.as_deref())?;
    // La gestión de usuarios no concede acceso global a sucursales: sólo
    // Admin (desarrollador) puede operar fuera de las asignaciones.
    if role == Role::Admin {
        return Ok(());
    }
    let assigned: Option<i64> = tx
        .query_row(
            "SELECT 1 FROM user_branch_assignments WHERE user_id=?1 AND branch_id=?2",
            params![actor_id, branch_id],
            |row| row.get(0),
        )
        .optional()?;
    if assigned == Some(1) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

fn update_product_stock(tx: &Transaction, product: &Product) -> AppResult<()> {
    tx.execute(
        "UPDATE products SET stock_on_hand=?2,stock_reserved=?3,revision=?4,updated_at=?5 WHERE id=?1",
        params![
            product.id,
            product.stock_on_hand,
            product.stock_reserved,
            db_revision(product.revision)?,
            product.updated_at.timestamp_millis()
        ],
    )?;
    Ok(())
}

fn detailed_consumption_total(tx: &Transaction, reservation_id: &str) -> AppResult<i64> {
    let total: i64 = tx.query_row(
        "SELECT COALESCE(SUM(quantity),0) FROM reservation_sale_consumptions
         WHERE reservation_id=?1",
        [reservation_id],
        |row| row.get(0),
    )?;
    if total < 0 {
        return Err(AppError::Conflict(
            "El consumo de reserva es inconsistente".into(),
        ));
    }
    Ok(total)
}

/// Consume reservas activas antes de validar el stock disponible de una venta.
/// El cambio de revisión del producto lo hace apply_stock_delta del caller.
pub(crate) fn consume_reservations_for_sale(
    tx: &Transaction,
    product: &mut Product,
    quantity: i64,
    sale_id: &str,
) -> AppResult<()> {
    if quantity <= 0 {
        return Err(AppError::Validation(
            "La cantidad debe ser mayor que cero".into(),
        ));
    }
    let reservations = {
        let sql = format!(
            "SELECT {RESERVATION_COLUMNS} FROM stock_reservations
             WHERE branch_id=?1 AND product_id=?2 AND status='active'
               AND consumed_quantity < stock_reservations.quantity
             ORDER BY created_at,id"
        );
        let mut statement = tx.prepare(&sql)?;
        let reservations = statement
            .query_map(params![product.branch_id, product.id], reservation_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        reservations
    };
    let mut needed = quantity;
    for reservation in reservations {
        if needed == 0 {
            break;
        }
        let detailed_total = detailed_consumption_total(tx, &reservation.id)?;
        let legacy_remaining = reservation
            .consumed_quantity
            .checked_sub(detailed_total)
            .ok_or_else(|| AppError::Conflict("El consumo de reserva es inconsistente".into()))?;
        if legacy_remaining < 0 {
            return Err(AppError::Conflict(
                "El consumo de reserva es inconsistente".into(),
            ));
        }
        // Si el total agregado todavía contiene consumo legacy, conserva su
        // sale_id. Las ventas nuevas reciben detalle propio y no sustituyen la
        // referencia necesaria para revertir esa parte legacy.
        let legacy_sale_id = if legacy_remaining > 0 {
            reservation.sale_id.clone()
        } else {
            None
        };
        let remaining = reservation
            .quantity
            .checked_sub(reservation.consumed_quantity)
            .ok_or(CoreError::Overflow)?;
        let take = remaining.min(needed);
        if take <= 0 {
            continue;
        }
        let consumed = reservation
            .consumed_quantity
            .checked_add(take)
            .ok_or(CoreError::Overflow)?;
        let fully_consumed = consumed == reservation.quantity;
        let status = if fully_consumed { "consumed" } else { "active" };
        // Una reserva parcialmente consumida vuelve a estar disponible para
        // otras ventas. La tabla de consumos conserva la trazabilidad de cada
        // venta para poder revertirla sin mezclar cantidades.
        let sale_id_value = legacy_sale_id.or_else(|| fully_consumed.then(|| sale_id.to_owned()));
        let now = Utc::now().timestamp_millis();
        let updated = tx.execute(
            "UPDATE stock_reservations
             SET consumed_quantity=?2,status=?3,sale_id=?4,updated_at=?5
             WHERE id=?1 AND status='active' AND consumed_quantity=?6",
            params![
                reservation.id,
                consumed,
                status,
                sale_id_value,
                now,
                reservation.consumed_quantity
            ],
        )?;
        if updated != 1 {
            return Err(AppError::Conflict(
                "La reserva cambió durante la venta".into(),
            ));
        }
        tx.execute(
            "INSERT INTO reservation_sale_consumptions(reservation_id,sale_id,quantity)
             VALUES(?1,?2,?3)
             ON CONFLICT(reservation_id,sale_id) DO UPDATE SET
               quantity=reservation_sale_consumptions.quantity+excluded.quantity",
            params![reservation.id, sale_id, take],
        )?;
        product.stock_reserved = product
            .stock_reserved
            .checked_sub(take)
            .ok_or(CoreError::InsufficientStock)?;
        needed = needed.checked_sub(take).ok_or(CoreError::Overflow)?;
    }
    Ok(())
}

/// Devuelve a reservadas las cantidades consumidas por una venta cancelada.
pub(crate) fn restore_reservations_for_sale(
    tx: &Transaction,
    product: &mut Product,
    sale_id: &str,
) -> AppResult<()> {
    let related = {
        let mut statement = tx.prepare(
            "SELECT c.reservation_id,c.quantity
             FROM reservation_sale_consumptions c
             JOIN stock_reservations r ON r.id=c.reservation_id
             WHERE c.sale_id=?1 AND r.branch_id=?2 AND r.product_id=?3
             ORDER BY c.reservation_id",
        )?;
        let related = statement
            .query_map(params![sale_id, product.branch_id, product.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        related
    };
    let mut restorations = BTreeMap::<String, i64>::new();
    for (reservation_id, quantity) in related {
        if quantity <= 0 {
            return Err(AppError::Conflict(
                "El consumo de reserva no es válido".into(),
            ));
        }
        let total = restorations.entry(reservation_id).or_insert(0);
        *total = total.checked_add(quantity).ok_or(CoreError::Overflow)?;
    }

    // El detalle por venta es autoritativo. Si sale_id identifica una venta
    // legacy y el total agregado excede las filas detalladas, solo el residuo
    // pertenece al fallback; no se vuelve a sumar el total completo.
    let legacy = {
        let mut statement = tx.prepare(
            "SELECT r.id,r.consumed_quantity FROM stock_reservations r
             WHERE r.sale_id=?1 AND r.branch_id=?2 AND r.product_id=?3
               AND r.consumed_quantity>0",
        )?;
        let legacy = statement
            .query_map(params![sale_id, product.branch_id, product.id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        legacy
    };
    for (reservation_id, consumed_quantity) in legacy {
        let detailed_total = detailed_consumption_total(tx, &reservation_id)?;
        let legacy_quantity = consumed_quantity
            .checked_sub(detailed_total)
            .ok_or_else(|| AppError::Conflict("El consumo de reserva es inconsistente".into()))?;
        if legacy_quantity < 0 {
            return Err(AppError::Conflict(
                "El consumo de reserva es inconsistente".into(),
            ));
        }
        if legacy_quantity > 0 {
            let total = restorations.entry(reservation_id).or_insert(0);
            *total = total
                .checked_add(legacy_quantity)
                .ok_or(CoreError::Overflow)?;
        }
    }

    for (reservation_id, quantity) in restorations {
        if quantity <= 0 {
            return Err(AppError::Conflict(
                "El consumo de reserva no es válido".into(),
            ));
        }
        let reservation = get_reservation_conn(tx, &reservation_id)?.ok_or(AppError::NotFound)?;
        if reservation.branch_id != product.branch_id || reservation.product_id != product.id {
            return Err(AppError::Forbidden);
        }
        if reservation.status == "released" {
            return Err(AppError::Conflict(
                "La reserva liberada ya no puede revertirse".into(),
            ));
        }
        let related_quantity: i64 = tx.query_row(
            "SELECT COALESCE(SUM(quantity),0) FROM reservation_sale_consumptions
             WHERE reservation_id=?1 AND sale_id=?2",
            params![reservation.id, sale_id],
            |row| row.get(0),
        )?;
        let detailed_total = detailed_consumption_total(tx, &reservation.id)?;
        let consumed = reservation
            .consumed_quantity
            .checked_sub(quantity)
            .ok_or_else(|| AppError::Conflict("El consumo de reserva es inconsistente".into()))?;
        let remaining_detailed = detailed_total
            .checked_sub(related_quantity)
            .ok_or_else(|| AppError::Conflict("El consumo de reserva es inconsistente".into()))?;
        let remaining_legacy = consumed
            .checked_sub(remaining_detailed)
            .ok_or_else(|| AppError::Conflict("El consumo de reserva es inconsistente".into()))?;
        if remaining_detailed < 0 || remaining_legacy < 0 {
            return Err(AppError::Conflict(
                "El consumo de reserva es inconsistente".into(),
            ));
        }
        let next_sale_id = if remaining_legacy > 0 {
            reservation
                .sale_id
                .clone()
                .filter(|value| value.as_str() != sale_id)
        } else {
            None
        };
        let status = if consumed == reservation.quantity {
            "consumed"
        } else {
            "active"
        };
        product.stock_reserved = product
            .stock_reserved
            .checked_add(quantity)
            .ok_or(CoreError::Overflow)?;
        tx.execute(
            "DELETE FROM reservation_sale_consumptions WHERE reservation_id=?1 AND sale_id=?2",
            params![reservation.id, sale_id],
        )?;
        // Si queda una parte legacy de OTRA venta, conserva su referencia. En
        // caso contrario sale_id queda vacío aunque aún haya detalle de otras
        // ventas: ya no identifica de forma única la reserva.
        tx.execute(
            "UPDATE stock_reservations
             SET consumed_quantity=?2,status=?3,sale_id=?4,updated_at=?5 WHERE id=?1",
            params![
                reservation.id,
                consumed,
                status,
                next_sale_id,
                Utc::now().timestamp_millis()
            ],
        )?;
    }
    Ok(())
}

impl Database {
    pub fn create_reservation(
        &mut self,
        product_id: &str,
        quantity: i64,
        expected_revision: Option<u64>,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<StockReservation> {
        if quantity <= 0 {
            return Err(AppError::Validation(
                "La cantidad debe ser mayor que cero".into(),
            ));
        }
        let branch = self.active_branch();
        let product_id = product_id.to_owned();
        write_operation(
            self,
            "POST",
            &format!("/api/products/{product_id}/reservations"),
            raw_body,
            operation_key,
            move |tx| {
                let mut product =
                    get_product_any_conn(tx, &product_id)?.ok_or(AppError::NotFound)?;
                if product.branch_id != branch {
                    return Err(AppError::Forbidden);
                }
                if !product.active {
                    return Err(AppError::Validation("El producto está inactivo".into()));
                }
                if let Some(expected) = expected_revision {
                    product.check_revision(expected)?;
                }
                product.reserve(quantity)?;
                let now = Utc::now();
                update_product_stock(tx, &product)?;
                let reservation = StockReservation {
                    id: Uuid::new_v4().to_string(),
                    product_id: product.id.clone(),
                    branch_id: product.branch_id.clone(),
                    quantity,
                    consumed_quantity: 0,
                    status: "active".into(),
                    sale_id: None,
                    created_at: now,
                    updated_at: now,
                };
                tx.execute(
                    "INSERT INTO stock_reservations
                     (id,product_id,branch_id,quantity,consumed_quantity,status,sale_id,created_at,updated_at)
                     VALUES(?1,?2,?3,?4,0,'active',NULL,?5,?6)",
                    params![
                        reservation.id,
                        reservation.product_id,
                        reservation.branch_id,
                        reservation.quantity,
                        now.timestamp_millis(),
                        now.timestamp_millis()
                    ],
                )?;
                record_audit_conn(tx, actor_id, "reserve", "product", &product.id)?;
                Ok(reservation)
            },
        )
    }

    pub fn release_reservation(
        &mut self,
        reservation_id: &str,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<StockReservation> {
        let branch = self.active_branch();
        let reservation_id = reservation_id.to_owned();
        write_operation(
            self,
            "DELETE",
            &format!("/api/reservations/{reservation_id}"),
            raw_body,
            operation_key,
            move |tx| {
                let mut reservation =
                    get_reservation_conn(tx, &reservation_id)?.ok_or(AppError::NotFound)?;
                if reservation.branch_id != branch {
                    return Err(AppError::Forbidden);
                }
                if reservation.status != "active"
                    || reservation.sale_id.is_some()
                    || reservation.consumed_quantity != 0
                {
                    return Err(AppError::Conflict(
                        "La reserva ya no está disponible para liberar".into(),
                    ));
                }
                let mut product =
                    get_product_any_conn(tx, &reservation.product_id)?.ok_or(AppError::NotFound)?;
                if product.branch_id != branch {
                    return Err(AppError::Forbidden);
                }
                product.release_reservation(reservation.quantity)?;
                let now = Utc::now();
                update_product_stock(tx, &product)?;
                reservation.status = "released".into();
                reservation.updated_at = now;
                tx.execute(
                    "UPDATE stock_reservations SET status='released',updated_at=?2 WHERE id=?1",
                    params![reservation.id, now.timestamp_millis()],
                )?;
                record_audit_conn(
                    tx,
                    actor_id,
                    "release_reservation",
                    "reservation",
                    &reservation.id,
                )?;
                Ok(reservation)
            },
        )
    }

    pub fn list_reservations(&self) -> AppResult<Vec<StockReservation>> {
        let sql = format!(
            "SELECT {RESERVATION_COLUMNS} FROM stock_reservations
             WHERE branch_id=?1 ORDER BY created_at,id"
        );
        let mut statement = self.conn().prepare(&sql)?;
        let reservations = statement
            .query_map([self.active_branch()], reservation_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(reservations)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_transfer(
        &mut self,
        product_id: &str,
        to_branch_id: &str,
        quantity: i64,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<StockTransfer> {
        if quantity <= 0 {
            return Err(AppError::Validation(
                "La cantidad debe ser mayor que cero".into(),
            ));
        }
        if to_branch_id.trim().is_empty() {
            return Err(AppError::Validation(
                "La sucursal destino es obligatoria".into(),
            ));
        }
        let branch = self.active_branch();
        let product_id = product_id.to_owned();
        let to_branch_id = to_branch_id.to_owned();
        write_operation(
            self,
            "POST",
            "/api/stock/transfers",
            raw_body,
            operation_key,
            move |tx| {
                if to_branch_id == branch {
                    return Err(AppError::Validation(
                        "Origen y destino deben ser diferentes".into(),
                    ));
                }
                ensure_actor_branch_access(tx, actor_id, &to_branch_id)?;
                let destination_active: Option<i64> = tx
                    .query_row(
                        "SELECT active FROM branches WHERE id=?1",
                        params![to_branch_id],
                        |row| row.get(0),
                    )
                    .optional()?;
                if destination_active != Some(1) {
                    return Err(AppError::Validation("La sucursal destino no existe".into()));
                }
                let product = get_product_any_conn(tx, &product_id)?.ok_or(AppError::NotFound)?;
                if product.branch_id != branch {
                    return Err(AppError::Forbidden);
                }
                if !product.active {
                    return Err(AppError::Validation("El producto está inactivo".into()));
                }
                product.check_revision(expected_revision)?;
                if quantity > product.available_stock() {
                    return Err(AppError::from(CoreError::InsufficientStock));
                }
                let transfer = StockTransfer {
                    id: Uuid::new_v4().to_string(),
                    product_id: product.id.clone(),
                    from_branch_id: branch.clone(),
                    to_branch_id: to_branch_id.clone(),
                    quantity,
                    status: "pending".into(),
                    created_at: Utc::now(),
                    completed_at: None,
                };
                tx.execute(
                    "INSERT INTO stock_transfers
                     (id,product_id,from_branch_id,to_branch_id,quantity,status,created_at,completed_at)
                     VALUES(?1,?2,?3,?4,?5,'pending',?6,NULL)",
                    params![
                        transfer.id,
                        transfer.product_id,
                        transfer.from_branch_id,
                        transfer.to_branch_id,
                        transfer.quantity,
                        transfer.created_at.timestamp_millis()
                    ],
                )?;
                record_audit_conn(tx, actor_id, "create_transfer", "transfer", &transfer.id)?;
                Ok(transfer)
            },
        )
    }

    pub fn list_reservation_consumptions(&self) -> AppResult<Vec<ReservationConsumption>> {
        let branch = self.active_branch();
        let mut statement = self.conn().prepare(
            "SELECT c.reservation_id,c.sale_id,c.quantity
             FROM reservation_sale_consumptions c
             JOIN stock_reservations r ON r.id=c.reservation_id
             WHERE r.branch_id=?1 ORDER BY c.reservation_id,c.sale_id",
        )?;
        let consumptions = statement
            .query_map([branch], |row| {
                Ok(ReservationConsumption {
                    reservation_id: row.get(0)?,
                    sale_id: row.get(1)?,
                    quantity: row.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(consumptions)
    }

    pub fn list_transfers(&self) -> AppResult<Vec<StockTransfer>> {
        let sql = format!(
            "SELECT {TRANSFER_COLUMNS} FROM stock_transfers
             WHERE from_branch_id=?1 OR to_branch_id=?1 ORDER BY created_at DESC,id"
        );
        let branch = self.active_branch();
        let mut statement = self.conn().prepare(&sql)?;
        let transfers = statement
            .query_map([branch], transfer_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(transfers)
    }

    pub fn complete_transfer(
        &mut self,
        transfer_id: &str,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<StockTransfer> {
        let branch = self.active_branch();
        let transfer_id = transfer_id.to_owned();
        write_operation(
            self,
            "POST",
            &format!("/api/stock/transfers/{transfer_id}/complete"),
            raw_body,
            operation_key,
            move |tx| {
                let mut transfer =
                    get_transfer_conn(tx, &transfer_id)?.ok_or(AppError::NotFound)?;
                if transfer.from_branch_id != branch {
                    return Err(AppError::Forbidden);
                }
                ensure_actor_branch_access(tx, actor_id, &transfer.to_branch_id)?;
                if transfer.status != "pending" {
                    return Err(AppError::Conflict(
                        "La transferencia ya fue completada".into(),
                    ));
                }
                let mut source =
                    get_product_any_conn(tx, &transfer.product_id)?.ok_or(AppError::NotFound)?;
                if source.branch_id != transfer.from_branch_id {
                    return Err(AppError::Forbidden);
                }
                source.check_revision(expected_revision)?;
                if transfer.quantity > source.available_stock() {
                    return Err(AppError::from(CoreError::InsufficientStock));
                }
                let destination_existing = tx
                    .query_row(
                        "SELECT id FROM products WHERE branch_id=?1 AND sku=?2",
                        params![transfer.to_branch_id, source.sku],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()?;
                let destination_is_new = destination_existing.is_none();
                let mut destination = if let Some(id) = destination_existing {
                    get_product_any_conn(tx, &id)?.ok_or(AppError::NotFound)?
                } else {
                    Product {
                        id: Uuid::new_v4().to_string(),
                        branch_id: transfer.to_branch_id.clone(),
                        sku: source.sku.clone(),
                        codigo_barras: source.codigo_barras.clone(),
                        name: source.name.clone(),
                        category: source.category.clone(),
                        price_cents: source.price_cents,
                        standard_cost_cents: source.standard_cost_cents,
                        stock_on_hand: 0,
                        stock_reserved: 0,
                        low_stock_threshold: source.low_stock_threshold,
                        active: true,
                        revision: 1,
                        updated_at: Utc::now(),
                    }
                };
                if destination.branch_id != transfer.to_branch_id || destination.id == source.id {
                    return Err(AppError::Conflict(
                        "El producto destino no es válido".into(),
                    ));
                }
                if !destination.active {
                    return Err(AppError::Validation(
                        "El producto destino está inactivo".into(),
                    ));
                }
                source.apply_stock_delta(-transfer.quantity)?;
                destination.apply_stock_delta(transfer.quantity)?;
                if destination_is_new {
                    // El alta del producto destino también debe persistirse.
                    tx.execute(
                        "INSERT INTO products
                         (id,branch_id,sku,name,category,price_cents,standard_cost_cents,stock_on_hand,stock_reserved,low_stock_threshold,active,revision,updated_at,codigo_barras)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,1,?11,?12,?13)",
                        params![
                            destination.id,
                            destination.branch_id,
                            destination.sku,
                            destination.name,
                            destination.category,
                            destination.price_cents,
                            destination.standard_cost_cents,
                            destination.stock_on_hand,
                            destination.stock_reserved,
                            destination.low_stock_threshold,
                            db_revision(destination.revision)?,
                            destination.updated_at.timestamp_millis(),
                            destination.codigo_barras
                        ],
                    )?;
                } else {
                    update_product_stock(tx, &destination)?;
                }
                update_product_stock(tx, &source)?;
                let now = Utc::now();
                for (product, delta) in [
                    (&source, -transfer.quantity),
                    (&destination, transfer.quantity),
                ] {
                    tx.execute(
                        "INSERT INTO stock_movements(id,product_id,branch_id,quantity_delta,reason,created_at)
                         VALUES(?1,?2,?3,?4,?5,?6)",
                        params![
                            Uuid::new_v4().to_string(),
                            product.id,
                            product.branch_id,
                            delta,
                            format!("Transferencia {}", transfer.id),
                            now.timestamp_millis()
                        ],
                    )?;
                }
                transfer.status = "completed".into();
                transfer.completed_at = Some(now);
                tx.execute(
                    "UPDATE stock_transfers SET status='completed',completed_at=?2 WHERE id=?1",
                    params![transfer.id, now.timestamp_millis()],
                )?;
                record_audit_conn(tx, actor_id, "complete_transfer", "transfer", &transfer.id)?;
                Ok(transfer)
            },
        )
    }
}
