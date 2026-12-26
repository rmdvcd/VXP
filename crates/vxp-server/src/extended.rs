use std::collections::BTreeMap;

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use vxp_core::{
    extra::{
        AdvancedReport, AuditEvent, Backup, Contact, ContactInput, PurchaseOrder,
        PurchaseOrderInput, PurchaseOrderLine, ReportDay, ReportProduct, SaleDetail, SaleMetadata,
        Settings, Tombstone,
    },
    model::{CoreError, Product, Sale},
};

use crate::{
    db::{
        get_product_any_conn, get_sale_conn, list_all_products_conn, list_sales_conn,
        operation_receipt, page_bound, page_total, raw_operation_request, request_value,
        store_operation_receipt, Database,
    },
    error::{AppError, AppResult},
    migrations::ensure_integrity,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    Customer,
    Supplier,
}

impl ContactKind {
    fn table(self) -> &'static str {
        match self {
            Self::Customer => "customers",
            Self::Supplier => "suppliers",
        }
    }

    fn entity(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Supplier => "supplier",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtendedSyncChanges {
    pub products: Vec<Product>,
    pub sales: Vec<Sale>,
    pub customers: Vec<Contact>,
    pub suppliers: Vec<Contact>,
    pub purchase_orders: Vec<PurchaseOrder>,
    pub sale_details: Vec<SaleDetail>,
    pub settings: Settings,
    pub tombstones: Vec<Tombstone>,
    pub server_time_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RestoreResult {
    pub restored: bool,
}

fn timestamp(value: i64) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(value)
        .single()
        .unwrap_or_else(Utc::now)
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value.and_then(|value| {
        let value = value.trim();
        (!value.is_empty()).then(|| value.to_owned())
    })
}

fn clean_name(value: &str, label: &str) -> AppResult<String> {
    let value = value.trim();
    if value.is_empty() {
        Err(AppError::Validation(format!("{label} es obligatorio")))
    } else if value.chars().count() > 200 {
        Err(AppError::Validation(format!("{label} es demasiado largo")))
    } else {
        Ok(value.to_owned())
    }
}

pub(crate) fn record_audit_conn(
    conn: &Connection,
    actor_id: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO audit_events(id,actor_id,action,entity_type,entity_id,created_at)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            Uuid::new_v4().to_string(),
            actor_id,
            action,
            entity_type,
            entity_id,
            Utc::now().timestamp_millis()
        ],
    )?;
    Ok(())
}

/// Ejecuta una mutación y su recibo en una única transacción inmediata.
/// El JSON original se guarda para detectar reutilización con otro cuerpo.
fn write_operation<T, F>(
    db: &mut Database,
    method: &str,
    path: &str,
    raw_body: &Value,
    operation_key: Option<&str>,
    operation: F,
) -> AppResult<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce(&Transaction) -> AppResult<T>,
{
    let request = raw_operation_request(method, path, raw_body)?;
    let tx = db
        .conn_mut()
        .transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(value) = operation_receipt::<T>(&tx, operation_key, &request)? {
        return Ok(value);
    }
    let value = operation(&tx)?;
    store_operation_receipt(&tx, operation_key, &request, &value)?;
    tx.commit()?;
    Ok(value)
}

fn typed_body<T: Serialize>(value: &T) -> AppResult<Value> {
    request_value(value)
}

/// Migraciones aditivas: no cambian las tablas ni los recibos existentes.
pub fn initialize(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS customers (
             id TEXT PRIMARY KEY,
             name TEXT NOT NULL,
             email TEXT,
             phone TEXT,
             active INTEGER NOT NULL DEFAULT 1,
             revision INTEGER NOT NULL,
             updated_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS suppliers (
             id TEXT PRIMARY KEY,
             name TEXT NOT NULL,
             email TEXT,
             phone TEXT,
             active INTEGER NOT NULL DEFAULT 1,
             revision INTEGER NOT NULL,
             updated_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS purchase_orders (
             id TEXT PRIMARY KEY,
             supplier_id TEXT NOT NULL REFERENCES suppliers(id),
             status TEXT NOT NULL,
             notes TEXT,
             total_cents INTEGER NOT NULL,
             revision INTEGER NOT NULL,
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL,
             received_at INTEGER
         );
         CREATE TABLE IF NOT EXISTS purchase_order_items (
             id TEXT PRIMARY KEY,
             order_id TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
             product_id TEXT NOT NULL REFERENCES products(id),
             quantity INTEGER NOT NULL,
             unit_price_cents INTEGER NOT NULL,
             received_quantity INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE IF NOT EXISTS sale_metadata (
             sale_id TEXT PRIMARY KEY REFERENCES sales(id) ON DELETE CASCADE,
             status TEXT NOT NULL DEFAULT 'completed',
             customer_id TEXT,
             payment_method TEXT,
             notes TEXT,
             discount_cents INTEGER NOT NULL DEFAULT 0,
             tax_cents INTEGER NOT NULL DEFAULT 0,
             revision INTEGER NOT NULL DEFAULT 1,
             updated_at INTEGER NOT NULL,
             cancelled_at INTEGER,
             cancellation_reason TEXT
         );
         CREATE TABLE IF NOT EXISTS settings (
             id INTEGER PRIMARY KEY CHECK(id=1),
             currency TEXT NOT NULL,
             locale TEXT NOT NULL,
             time_zone TEXT NOT NULL,
             utc_offset_minutes INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE IF NOT EXISTS audit_events (
             id TEXT PRIMARY KEY,
             actor_id TEXT NOT NULL,
             action TEXT NOT NULL,
             entity_type TEXT NOT NULL,
             entity_id TEXT NOT NULL,
             created_at INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_customers_active ON customers(active);
         CREATE INDEX IF NOT EXISTS idx_suppliers_active ON suppliers(active);
         CREATE INDEX IF NOT EXISTS idx_purchase_orders_created ON purchase_orders(created_at);
         CREATE INDEX IF NOT EXISTS idx_sale_metadata_status ON sale_metadata(status);
         CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_events(created_at);",
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO settings(id,currency,locale,time_zone,utc_offset_minutes)
         VALUES(1,'USD','es-ES','UTC',0)",
        [],
    )?;
    Ok(())
}

fn contact_from_row(row: &Row<'_>) -> rusqlite::Result<Contact> {
    Ok(Contact {
        id: row.get(0)?,
        name: row.get(1)?,
        email: row.get(2)?,
        phone: row.get(3)?,
        active: row.get::<_, i64>(4)? != 0,
        revision: row.get::<_, i64>(5)? as u64,
        updated_at: timestamp(row.get(6)?),
    })
}

fn get_contact_conn(
    conn: &Connection,
    kind: ContactKind,
    id: &str,
    include_inactive: bool,
) -> AppResult<Option<Contact>> {
    let sql = if include_inactive {
        format!(
            "SELECT id,name,email,phone,active,revision,updated_at FROM {} WHERE id=?1",
            kind.table()
        )
    } else {
        format!(
            "SELECT id,name,email,phone,active,revision,updated_at FROM {} WHERE id=?1 AND active=1",
            kind.table()
        )
    };
    conn.query_row(&sql, params![id], contact_from_row)
        .optional()
        .map_err(AppError::from)
}

impl Database {
    pub fn list_contacts(
        &self,
        kind: ContactKind,
        include_inactive: bool,
    ) -> AppResult<Vec<Contact>> {
        let sql = if include_inactive {
            format!(
                "SELECT id,name,email,phone,active,revision,updated_at FROM {} ORDER BY name COLLATE NOCASE",
                kind.table()
            )
        } else {
            format!(
                "SELECT id,name,email,phone,active,revision,updated_at FROM {} WHERE active=1 ORDER BY name COLLATE NOCASE",
                kind.table()
            )
        };
        let mut statement = self.conn().prepare(&sql)?;
        let contacts = statement
            .query_map([], contact_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(contacts)
    }

    pub fn list_contacts_page(
        &self,
        kind: ContactKind,
        include_inactive: bool,
        limit: usize,
        offset: usize,
    ) -> AppResult<(Vec<Contact>, usize)> {
        let table = kind.table();
        let total = if include_inactive {
            self.conn()
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get::<_, i64>(0)
                })?
        } else {
            self.conn().query_row(
                &format!("SELECT COUNT(*) FROM {table} WHERE active=1"),
                [],
                |row| row.get::<_, i64>(0),
            )?
        };
        let sql = if include_inactive {
            format!(
                "SELECT id,name,email,phone,active,revision,updated_at FROM {table}
                 ORDER BY name COLLATE NOCASE LIMIT ?1 OFFSET ?2"
            )
        } else {
            format!(
                "SELECT id,name,email,phone,active,revision,updated_at FROM {table}
                 WHERE active=1 ORDER BY name COLLATE NOCASE LIMIT ?1 OFFSET ?2"
            )
        };
        let mut statement = self.conn().prepare(&sql)?;
        let contacts = statement
            .query_map(
                params![page_bound(limit), page_bound(offset)],
                contact_from_row,
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((contacts, page_total(total)))
    }

    pub fn get_contact(&self, kind: ContactKind, id: &str) -> AppResult<Option<Contact>> {
        get_contact_conn(self.conn(), kind, id, false)
    }

    pub fn create_contact(
        &mut self,
        kind: ContactKind,
        input: ContactInput,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<Contact> {
        let path = format!("/api/{}", kind.table());
        write_operation(self, "POST", &path, raw_body, operation_key, move |tx| {
            let contact = Contact {
                id: Uuid::new_v4().to_string(),
                name: clean_name(&input.name, "El nombre")?,
                email: clean_optional(input.email),
                phone: clean_optional(input.phone),
                active: true,
                revision: 1,
                updated_at: Utc::now(),
            };
            tx.execute(
                &format!(
                    "INSERT INTO {}(id,name,email,phone,active,revision,updated_at)
                         VALUES(?1,?2,?3,?4,1,1,?5)",
                    kind.table()
                ),
                params![
                    contact.id,
                    contact.name,
                    contact.email,
                    contact.phone,
                    contact.updated_at.timestamp_millis()
                ],
            )?;
            record_audit_conn(tx, actor_id, "create", kind.entity(), &contact.id)?;
            Ok(contact)
        })
    }

    pub fn update_contact(
        &mut self,
        kind: ContactKind,
        id: &str,
        input: ContactInput,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<Contact> {
        let expected = input
            .expected_revision
            .ok_or_else(|| AppError::Validation("expected_revision es obligatorio".into()))?;
        let path = format!("/api/{}/{id}", kind.table());
        write_operation(self, "PUT", &path, raw_body, operation_key, move |tx| {
            let mut contact = get_contact_conn(tx, kind, id, false)?.ok_or(AppError::NotFound)?;
            if contact.revision != expected {
                return Err(AppError::from(CoreError::RevisionConflict {
                    expected,
                    actual: contact.revision,
                }));
            }
            contact.name = clean_name(&input.name, "El nombre")?;
            contact.email = clean_optional(input.email);
            contact.phone = clean_optional(input.phone);
            contact.revision = contact.revision.checked_add(1).ok_or(CoreError::Overflow)?;
            contact.updated_at = Utc::now();
            tx.execute(
                &format!(
                    "UPDATE {} SET name=?2,email=?3,phone=?4,revision=?5,updated_at=?6
                         WHERE id=?1 AND revision=?7",
                    kind.table()
                ),
                params![
                    contact.id,
                    contact.name,
                    contact.email,
                    contact.phone,
                    contact.revision,
                    contact.updated_at.timestamp_millis(),
                    expected
                ],
            )?;
            record_audit_conn(tx, actor_id, "update", kind.entity(), &contact.id)?;
            Ok(contact)
        })
    }

    pub fn deactivate_contact(
        &mut self,
        kind: ContactKind,
        id: &str,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<Contact> {
        let path = format!("/api/{}/{id}", kind.table());
        write_operation(self, "DELETE", &path, raw_body, operation_key, move |tx| {
            let mut contact = get_contact_conn(tx, kind, id, true)?.ok_or(AppError::NotFound)?;
            if !contact.active {
                return Err(AppError::Conflict("El contacto ya está inactivo".into()));
            }
            if contact.revision != expected_revision {
                return Err(AppError::from(CoreError::RevisionConflict {
                    expected: expected_revision,
                    actual: contact.revision,
                }));
            }
            contact.active = false;
            contact.revision = contact.revision.checked_add(1).ok_or(CoreError::Overflow)?;
            contact.updated_at = Utc::now();
            tx.execute(
                &format!(
                    "UPDATE {} SET active=0,revision=?2,updated_at=?3
                         WHERE id=?1 AND revision=?4",
                    kind.table()
                ),
                params![
                    contact.id,
                    contact.revision,
                    contact.updated_at.timestamp_millis(),
                    expected_revision
                ],
            )?;
            record_audit_conn(tx, actor_id, "deactivate", kind.entity(), &contact.id)?;
            Ok(contact)
        })
    }
}

fn purchase_line_from_row(row: &Row<'_>) -> rusqlite::Result<PurchaseOrderLine> {
    let quantity: i64 = row.get(3)?;
    let unit_price: i64 = row.get(4)?;
    Ok(PurchaseOrderLine {
        id: row.get(0)?,
        product_id: row.get(1)?,
        quantity,
        unit_price_cents: unit_price,
        received_quantity: row.get(5)?,
        line_total_cents: quantity.checked_mul(unit_price).unwrap_or(0),
    })
}

fn purchase_order_from_row(row: &Row<'_>) -> rusqlite::Result<PurchaseOrder> {
    Ok(PurchaseOrder {
        id: row.get(0)?,
        supplier_id: row.get(1)?,
        status: row.get(2)?,
        notes: row.get(3)?,
        total_cents: row.get(4)?,
        revision: row.get::<_, i64>(5)? as u64,
        created_at: timestamp(row.get(6)?),
        updated_at: timestamp(row.get(7)?),
        received_at: row.get::<_, Option<i64>>(8)?.map(timestamp),
        lines: Vec::new(),
    })
}

fn get_purchase_order_conn(conn: &Connection, id: &str) -> AppResult<Option<PurchaseOrder>> {
    let mut order = conn
        .query_row(
            "SELECT id,supplier_id,status,notes,total_cents,revision,created_at,updated_at,received_at
             FROM purchase_orders WHERE id=?1",
            params![id],
            purchase_order_from_row,
        )
        .optional()
        .map_err(AppError::from)?;
    if let Some(order) = order.as_mut() {
        let mut statement = conn.prepare(
            "SELECT id,product_id,order_id,quantity,unit_price_cents,received_quantity
             FROM purchase_order_items WHERE order_id=?1 ORDER BY rowid",
        )?;
        order.lines = statement
            .query_map(params![id], purchase_line_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
    }
    Ok(order)
}

impl Database {
    pub fn list_purchase_orders(&self) -> AppResult<Vec<PurchaseOrder>> {
        let ids = {
            let mut statement = self
                .conn()
                .prepare("SELECT id FROM purchase_orders ORDER BY created_at DESC")?;
            let ids = statement
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            ids
        };
        ids.iter()
            .map(|id| get_purchase_order_conn(self.conn(), id)?.ok_or(AppError::NotFound))
            .collect()
    }

    pub fn list_purchase_orders_page(
        &self,
        limit: usize,
        offset: usize,
    ) -> AppResult<(Vec<PurchaseOrder>, usize)> {
        let total = self
            .conn()
            .query_row("SELECT COUNT(*) FROM purchase_orders", [], |row| {
                row.get::<_, i64>(0)
            })?;
        let ids = {
            let mut statement = self.conn().prepare(
                "SELECT id FROM purchase_orders ORDER BY created_at DESC LIMIT ?1 OFFSET ?2",
            )?;
            let x = statement
                .query_map(params![page_bound(limit), page_bound(offset)], |row| {
                    row.get::<_, String>(0)
                })?
                .collect::<Result<Vec<_>, _>>()?;
            x
        };
        let orders = ids
            .iter()
            .map(|id| get_purchase_order_conn(self.conn(), id)?.ok_or(AppError::NotFound))
            .collect::<AppResult<Vec<_>>>()?;
        Ok((orders, page_total(total)))
    }

    pub fn get_purchase_order(&self, id: &str) -> AppResult<PurchaseOrder> {
        get_purchase_order_conn(self.conn(), id)?.ok_or(AppError::NotFound)
    }

    pub fn create_purchase_order(
        &mut self,
        input: PurchaseOrderInput,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<PurchaseOrder> {
        let raw_body = if raw_body.is_null() {
            typed_body(&input)?
        } else {
            raw_body.clone()
        };
        write_operation(
            self,
            "POST",
            "/api/purchase-orders",
            &raw_body,
            operation_key,
            move |tx| {
                if input.lines.is_empty() {
                    return Err(AppError::Validation("La orden necesita líneas".into()));
                }
                let supplier_active: Option<i64> = tx
                    .query_row(
                        "SELECT active FROM suppliers WHERE id=?1",
                        params![input.supplier_id],
                        |row| row.get(0),
                    )
                    .optional()?;
                if supplier_active != Some(1) {
                    return Err(AppError::Validation(
                        "El proveedor no existe o está inactivo".into(),
                    ));
                }
                let order_id = Uuid::new_v4().to_string();
                let now = Utc::now();
                let mut total_cents = 0i64;
                let mut lines = Vec::new();
                for line in &input.lines {
                    if line.product_id.trim().is_empty()
                        || line.quantity <= 0
                        || line.unit_price_cents < 0
                    {
                        return Err(AppError::Validation(
                            "Cantidad, producto o precio no válidos".into(),
                        ));
                    }
                    let active: Option<i64> = tx
                        .query_row(
                            "SELECT active FROM products WHERE id=?1",
                            params![line.product_id],
                            |row| row.get(0),
                        )
                        .optional()?;
                    if active != Some(1) {
                        return Err(AppError::Validation(
                            "El producto no existe o está inactivo".into(),
                        ));
                    }
                    let line_total = line
                        .quantity
                        .checked_mul(line.unit_price_cents)
                        .ok_or(CoreError::Overflow)?;
                    total_cents = total_cents
                        .checked_add(line_total)
                        .ok_or(CoreError::Overflow)?;
                    lines.push(PurchaseOrderLine {
                        id: Uuid::new_v4().to_string(),
                        product_id: line.product_id.clone(),
                        quantity: line.quantity,
                        unit_price_cents: line.unit_price_cents,
                        received_quantity: 0,
                        line_total_cents: line_total,
                    });
                }
                let order = PurchaseOrder {
                    id: order_id,
                    supplier_id: input.supplier_id,
                    status: "pending".into(),
                    notes: clean_optional(input.notes),
                    total_cents,
                    revision: 1,
                    created_at: now,
                    updated_at: now,
                    received_at: None,
                    lines: lines.clone(),
                };
                tx.execute(
                    "INSERT INTO purchase_orders
                     (id,supplier_id,status,notes,total_cents,revision,created_at,updated_at,received_at)
                     VALUES(?1,?2,?3,?4,?5,1,?6,?7,NULL)",
                    params![
                        order.id,
                        order.supplier_id,
                        order.status,
                        order.notes,
                        order.total_cents,
                        order.created_at.timestamp_millis(),
                        order.updated_at.timestamp_millis()
                    ],
                )?;
                for line in &lines {
                    tx.execute(
                        "INSERT INTO purchase_order_items
                         (id,order_id,product_id,quantity,unit_price_cents,received_quantity)
                         VALUES(?1,?2,?3,?4,?5,0)",
                        params![
                            line.id,
                            order.id,
                            line.product_id,
                            line.quantity,
                            line.unit_price_cents
                        ],
                    )?;
                }
                record_audit_conn(tx, actor_id, "create", "purchase_order", &order.id)?;
                Ok(order)
            },
        )
    }

    pub fn receive_purchase_order(
        &mut self,
        id: &str,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<PurchaseOrder> {
        let path = format!("/api/purchase-orders/{id}/receive");
        write_operation(self, "POST", &path, raw_body, operation_key, move |tx| {
            let mut order = get_purchase_order_conn(tx, id)?.ok_or(AppError::NotFound)?;
            if order.revision != expected_revision {
                return Err(AppError::from(CoreError::RevisionConflict {
                    expected: expected_revision,
                    actual: order.revision,
                }));
            }
            if order.status != "pending" {
                return Err(AppError::Conflict("La orden ya fue recibida".into()));
            }
            let now = Utc::now();
            for line in &order.lines {
                let mut product =
                    get_product_any_conn(tx, &line.product_id)?.ok_or(AppError::NotFound)?;
                if !product.active {
                    return Err(AppError::Validation(
                        "No se puede recibir un producto inactivo".into(),
                    ));
                }
                product.apply_stock_delta(line.quantity)?;
                tx.execute(
                    "UPDATE products SET stock_on_hand=?2,revision=?3,updated_at=?4 WHERE id=?1",
                    params![
                        product.id,
                        product.stock_on_hand,
                        product.revision,
                        product.updated_at.timestamp_millis()
                    ],
                )?;
                tx.execute(
                    "INSERT INTO stock_movements(id,product_id,quantity_delta,reason,created_at)
                         VALUES(?1,?2,?3,?4,?5)",
                    params![
                        Uuid::new_v4().to_string(),
                        product.id,
                        line.quantity,
                        format!("Recepción de compra {id}"),
                        now.timestamp_millis()
                    ],
                )?;
                tx.execute(
                    "UPDATE purchase_order_items SET received_quantity=quantity WHERE id=?1",
                    params![line.id],
                )?;
            }
            order.status = "received".into();
            order.revision = order.revision.checked_add(1).ok_or(CoreError::Overflow)?;
            order.updated_at = now;
            order.received_at = Some(now);
            tx.execute(
                "UPDATE purchase_orders SET status=?2,revision=?3,updated_at=?4,received_at=?5
                     WHERE id=?1 AND revision=?6",
                params![
                    order.id,
                    order.status,
                    order.revision,
                    order.updated_at.timestamp_millis(),
                    order
                        .received_at
                        .as_ref()
                        .map(|value| value.timestamp_millis()),
                    expected_revision
                ],
            )?;
            record_audit_conn(tx, actor_id, "receive", "purchase_order", id)?;
            get_purchase_order_conn(tx, id)?.ok_or(AppError::NotFound)
        })
    }
}

fn sale_metadata_from_row(row: &Row<'_>) -> rusqlite::Result<SaleMetadata> {
    Ok(SaleMetadata {
        sale_id: row.get(0)?,
        status: row.get(1)?,
        customer_id: row.get(2)?,
        payment_method: row.get(3)?,
        notes: row.get(4)?,
        discount_cents: row.get(5)?,
        tax_cents: row.get(6)?,
        revision: row.get::<_, i64>(7)? as u64,
        updated_at: timestamp(row.get(8)?),
        cancelled_at: row.get::<_, Option<i64>>(9)?.map(timestamp),
        cancellation_reason: row.get(10)?,
    })
}

fn default_sale_metadata(sale_id: &str) -> SaleMetadata {
    SaleMetadata {
        sale_id: sale_id.to_owned(),
        status: "completed".into(),
        customer_id: None,
        payment_method: None,
        notes: None,
        discount_cents: 0,
        tax_cents: 0,
        revision: 1,
        updated_at: Utc::now(),
        cancelled_at: None,
        cancellation_reason: None,
    }
}

fn get_sale_metadata_conn(conn: &Connection, sale_id: &str) -> AppResult<SaleMetadata> {
    Ok(conn
        .query_row(
            "SELECT sale_id,status,customer_id,payment_method,notes,discount_cents,tax_cents,
             revision,updated_at,cancelled_at,cancellation_reason FROM sale_metadata WHERE sale_id=?1",
            params![sale_id],
            sale_metadata_from_row,
        )
        .optional()?
        .unwrap_or_else(|| default_sale_metadata(sale_id)))
}

impl Database {
    pub fn get_sale_detail(&self, id: &str) -> AppResult<SaleDetail> {
        Ok(SaleDetail {
            sale: get_sale_conn(self.conn(), id).map_err(|error| match error {
                AppError::Database(rusqlite::Error::QueryReturnedNoRows) => AppError::NotFound,
                other => other,
            })?,
            metadata: get_sale_metadata_conn(self.conn(), id)?,
        })
    }

    pub fn list_sale_details(&self) -> AppResult<Vec<SaleDetail>> {
        list_sales_conn(self.conn())?
            .into_iter()
            .map(|sale| {
                Ok(SaleDetail {
                    metadata: get_sale_metadata_conn(self.conn(), &sale.id)?,
                    sale,
                })
            })
            .collect()
    }

    pub fn cancel_sale(
        &mut self,
        id: &str,
        expected_revision: u64,
        reason: &str,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<SaleDetail> {
        let reason = clean_name(reason, "El motivo de cancelación")?;
        let path = format!("/api/sales/{id}/cancel");
        write_operation(self, "POST", &path, raw_body, operation_key, move |tx| {
            let sale = get_sale_conn(tx, id).map_err(|error| match error {
                AppError::Database(rusqlite::Error::QueryReturnedNoRows) => AppError::NotFound,
                other => other,
            })?;
            let mut metadata = get_sale_metadata_conn(tx, id)?;
            if metadata.status == "cancelled" {
                return Err(AppError::Conflict("La venta ya está cancelada".into()));
            }
            if metadata.revision != expected_revision {
                return Err(AppError::from(CoreError::RevisionConflict {
                    expected: expected_revision,
                    actual: metadata.revision,
                }));
            }
            let mut quantities = BTreeMap::<String, i64>::new();
            for line in &sale.lines {
                let quantity = quantities.entry(line.product_id.clone()).or_default();
                *quantity = quantity
                    .checked_add(line.quantity)
                    .ok_or(CoreError::Overflow)?;
            }
            let now = Utc::now();
            for (product_id, quantity) in quantities {
                let mut product =
                    get_product_any_conn(tx, &product_id)?.ok_or(AppError::NotFound)?;
                product.apply_stock_delta(quantity)?;
                tx.execute(
                    "UPDATE products SET stock_on_hand=?2,revision=?3,updated_at=?4 WHERE id=?1",
                    params![
                        product.id,
                        product.stock_on_hand,
                        product.revision,
                        product.updated_at.timestamp_millis()
                    ],
                )?;
                tx.execute(
                    "INSERT INTO stock_movements(id,product_id,quantity_delta,reason,created_at)
                         VALUES(?1,?2,?3,?4,?5)",
                    params![
                        Uuid::new_v4().to_string(),
                        product.id,
                        quantity,
                        format!("Cancelación de venta {id}"),
                        now.timestamp_millis()
                    ],
                )?;
            }
            metadata.status = "cancelled".into();
            metadata.revision = metadata
                .revision
                .checked_add(1)
                .ok_or(CoreError::Overflow)?;
            metadata.updated_at = now;
            metadata.cancelled_at = Some(now);
            metadata.cancellation_reason = Some(reason);
            // Las ventas anteriores a sale_metadata no tienen fila propia.
            // El upsert crea esa fila sin perder datos de ventas nuevas.
            tx.execute(
                    "INSERT INTO sale_metadata
                     (sale_id,status,customer_id,payment_method,notes,discount_cents,tax_cents,revision,updated_at,cancelled_at,cancellation_reason)
                     VALUES(?1,'cancelled',NULL,NULL,NULL,0,0,?2,?3,?4,?5)
                     ON CONFLICT(sale_id) DO UPDATE SET
                     status='cancelled',revision=excluded.revision,updated_at=excluded.updated_at,
                     cancelled_at=excluded.cancelled_at,cancellation_reason=excluded.cancellation_reason
                     WHERE sale_metadata.revision=?6",
                    params![
                        id,
                        metadata.revision,
                        metadata.updated_at.timestamp_millis(),
                        metadata.cancelled_at.as_ref().map(|value| value.timestamp_millis()),
                        metadata.cancellation_reason,
                        expected_revision
                    ],
                )?;
            record_audit_conn(tx, actor_id, "cancel", "sale", id)?;
            Ok(SaleDetail { sale, metadata })
        })
    }

    pub fn get_settings(&self) -> AppResult<Settings> {
        Ok(self
            .conn()
            .query_row(
                "SELECT currency,locale,time_zone,utc_offset_minutes FROM settings WHERE id=1",
                [],
                |row| {
                    Ok(Settings {
                        currency: row.get(0)?,
                        locale: row.get(1)?,
                        time_zone: row.get(2)?,
                        utc_offset_minutes: row.get(3)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default())
    }

    pub fn update_settings(
        &mut self,
        settings: Settings,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<Settings> {
        let currency = settings.currency.trim().to_uppercase();
        if currency.len() != 3 || !currency.chars().all(|value| value.is_ascii_alphabetic()) {
            return Err(AppError::Validation(
                "La moneda debe ser un código ISO de tres letras".into(),
            ));
        }
        let locale = settings.locale.trim().to_owned();
        let time_zone = settings.time_zone.trim().to_owned();
        if locale.is_empty() || locale.chars().count() > 35 || locale.chars().any(char::is_control)
        {
            return Err(AppError::Validation("Locale no válido".into()));
        }
        if time_zone.is_empty()
            || time_zone.chars().count() > 64
            || time_zone.chars().any(char::is_control)
        {
            return Err(AppError::Validation("Zona horaria no válida".into()));
        }
        if !(-840..=840).contains(&settings.utc_offset_minutes) {
            return Err(AppError::Validation(
                "El offset horario está fuera de rango".into(),
            ));
        }
        let utc_offset_minutes = settings.utc_offset_minutes;
        let settings = Settings {
            currency,
            locale,
            time_zone,
            utc_offset_minutes,
        };
        write_operation(
            self,
            "PUT",
            "/api/settings",
            raw_body,
            operation_key,
            move |tx| {
                tx.execute(
                    "UPDATE settings SET currency=?1,locale=?2,time_zone=?3,utc_offset_minutes=?4 WHERE id=1",
                    params![
                        settings.currency,
                        settings.locale,
                        settings.time_zone,
                        settings.utc_offset_minutes
                    ],
                )?;
                record_audit_conn(tx, actor_id, "update", "settings", "1")?;
                Ok(settings)
            },
        )
    }

    pub fn advanced_report(&self, from_ms: i64, to_ms: i64) -> AppResult<AdvancedReport> {
        if from_ms >= to_ms {
            return Err(AppError::Validation(
                "El rango de fechas no es válido".into(),
            ));
        }
        let offset = self.get_settings()?.utc_offset_minutes.clamp(-840, 840);
        let mut days = BTreeMap::<String, (i64, i64)>::new();
        let mut products = BTreeMap::<String, ReportProduct>::new();
        let mut sales_count = 0i64;
        let mut total_cents = 0i64;
        for detail in self.list_sale_details()? {
            if detail.metadata.status == "cancelled" {
                continue;
            }
            let created_ms = detail.sale.created_at.timestamp_millis();
            if created_ms < from_ms || created_ms >= to_ms {
                continue;
            }
            sales_count = sales_count.checked_add(1).ok_or(CoreError::Overflow)?;
            total_cents = total_cents
                .checked_add(detail.sale.total_cents)
                .ok_or(CoreError::Overflow)?;
            let local_date = timestamp(created_ms + offset * 60_000)
                .date_naive()
                .format("%Y-%m-%d")
                .to_string();
            let day = days.entry(local_date).or_default();
            day.0 = day.0.checked_add(1).ok_or(CoreError::Overflow)?;
            day.1 = day
                .1
                .checked_add(detail.sale.total_cents)
                .ok_or(CoreError::Overflow)?;
            for line in detail.sale.lines {
                let product = get_product_any_conn(self.conn(), &line.product_id)?;
                let name = product
                    .map(|product| product.name)
                    .unwrap_or_else(|| line.product_id.clone());
                let entry = products
                    .entry(line.product_id.clone())
                    .or_insert(ReportProduct {
                        product_id: line.product_id.clone(),
                        product_name: name,
                        quantity: 0,
                        total_cents: 0,
                    });
                entry.quantity = entry
                    .quantity
                    .checked_add(line.quantity)
                    .ok_or(CoreError::Overflow)?;
                entry.total_cents = entry
                    .total_cents
                    .checked_add(line.line_total_cents)
                    .ok_or(CoreError::Overflow)?;
            }
        }
        let days = days
            .into_iter()
            .map(|(day, (sales_count, total_cents))| ReportDay {
                day,
                sales_count,
                total_cents,
            })
            .collect();
        let mut top_products: Vec<ReportProduct> = products.into_values().collect();
        top_products.sort_by(|left, right| {
            right
                .total_cents
                .cmp(&left.total_cents)
                .then_with(|| left.product_name.cmp(&right.product_name))
        });
        top_products.truncate(10);
        Ok(AdvancedReport {
            from_ms,
            to_ms,
            sales_count,
            total_cents,
            average_ticket_cents: if sales_count == 0 {
                0
            } else {
                total_cents / sales_count
            },
            days,
            top_products,
        })
    }

    pub fn list_audit_events(&self) -> AppResult<Vec<AuditEvent>> {
        let mut statement = self.conn().prepare(
            "SELECT id,actor_id,action,entity_type,entity_id,created_at
             FROM audit_events ORDER BY created_at DESC LIMIT 500",
        )?;
        let events = statement
            .query_map([], |row| {
                Ok(AuditEvent {
                    id: row.get(0)?,
                    actor_id: row.get(1)?,
                    action: row.get(2)?,
                    entity_type: row.get(3)?,
                    entity_id: row.get(4)?,
                    created_at: timestamp(row.get(5)?),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(events)
    }

    pub fn sync_changes_extended(&self, since_ms: i64) -> AppResult<ExtendedSyncChanges> {
        let products = list_all_products_conn(self.conn())?
            .into_iter()
            .filter(|product| product.updated_at.timestamp_millis() > since_ms)
            .collect();
        let sale_details = self.list_sale_details()?;
        let sales = sale_details
            .iter()
            .filter(|detail| {
                detail.sale.created_at.timestamp_millis() > since_ms
                    || detail.metadata.updated_at.timestamp_millis() > since_ms
            })
            .map(|detail| detail.sale.clone())
            .collect();
        let customers = self
            .list_contacts(ContactKind::Customer, true)?
            .into_iter()
            .filter(|contact| contact.updated_at.timestamp_millis() > since_ms)
            .collect();
        let suppliers = self
            .list_contacts(ContactKind::Supplier, true)?
            .into_iter()
            .filter(|contact| contact.updated_at.timestamp_millis() > since_ms)
            .collect();
        let purchase_orders = self
            .list_purchase_orders()?
            .into_iter()
            .filter(|order| order.updated_at.timestamp_millis() > since_ms)
            .collect();
        let sale_details = sale_details
            .into_iter()
            .filter(|detail| {
                detail.sale.created_at.timestamp_millis() > since_ms
                    || detail.metadata.updated_at.timestamp_millis() > since_ms
            })
            .collect();
        let mut tombstones = Vec::new();
        for product in list_all_products_conn(self.conn())?
            .into_iter()
            .filter(|product| !product.active && product.updated_at.timestamp_millis() > since_ms)
        {
            tombstones.push(Tombstone {
                entity_type: "product".into(),
                entity_id: product.id,
            });
        }
        for (kind, entity) in [
            (ContactKind::Customer, "customer"),
            (ContactKind::Supplier, "supplier"),
        ] {
            for contact in self
                .list_contacts(kind, true)?
                .into_iter()
                .filter(|contact| {
                    !contact.active && contact.updated_at.timestamp_millis() > since_ms
                })
            {
                tombstones.push(Tombstone {
                    entity_type: entity.into(),
                    entity_id: contact.id,
                });
            }
        }
        Ok(ExtendedSyncChanges {
            products,
            sales,
            customers,
            suppliers,
            purchase_orders,
            sale_details,
            settings: self.get_settings()?,
            tombstones,
            server_time_ms: Utc::now().timestamp_millis(),
        })
    }

    pub fn restore_backup(
        &mut self,
        backup: Backup,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<RestoreResult> {
        if backup.format_version != 1 {
            return Err(AppError::Validation(
                "La versión del respaldo no es compatible".into(),
            ));
        }
        write_operation(
            self,
            "POST",
            "/api/backup/restore",
            raw_body,
            operation_key,
            move |tx| {
                // Los usuarios, sesiones y recibos se conservan deliberadamente.
                tx.execute_batch(
                    "DELETE FROM purchase_order_items;
                     DELETE FROM purchase_orders;
                     DELETE FROM sale_metadata;
                     DELETE FROM sale_items;
                     DELETE FROM stock_movements;
                     DELETE FROM sales;
                     DELETE FROM products;
                     DELETE FROM customers;
                     DELETE FROM suppliers;",
                )?;
                for product in &backup.products {
                    tx.execute(
                        "INSERT INTO products
                         (id,sku,name,category,price_cents,stock_on_hand,stock_reserved,
                          low_stock_threshold,active,revision,updated_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                        params![
                            product.id,
                            product.sku,
                            product.name,
                            product.category,
                            product.price_cents,
                            product.stock_on_hand,
                            product.stock_reserved,
                            product.low_stock_threshold,
                            if product.active { 1 } else { 0 },
                            product.revision,
                            product.updated_at.timestamp_millis()
                        ],
                    )?;
                }
                for contact in &backup.customers {
                    tx.execute(
                        "INSERT INTO customers(id,name,email,phone,active,revision,updated_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7)",
                        params![
                            contact.id,
                            contact.name,
                            contact.email,
                            contact.phone,
                            if contact.active { 1 } else { 0 },
                            contact.revision,
                            contact.updated_at.timestamp_millis()
                        ],
                    )?;
                }
                for contact in &backup.suppliers {
                    tx.execute(
                        "INSERT INTO suppliers(id,name,email,phone,active,revision,updated_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7)",
                        params![
                            contact.id,
                            contact.name,
                            contact.email,
                            contact.phone,
                            if contact.active { 1 } else { 0 },
                            contact.revision,
                            contact.updated_at.timestamp_millis()
                        ],
                    )?;
                }
                for detail in &backup.sales {
                    let sale = &detail.sale;
                    tx.execute(
                        "INSERT INTO sales(id,total_cents,revision,created_at) VALUES(?1,?2,?3,?4)",
                        params![
                            sale.id,
                            sale.total_cents,
                            sale.revision,
                            sale.created_at.timestamp_millis()
                        ],
                    )?;
                    for line in &sale.lines {
                        tx.execute(
                            "INSERT INTO sale_items
                             (id,sale_id,product_id,quantity,unit_price_cents,line_total_cents)
                             VALUES(?1,?2,?3,?4,?5,?6)",
                            params![
                                line.id,
                                sale.id,
                                line.product_id,
                                line.quantity,
                                line.unit_price_cents,
                                line.line_total_cents
                            ],
                        )?;
                    }
                    let metadata = &detail.metadata;
                    tx.execute(
                        "INSERT INTO sale_metadata
                         (sale_id,status,customer_id,payment_method,notes,discount_cents,tax_cents,
                          revision,updated_at,cancelled_at,cancellation_reason)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
                        params![
                            sale.id,
                            metadata.status,
                            metadata.customer_id,
                            metadata.payment_method,
                            metadata.notes,
                            metadata.discount_cents,
                            metadata.tax_cents,
                            metadata.revision,
                            metadata.updated_at.timestamp_millis(),
                            metadata
                                .cancelled_at
                                .as_ref()
                                .map(|value| value.timestamp_millis()),
                            metadata.cancellation_reason
                        ],
                    )?;
                }
                for order in &backup.purchase_orders {
                    tx.execute(
                        "INSERT INTO purchase_orders
                         (id,supplier_id,status,notes,total_cents,revision,created_at,updated_at,received_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                        params![
                            order.id,
                            order.supplier_id,
                            order.status,
                            order.notes,
                            order.total_cents,
                            order.revision,
                            order.created_at.timestamp_millis(),
                            order.updated_at.timestamp_millis(),
                            order.received_at.as_ref().map(|value| value.timestamp_millis())
                        ],
                    )?;
                    for line in &order.lines {
                        tx.execute(
                            "INSERT INTO purchase_order_items
                             (id,order_id,product_id,quantity,unit_price_cents,received_quantity)
                             VALUES(?1,?2,?3,?4,?5,?6)",
                            params![
                                line.id,
                                order.id,
                                line.product_id,
                                line.quantity,
                                line.unit_price_cents,
                                line.received_quantity
                            ],
                        )?;
                    }
                }
                tx.execute(
                    "INSERT OR REPLACE INTO settings(id,currency,locale,time_zone,utc_offset_minutes)
                     VALUES(1,?1,?2,?3,?4)",
                    params![
                        backup.settings.currency,
                        backup.settings.locale,
                        backup.settings.time_zone,
                        backup.settings.utc_offset_minutes
                    ],
                )?;
                // Validar antes del commit: cualquier referencia o página
                // dañada revierte toda la restauración.
                ensure_integrity(tx)?;
                record_audit_conn(tx, actor_id, "restore", "backup", "1")?;
                Ok(RestoreResult { restored: true })
            },
        )
    }

    pub fn backup(&self) -> AppResult<Backup> {
        ensure_integrity(self.conn())?;
        Ok(Backup {
            format_version: 1,
            created_at: Utc::now(),
            products: list_all_products_conn(self.conn())?,
            sales: self.list_sale_details()?,
            customers: self.list_contacts(ContactKind::Customer, true)?,
            suppliers: self.list_contacts(ContactKind::Supplier, true)?,
            purchase_orders: self.list_purchase_orders()?,
            settings: self.get_settings()?,
        })
    }
}
