use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction, TransactionBehavior};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use vxp_web_core::{
    extra::{
        AdvancedReport, AuditEvent, Backup, BackupUser, Branch, Contact, ContactInput,
        OperationReceipt, ReportDay, ReportProduct, ReservationConsumption, SaleDetail,
        SaleMetadata, Settings, StockMovement, StockReservation, StockTransfer, Tombstone,
    },
    model::{Capability, CoreError, Product, Role, Sale},
};

use crate::{
    auth::{capabilities_for, permissions_for},
    db::{
        db_revision, get_product_any_conn, get_sale_conn, list_all_products_conn, list_sales_conn,
        operation_receipt, page_bound, page_total, raw_operation_request, store_operation_receipt,
        Database,
    },
    error::{AppError, AppResult},
    migrations::ensure_integrity,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    Customer,
}

impl ContactKind {
    fn table(self) -> &'static str {
        match self {
            Self::Customer => "customers",
        }
    }

    fn entity(self) -> &'static str {
        match self {
            Self::Customer => "customer",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtendedSyncChanges {
    pub products: Vec<Product>,
    pub sales: Vec<Sale>,
    pub customers: Vec<Contact>,
    pub branches: Vec<Branch>,
    pub reservations: Vec<StockReservation>,
    pub transfers: Vec<StockTransfer>,
    pub reservation_consumptions: Vec<ReservationConsumption>,
    pub sale_details: Vec<SaleDetail>,
    #[serde(default)]
    pub stock_movements: Vec<StockMovement>,
    #[serde(default)]
    pub business_records: Vec<vxp_web_core::BusinessRecord>,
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
pub(crate) fn write_operation<T, F>(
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

fn backup_business_records(conn: &Connection) -> AppResult<Vec<vxp_web_core::BusinessRecord>> {
    let mut statement = conn.prepare(
        "SELECT module,id,branch_id,data,revision,created_at,updated_at,deleted_at FROM business_records ORDER BY module,id",
    )?;
    let records = statement
        .query_map([], |row| {
            let created_at = chrono::Utc
                .timestamp_millis_opt(row.get::<_, i64>(5)?)
                .single()
                .unwrap_or_else(chrono::Utc::now);
            let updated_at = chrono::Utc
                .timestamp_millis_opt(row.get::<_, i64>(6)?)
                .single()
                .unwrap_or_else(chrono::Utc::now);
            let deleted_at = row.get::<_, Option<i64>>(7)?.map(|value| {
                chrono::Utc
                    .timestamp_millis_opt(value)
                    .single()
                    .unwrap_or_else(chrono::Utc::now)
            });
            Ok(vxp_web_core::BusinessRecord {
                module: row.get(0)?,
                id: row.get(1)?,
                branch_id: row.get(2)?,
                data: serde_json::from_str(&row.get::<_, String>(3)?).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?,
                revision: u64::try_from(row.get::<_, i64>(4)?).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        4,
                        rusqlite::types::Type::Integer,
                        Box::new(error),
                    )
                })?,
                created_at,
                updated_at,
                deleted_at,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(records)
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
        branch_id: row.get(1)?,
        name: row.get(2)?,
        email: row.get(3)?,
        phone: row.get(4)?,
        active: row.get::<_, i64>(5)? != 0,
        revision: row.get::<_, i64>(6)? as u64,
        updated_at: timestamp(row.get(7)?),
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
            "SELECT id,branch_id,name,email,phone,active,revision,updated_at FROM {} WHERE id=?1",
            kind.table()
        )
    } else {
        format!(
            "SELECT id,branch_id,name,email,phone,active,revision,updated_at FROM {} WHERE id=?1 AND active=1",
            kind.table()
        )
    };
    conn.query_row(&sql, params![id], contact_from_row)
        .optional()
        .map_err(AppError::from)
}

fn ensure_contact_branch(contact: &Contact, branch: &str) -> AppResult<()> {
    if contact.branch_id == branch {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

impl Database {
    pub fn list_contacts(
        &self,
        kind: ContactKind,
        include_inactive: bool,
    ) -> AppResult<Vec<Contact>> {
        let branch = self.active_branch();
        let sql = if include_inactive {
            format!(
                "SELECT id,branch_id,name,email,phone,active,revision,updated_at FROM {}
                 WHERE branch_id=?1 ORDER BY name COLLATE NOCASE",
                kind.table()
            )
        } else {
            format!(
                "SELECT id,branch_id,name,email,phone,active,revision,updated_at FROM {}
                 WHERE branch_id=?1 AND active=1 ORDER BY name COLLATE NOCASE",
                kind.table()
            )
        };
        let mut statement = self.conn().prepare(&sql)?;
        let contacts = statement
            .query_map([branch], contact_from_row)?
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
        let branch = self.active_branch();
        let total = if include_inactive {
            self.conn().query_row(
                &format!("SELECT COUNT(*) FROM {table} WHERE branch_id=?1"),
                params![branch],
                |row| row.get::<_, i64>(0),
            )?
        } else {
            self.conn().query_row(
                &format!("SELECT COUNT(*) FROM {table} WHERE branch_id=?1 AND active=1"),
                params![branch],
                |row| row.get::<_, i64>(0),
            )?
        };
        let sql = if include_inactive {
            format!(
                "SELECT id,branch_id,name,email,phone,active,revision,updated_at FROM {table}
                 WHERE branch_id=?3 ORDER BY name COLLATE NOCASE LIMIT ?1 OFFSET ?2"
            )
        } else {
            format!(
                "SELECT id,branch_id,name,email,phone,active,revision,updated_at FROM {table}
                 WHERE branch_id=?3 AND active=1 ORDER BY name COLLATE NOCASE LIMIT ?1 OFFSET ?2"
            )
        };
        let mut statement = self.conn().prepare(&sql)?;
        let contacts = statement
            .query_map(
                params![page_bound(limit), page_bound(offset), branch],
                contact_from_row,
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((contacts, page_total(total)))
    }

    pub fn get_contact(
        &self,
        kind: ContactKind,
        id: &str,
        include_inactive: bool,
    ) -> AppResult<Option<Contact>> {
        let contact = get_contact_conn(self.conn(), kind, id, include_inactive)?;
        if let Some(contact) = &contact {
            ensure_contact_branch(contact, &self.active_branch())?;
        }
        Ok(contact)
    }

    pub fn create_contact(
        &mut self,
        kind: ContactKind,
        input: ContactInput,
        operation_key: Option<&str>,
        raw_body: &Value,
        actor_id: &str,
    ) -> AppResult<Contact> {
        let branch = self.active_branch();
        let path = format!("/api/{}", kind.table());
        write_operation(self, "POST", &path, raw_body, operation_key, move |tx| {
            let now = Utc::now();
            let contact = Contact {
                id: Uuid::new_v4().to_string(),
                branch_id: branch.clone(),
                name: clean_name(&input.name, "El nombre")?,
                email: clean_optional(input.email),
                phone: clean_optional(input.phone),
                active: true,
                revision: 1,
                updated_at: now,
            };
            tx.execute(
                &format!(
                    "INSERT INTO {} (id,branch_id,name,email,phone,active,revision,updated_at)
                     VALUES(?1,?2,?3,?4,?5,1,1,?6)",
                    kind.table()
                ),
                params![
                    contact.id,
                    contact.branch_id,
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
        let branch = self.active_branch();
        let path = format!("/api/{}/{id}", kind.table());
        write_operation(self, "PUT", &path, raw_body, operation_key, move |tx| {
            let mut contact = get_contact_conn(tx, kind, id, false)?.ok_or(AppError::NotFound)?;
            ensure_contact_branch(&contact, &branch)?;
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
                     WHERE id=?1 AND branch_id=?7 AND revision=?8",
                    kind.table()
                ),
                params![
                    contact.id,
                    contact.name,
                    contact.email,
                    contact.phone,
                    db_revision(contact.revision)?,
                    contact.updated_at.timestamp_millis(),
                    branch,
                    db_revision(expected)?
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
        let branch = self.active_branch();
        let path = format!("/api/{}/{id}", kind.table());
        write_operation(self, "DELETE", &path, raw_body, operation_key, move |tx| {
            let mut contact = get_contact_conn(tx, kind, id, true)?.ok_or(AppError::NotFound)?;
            ensure_contact_branch(&contact, &branch)?;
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
                     WHERE id=?1 AND branch_id=?4 AND revision=?5",
                    kind.table()
                ),
                params![
                    contact.id,
                    db_revision(contact.revision)?,
                    contact.updated_at.timestamp_millis(),
                    branch,
                    db_revision(expected_revision)?
                ],
            )?;
            record_audit_conn(tx, actor_id, "deactivate", kind.entity(), &contact.id)?;
            Ok(contact)
        })
    }
}

fn sale_metadata_from_row(row: &Row<'_>) -> rusqlite::Result<SaleMetadata> {
    Ok(SaleMetadata {
        sale_id: row.get(0)?,
        status: row.get(1)?,
        customer_id: row.get(2)?,
        customer_name: row.get(3)?,
        payment_method: row.get(4)?,
        notes: row.get(5)?,
        discount_cents: row.get(6)?,
        tax_cents: row.get(7)?,
        revision: row.get::<_, i64>(8)? as u64,
        updated_at: timestamp(row.get(9)?),
        cancelled_at: row.get::<_, Option<i64>>(10)?.map(timestamp),
        cancellation_reason: row.get(11)?,
    })
}

fn default_sale_metadata(sale_id: &str) -> SaleMetadata {
    SaleMetadata {
        sale_id: sale_id.to_owned(),
        status: "completed".into(),
        customer_id: None,
        customer_name: None,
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
            "SELECT sale_id,status,customer_id,customer_name,payment_method,notes,discount_cents,tax_cents,
             revision,updated_at,cancelled_at,cancellation_reason FROM sale_metadata WHERE sale_id=?1",
            params![sale_id],
            sale_metadata_from_row,
        )
        .optional()?
        .unwrap_or_else(|| default_sale_metadata(sale_id)))
}

impl Database {
    pub fn get_sale_detail(&self, id: &str) -> AppResult<SaleDetail> {
        let sale = get_sale_conn(self.conn(), id).map_err(|error| match error {
            AppError::Database(rusqlite::Error::QueryReturnedNoRows) => AppError::NotFound,
            other => other,
        })?;
        if sale.branch_id != self.active_branch() {
            return Err(AppError::Forbidden);
        }
        Ok(SaleDetail {
            metadata: get_sale_metadata_conn(self.conn(), id)?,
            sale,
        })
    }

    pub fn list_sale_details(&self) -> AppResult<Vec<SaleDetail>> {
        let branch = self.active_branch();
        list_sales_conn(self.conn())?
            .into_iter()
            .filter(|sale| sale.branch_id == branch)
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
        let branch = self.active_branch();
        let path = format!("/api/sales/{id}/cancel");
        write_operation(self, "POST", &path, raw_body, operation_key, move |tx| {
            let sale = get_sale_conn(tx, id).map_err(|error| match error {
                AppError::Database(rusqlite::Error::QueryReturnedNoRows) => AppError::NotFound,
                other => other,
            })?;
            if sale.branch_id != branch {
                return Err(AppError::Forbidden);
            }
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
                if product.branch_id != branch {
                    return Err(AppError::Forbidden);
                }
                crate::inventory::restore_reservations_for_sale(tx, &mut product, id)?;
                product.apply_stock_delta(quantity)?;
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
                tx.execute(
                    "INSERT INTO stock_movements(id,product_id,branch_id,quantity_delta,reason,created_at)
                     VALUES(?1,?2,?3,?4,?5,?6)",
                    params![
                        Uuid::new_v4().to_string(),
                        product.id,
                        product.branch_id,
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
            tx.execute(
                "INSERT INTO sale_metadata
                 (sale_id,status,customer_id,customer_name,payment_method,notes,discount_cents,tax_cents,revision,updated_at,cancelled_at,cancellation_reason)
                 VALUES(?1,'cancelled',?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
                 ON CONFLICT(sale_id) DO UPDATE SET
                 status='cancelled',customer_id=excluded.customer_id,customer_name=excluded.customer_name,
                 payment_method=excluded.payment_method,notes=excluded.notes,
                 discount_cents=excluded.discount_cents,tax_cents=excluded.tax_cents,
                 revision=excluded.revision,updated_at=excluded.updated_at,
                 cancelled_at=excluded.cancelled_at,cancellation_reason=excluded.cancellation_reason
                 WHERE sale_metadata.revision=?12",
                params![
                    id,
                    metadata.customer_id,
                    metadata.customer_name,
                    metadata.payment_method,
                    metadata.notes,
                    metadata.discount_cents,
                    metadata.tax_cents,
                    db_revision(metadata.revision)?,
                    metadata.updated_at.timestamp_millis(),
                    metadata.cancelled_at.as_ref().map(|value| value.timestamp_millis()),
                    metadata.cancellation_reason,
                    db_revision(expected_revision)?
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
                let name = line
                    .product_name
                    .clone()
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
        let branch = self.active_branch();
        let products = list_all_products_conn(self.conn())?
            .into_iter()
            .filter(|product| {
                product.branch_id == branch && product.updated_at.timestamp_millis() > since_ms
            })
            .collect();
        let sale_details = self
            .list_sale_details()?
            .into_iter()
            .filter(|detail| {
                detail.sale.created_at.timestamp_millis() > since_ms
                    || detail.metadata.updated_at.timestamp_millis() > since_ms
            })
            .collect::<Vec<_>>();
        let sales = sale_details
            .iter()
            .map(|detail| detail.sale.clone())
            .collect();
        let customers = self
            .list_contacts(ContactKind::Customer, true)?
            .into_iter()
            .filter(|contact| contact.updated_at.timestamp_millis() > since_ms)
            .collect();
        let stock_movements = crate::business::list_movements(self, true)?
            .into_iter()
            .filter(|movement| {
                // No hay updated_at en este DTO legacy: todos los activos se
                // reenvían para que una restauración no quede invisible.
                movement.deleted_at.is_none()
                    || movement.created_at.timestamp_millis() > since_ms
                    || movement
                        .deleted_at
                        .as_ref()
                        .is_some_and(|deleted_at| deleted_at.timestamp_millis() > since_ms)
            })
            .collect::<Vec<_>>();
        // list_records ya limita la consulta a la sucursal activa. Iterar los
        // módulos evita leer datos ajenos sólo para descartarlos después.
        let mut business_records: Vec<vxp_web_core::BusinessRecord> = Vec::new();
        for module in [
            crate::business::Module::Cuadre,
            crate::business::Module::Contabilidad,
            crate::business::Module::Monedas,
            crate::business::Module::Precios,
            crate::business::Module::FichasCosto,
            crate::business::Module::Fiados,
            crate::business::Module::Licencia,
            crate::business::Module::Impresiones,
        ] {
            business_records.extend(crate::business::list_records(self, module, true)?);
        }
        business_records.retain(|record| {
            record.created_at.timestamp_millis() > since_ms
                || record.updated_at.timestamp_millis() > since_ms
                || record
                    .deleted_at
                    .as_ref()
                    .is_some_and(|deleted_at| deleted_at.timestamp_millis() > since_ms)
        });
        let mut tombstones = Vec::new();
        for product in list_all_products_conn(self.conn())?
            .into_iter()
            .filter(|product| {
                product.branch_id == branch
                    && !product.active
                    && product.updated_at.timestamp_millis() > since_ms
            })
        {
            tombstones.push(Tombstone {
                entity_type: "product".into(),
                entity_id: product.id,
            });
        }
        for contact in self
            .list_contacts(ContactKind::Customer, true)?
            .into_iter()
            .filter(|contact| !contact.active && contact.updated_at.timestamp_millis() > since_ms)
        {
            tombstones.push(Tombstone {
                entity_type: "customer".into(),
                entity_id: contact.id,
            });
        }
        for movement in &stock_movements {
            if movement.deleted_at.is_some() {
                tombstones.push(Tombstone {
                    entity_type: "stock_movement".into(),
                    entity_id: movement.id.clone(),
                });
            }
        }
        for record in &business_records {
            if record.deleted_at.is_some() {
                tombstones.push(Tombstone {
                    entity_type: format!("business:{}", record.module),
                    entity_id: record.id.clone(),
                });
            }
        }
        Ok(ExtendedSyncChanges {
            products,
            sales,
            customers,
            branches: self.list_branches()?,
            reservations: self.list_reservations()?,
            transfers: self.list_transfers()?,
            reservation_consumptions: self.list_reservation_consumptions()?,
            sale_details,
            stock_movements,
            business_records,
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
        if backup.format_version != 1
            && backup.format_version != 2
            && backup.format_version != crate::backup::BACKUP_FORMAT_VERSION
        {
            return Err(AppError::Validation(
                "La versión del respaldo no es compatible".into(),
            ));
        }
        let (actor_role, can_manage_users) = {
            let actor = self
                .find_user_by_id(actor_id)?
                .ok_or(AppError::Unauthorized)?;
            if !actor.active {
                return Err(AppError::Unauthorized);
            }
            let role = Role::parse(&actor.role)
                .ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
            let can_manage_users = actor.has_capability(Capability::UsersManage)?;
            (role, can_manage_users)
        };
        if !backup.users.is_empty() && (actor_role != Role::Admin || !can_manage_users) {
            return Err(AppError::Forbidden);
        }
        let previous_backup = backup_all(self.conn())?;
        let previous_json = serde_json::to_string(&previous_backup).map_err(|error| {
            AppError::Internal(format!("No se pudo preparar el respaldo previo: {error}"))
        })?;
        // Si el respaldo no importa cuentas, todas las cuentas actuales se
        // conservan. Si importa cuentas, sólo la sesión del actuante puede
        // conservarse cuando su propia cuenta está omitida. Guardamos las
        // asignaciones y las sucursales necesarias antes de reemplazar el
        // contenido comercial; no se reintroducen sucursales ajenas a esas
        // cuentas ni se amplía el ámbito de las cuentas importadas.
        let preserved_user_ids: BTreeSet<String> = if backup.users.is_empty() {
            previous_backup
                .users
                .iter()
                .map(|user| user.id.clone())
                .collect()
        } else if backup.users.iter().any(|user| user.id.as_str() == actor_id) {
            BTreeSet::new()
        } else {
            BTreeSet::from([actor_id.to_owned()])
        };
        let preserved_assignments = previous_backup
            .users
            .iter()
            .filter(|user| preserved_user_ids.contains(&user.id))
            .flat_map(|user| {
                let user_id = user.id.clone();
                user.branch_ids
                    .iter()
                    .map(move |branch_id| (user_id.clone(), branch_id.clone()))
            })
            .collect::<Vec<_>>();
        let preserved_branches = previous_backup.branches.clone();
        write_operation(
            self,
            "POST",
            "/api/backup/restore",
            raw_body,
            operation_key,
            move |tx| {
                tx.execute(
                    "INSERT INTO backup_history(id,created_at,body) VALUES(?1,?2,?3)",
                    params![
                        Uuid::new_v4().to_string(),
                        Utc::now().timestamp_millis(),
                        previous_json
                    ],
                )?;
                // Las sesiones de los demás usuarios se invalidan si el
                // respaldo incluye usuarios; la sesión del actor se conserva.
                if !backup.users.is_empty() {
                    tx.execute("DELETE FROM sessions WHERE user_id<>?1", params![actor_id])?;
                    tx.execute("DELETE FROM users WHERE id<>?1", params![actor_id])?;
                }
                tx.execute_batch(
                    "DELETE FROM business_records;
                     DELETE FROM reservation_sale_consumptions;
                     DELETE FROM stock_reservations;
                     DELETE FROM stock_transfers;
                     DELETE FROM stock_movements;
                     DELETE FROM sale_metadata;
                     DELETE FROM sale_items;
                     DELETE FROM sales;
                     DELETE FROM products;
                     DELETE FROM customers;
                     DELETE FROM user_branch_assignments;
                     DELETE FROM branches;",
                )?;

                for branch in &backup.branches {
                    tx.execute(
                        "INSERT INTO branches(id,name,active,created_at) VALUES(?1,?2,?3,?4)
                         ON CONFLICT(id) DO UPDATE SET name=excluded.name,active=excluded.active",
                        params![
                            branch.id,
                            branch.name,
                            if branch.active { 1 } else { 0 },
                            branch.created_at.timestamp_millis()
                        ],
                    )?;
                }
                tx.execute(
                    "INSERT OR IGNORE INTO branches(id,name,active,created_at) VALUES('main','Sucursal principal',1,0)",
                    [],
                )?;
                // Una cuenta omitida conserva su acceso multi-sucursal incluso
                // cuando el respaldo comercial no incluye esa sucursal. Las
                // definiciones del respaldo tienen precedencia por `id`.
                for branch in &preserved_branches {
                    let required = preserved_assignments.iter().any(|(user_id, branch_id)| {
                        preserved_user_ids.contains(user_id) && branch_id == &branch.id
                    });
                    if !required {
                        continue;
                    }
                    tx.execute(
                        "INSERT OR IGNORE INTO branches(id,name,active,created_at) VALUES(?1,?2,?3,?4)",
                        params![
                            branch.id,
                            branch.name,
                            if branch.active { 1 } else { 0 },
                            branch.created_at.timestamp_millis()
                        ],
                    )?;
                }

                // Los registros operativos referencia sucursales: se insertan
                // después de crear las sucursales del respaldo.
                for record in &backup.business_records {
                    let module =
                        crate::business::Module::parse(&record.module).ok_or_else(|| {
                            AppError::Validation("Módulo operativo no válido en el respaldo".into())
                        })?;
                    let normalized = crate::business::normalize_data(module, record.data.clone())?;
                    let data = serde_json::to_string(&normalized).map_err(|error| {
                        AppError::Validation(format!("Registro de respaldo inválido: {error}"))
                    })?;
                    tx.execute(
                        "INSERT INTO business_records(module,id,branch_id,data,revision,created_at,updated_at,deleted_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![
                            module.as_str(),
                            record.id,
                            record.branch_id,
                            data,
                            db_revision(record.revision)?,
                            record.created_at.timestamp_millis(),
                            record.updated_at.timestamp_millis(),
                            record.deleted_at.as_ref().map(|value| value.timestamp_millis())
                        ],
                    )?;
                }

                for product in &backup.products {
                    tx.execute(
                        "INSERT INTO products
                         (id,branch_id,sku,name,category,price_cents,standard_cost_cents,stock_on_hand,stock_reserved,low_stock_threshold,active,revision,updated_at,codigo_barras)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
                        params![
                            product.id, product.branch_id, product.sku, product.name,
                            product.category, product.price_cents, product.standard_cost_cents,
                            product.stock_on_hand, product.stock_reserved,
                            product.low_stock_threshold, if product.active { 1 } else { 0 },
                            db_revision(product.revision)?, product.updated_at.timestamp_millis(),
                            product.codigo_barras
                        ],
                    )?;
                }
                for contact in &backup.customers {
                    tx.execute(
                        "INSERT INTO customers(id,branch_id,name,email,phone,active,revision,updated_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![
                            contact.id, contact.branch_id, contact.name, contact.email,
                            contact.phone, if contact.active { 1 } else { 0 }, db_revision(contact.revision)?,
                            contact.updated_at.timestamp_millis()
                        ],
                    )?;
                }
                for detail in &backup.sales {
                    let sale = &detail.sale;
                    tx.execute(
                        "INSERT INTO sales(id,branch_id,total_cents,revision,created_at) VALUES(?1,?2,?3,?4,?5)",
                        params![sale.id, sale.branch_id, sale.total_cents, db_revision(sale.revision)?, sale.created_at.timestamp_millis()],
                    )?;
                    for line in &sale.lines {
                        tx.execute(
                            "INSERT INTO sale_items
                             (id,sale_id,product_id,product_name,product_sku,quantity,unit_price_cents,line_total_cents,product_codigo_barras)
                             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                            params![line.id, sale.id, line.product_id, line.product_name, line.product_sku,
                                line.quantity, line.unit_price_cents, line.line_total_cents,
                                line.product_codigo_barras],
                        )?;
                    }
                    let metadata = &detail.metadata;
                    tx.execute(
                        "INSERT INTO sale_metadata
                         (sale_id,status,customer_id,customer_name,payment_method,notes,discount_cents,tax_cents,revision,updated_at,cancelled_at,cancellation_reason)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                        params![sale.id, metadata.status, metadata.customer_id, metadata.customer_name,
                            metadata.payment_method, metadata.notes, metadata.discount_cents, metadata.tax_cents,
                            db_revision(metadata.revision)?, metadata.updated_at.timestamp_millis(),
                            metadata.cancelled_at.as_ref().map(|value| value.timestamp_millis()),
                            metadata.cancellation_reason],
                    )?;
                }
                for movement in &backup.stock_movements {
                    tx.execute(
                        "INSERT INTO stock_movements(id,product_id,branch_id,quantity_delta,reason,created_at,deleted_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7)",
                        params![movement.id, movement.product_id, movement.branch_id,
                            movement.quantity_delta, movement.reason, movement.created_at.timestamp_millis(),
                            movement.deleted_at.map(|value| value.timestamp_millis())],
                    )?;
                }
                for reservation in &backup.reservations {
                    tx.execute(
                        "INSERT INTO stock_reservations(id,product_id,branch_id,quantity,consumed_quantity,status,sale_id,created_at,updated_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                        params![reservation.id, reservation.product_id, reservation.branch_id,
                            reservation.quantity, reservation.consumed_quantity, reservation.status,
                            reservation.sale_id, reservation.created_at.timestamp_millis(), reservation.updated_at.timestamp_millis()],
                    )?;
                }
                for consumption in &backup.reservation_consumptions {
                    tx.execute(
                        "INSERT INTO reservation_sale_consumptions(reservation_id,sale_id,quantity)
                         VALUES(?1,?2,?3)",
                        params![
                            consumption.reservation_id,
                            consumption.sale_id,
                            consumption.quantity
                        ],
                    )?;
                }
                // Compatibilidad con respaldo sin el detalle de consumos.
                // El detalle por venta es autoritativo; si el total agregado
                // tiene un residuo identifiable por sale_id, lo convertimos en
                // una fila legacy sin duplicar las otras ventas.
                for reservation in &backup.reservations {
                    let detailed_total: i64 = tx.query_row(
                        "SELECT COALESCE(SUM(quantity),0) FROM reservation_sale_consumptions
                         WHERE reservation_id=?1",
                        params![reservation.id],
                        |row| row.get(0),
                    )?;
                    let legacy_quantity = reservation
                        .consumed_quantity
                        .checked_sub(detailed_total)
                        .ok_or(CoreError::Overflow)?;
                    if legacy_quantity < 0 {
                        return Err(AppError::Conflict(
                            "El consumo de reserva es inconsistente".into(),
                        ));
                    }
                    if legacy_quantity > 0 {
                        if let Some(sale_id) = &reservation.sale_id {
                            tx.execute(
                                "INSERT INTO reservation_sale_consumptions(reservation_id,sale_id,quantity)
                                 VALUES(?1,?2,?3)
                                 ON CONFLICT(reservation_id,sale_id) DO UPDATE SET
                                   quantity=reservation_sale_consumptions.quantity+excluded.quantity",
                                params![reservation.id, sale_id, legacy_quantity],
                            )?;
                        }
                        // Sin sale_id no hay una atribución legacy segura;
                        // conservamos el total sin inventar una referencia.
                    }
                }
                for transfer in &backup.transfers {
                    tx.execute(
                        "INSERT INTO stock_transfers(id,product_id,from_branch_id,to_branch_id,quantity,status,created_at,completed_at)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![transfer.id, transfer.product_id, transfer.from_branch_id,
                            transfer.to_branch_id, transfer.quantity, transfer.status,
                            transfer.created_at.timestamp_millis(),
                            transfer.completed_at.as_ref().map(|value| value.timestamp_millis())],
                    )?;
                }

                if !backup.users.is_empty() {
                    for user in &backup.users {
                        let role = Role::parse(&user.role).ok_or_else(|| {
                            AppError::Validation("Rol no válido en el respaldo".into())
                        })?;
                        let normalized_overrides = match user.permission_overrides.as_deref() {
                            Some(raw) => {
                                permissions_for(role, Some(raw))?;
                                capabilities_for(role, Some(raw))?;
                                if role == Role::Admin {
                                    // La restauración de usuarios ya exige Admin;
                                    // conserva su override explícito.
                                    Some(raw.to_owned())
                                } else {
                                    // Un respaldo no debe reintroducir valores
                                    // reservados latentes en cuentas no Admin.
                                    Some(crate::auth::normalize_override_for_storage(raw, false)?)
                                }
                            }
                            None => None,
                        };
                        tx.execute(
                            "INSERT INTO users(id,username,password_hash,role,active,created_at,permission_overrides)
                             VALUES(?1,?2,?3,?4,?5,?6,?7)
                             ON CONFLICT(id) DO UPDATE SET username=excluded.username,password_hash=excluded.password_hash,
                             role=excluded.role,active=excluded.active,created_at=excluded.created_at,
                             permission_overrides=excluded.permission_overrides",
                            params![user.id, user.username, user.password_hash, role.as_str(),
                                if user.active { 1 } else { 0 }, user.created_at.timestamp_millis(),
                                normalized_overrides],
                        )?;
                        tx.execute(
                            "DELETE FROM user_branch_assignments WHERE user_id=?1",
                            params![user.id],
                        )?;
                        for branch_id in &user.branch_ids {
                            tx.execute(
                                "INSERT INTO user_branch_assignments(user_id,branch_id) VALUES(?1,?2)",
                                params![user.id, branch_id],
                            )?;
                        }
                    }
                }
                // Restaurar las asignaciones de las cuentas omitidas después
                // de importar las cuentas nuevas evita que el `ON DELETE
                // CASCADE` o el reemplazo de sucursales las borre. Una cuenta
                // importada ya recibió exclusivamente `branch_ids` del backup.
                for (user_id, branch_id) in &preserved_assignments {
                    if !preserved_user_ids.contains(user_id) {
                        continue;
                    }
                    let user_exists: Option<i64> = tx
                        .query_row("SELECT 1 FROM users WHERE id=?1", params![user_id], |row| {
                            row.get(0)
                        })
                        .optional()?;
                    let branch_exists: Option<i64> = tx
                        .query_row(
                            "SELECT 1 FROM branches WHERE id=?1",
                            params![branch_id],
                            |row| row.get(0),
                        )
                        .optional()?;
                    if user_exists.is_some() && branch_exists.is_some() {
                        tx.execute(
                            "INSERT OR IGNORE INTO user_branch_assignments(user_id,branch_id) VALUES(?1,?2)",
                            params![user_id, branch_id],
                        )?;
                    }
                }
                if !backup.users.is_empty() && crate::db::count_active_administrators_conn(tx)? == 0
                {
                    return Err(AppError::Conflict(
                        "El respaldo debe conservar al menos un Admin activo con users_manage"
                            .into(),
                    ));
                }
                // Una restauración legacy o un usuario omitido reciben la
                // sucursal principal solo si no tienen asignaciones propias.
                tx.execute(
                    "INSERT OR IGNORE INTO user_branch_assignments(user_id,branch_id)
                     SELECT u.id,'main' FROM users u
                     WHERE NOT EXISTS (
                         SELECT 1 FROM user_branch_assignments a WHERE a.user_id=u.id
                     )",
                    [],
                )?;
                for event in &backup.audit_events {
                    tx.execute(
                        "INSERT OR IGNORE INTO audit_events(id,actor_id,action,entity_type,entity_id,created_at)
                         VALUES(?1,?2,?3,?4,?5,?6)",
                        params![event.id, event.actor_id, event.action, event.entity_type,
                            event.entity_id, event.created_at.timestamp_millis()],
                    )?;
                }
                for receipt in &backup.operation_receipts {
                    tx.execute(
                        "INSERT OR IGNORE INTO operation_receipts(operation_key,request_body,response_body,created_at)
                         VALUES(?1,?2,?3,?4)",
                        params![receipt.operation_key, receipt.request_body,
                            receipt.response_body, receipt.created_at.timestamp_millis()],
                    )?;
                }
                tx.execute(
                    "INSERT OR REPLACE INTO settings(id,currency,locale,time_zone,utc_offset_minutes)
                     VALUES(1,?1,?2,?3,?4)",
                    params![backup.settings.currency, backup.settings.locale,
                        backup.settings.time_zone, backup.settings.utc_offset_minutes],
                )?;
                ensure_integrity(tx)?;
                record_audit_conn(tx, actor_id, "restore", "backup", "1")?;
                Ok(RestoreResult { restored: true })
            },
        )
    }

    pub fn backup(&self) -> AppResult<Backup> {
        backup_all(self.conn())
    }

    /// Exporta el alcance autorizado de una sesión. Las cuentas y sus hashes
    /// sólo pertenecen a una exportación Admin con `users_manage`; un Jefe con
    /// `backup_create` recibe datos comerciales sin ampliar el ámbito de
    /// usuarios. Los recibos pueden contener cuerpos de solicitud y se omiten
    /// junto con las cuentas en esa proyección.
    pub fn backup_for_actor(&self, actor_id: &str) -> AppResult<Backup> {
        let actor = self
            .find_user_by_id(actor_id)?
            .ok_or(AppError::Unauthorized)?;
        if !actor.active {
            return Err(AppError::Unauthorized);
        }
        let role =
            Role::parse(&actor.role).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
        let include_accounts =
            role == Role::Admin && actor.has_capability(Capability::UsersManage)?;
        let mut backup = backup_all(self.conn())?;
        if !include_accounts {
            backup.users.clear();
            backup.operation_receipts.clear();
        }
        Ok(backup)
    }
}

fn all_sale_details(conn: &Connection) -> AppResult<Vec<SaleDetail>> {
    list_sales_conn(conn)?
        .into_iter()
        .map(|sale| {
            Ok(SaleDetail {
                metadata: get_sale_metadata_conn(conn, &sale.id)?,
                sale,
            })
        })
        .collect()
}

fn all_customers(conn: &Connection) -> AppResult<Vec<Contact>> {
    let mut statement = conn.prepare(
        "SELECT id,branch_id,name,email,phone,active,revision,updated_at FROM customers ORDER BY name COLLATE NOCASE",
    )?;
    let customers = statement
        .query_map([], contact_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(customers)
}

fn backup_all(conn: &Connection) -> AppResult<Backup> {
    ensure_integrity(conn)?;
    let mut statement =
        conn.prepare("SELECT id,name,active,created_at FROM branches ORDER BY created_at,id")?;
    let branches = statement
        .query_map([], |row| {
            Ok(Branch {
                id: row.get(0)?,
                name: row.get(1)?,
                active: row.get::<_, i64>(2)? != 0,
                created_at: timestamp(row.get(3)?),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut statement = conn.prepare(
        "SELECT id,product_id,branch_id,quantity_delta,reason,created_at,deleted_at FROM stock_movements ORDER BY created_at,id",
    )?;
    let stock_movements = statement
        .query_map([], |row| {
            Ok(StockMovement {
                id: row.get(0)?,
                product_id: row.get(1)?,
                branch_id: row.get(2)?,
                quantity_delta: row.get(3)?,
                reason: row.get(4)?,
                created_at: timestamp(row.get(5)?),
                deleted_at: row.get::<_, Option<i64>>(6)?.map(timestamp),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut statement = conn.prepare(
        "SELECT id,product_id,branch_id,quantity,consumed_quantity,status,sale_id,created_at,updated_at
         FROM stock_reservations ORDER BY created_at,id",
    )?;
    let reservations = statement
        .query_map([], |row| {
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
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut statement = conn.prepare(
        "SELECT id,product_id,from_branch_id,to_branch_id,quantity,status,created_at,completed_at
         FROM stock_transfers ORDER BY created_at,id",
    )?;
    let transfers = statement
        .query_map([], |row| {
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
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut statement = conn.prepare(
        "SELECT reservation_id,sale_id,quantity FROM reservation_sale_consumptions
         ORDER BY reservation_id,sale_id",
    )?;
    let reservation_consumptions = statement
        .query_map([], |row| {
            Ok(ReservationConsumption {
                reservation_id: row.get(0)?,
                sale_id: row.get(1)?,
                quantity: row.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut statement = conn.prepare(
        "SELECT id,username,password_hash,role,active,created_at,permission_overrides FROM users ORDER BY created_at,id",
    )?;
    let mut users = statement
        .query_map([], |row| {
            Ok(BackupUser {
                id: row.get(0)?,
                username: row.get(1)?,
                password_hash: row.get(2)?,
                role: row.get(3)?,
                active: row.get::<_, i64>(4)? != 0,
                created_at: timestamp(row.get(5)?),
                branch_ids: Vec::new(),
                permission_overrides: row.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for user in &mut users {
        let mut statement = conn.prepare(
            "SELECT branch_id FROM user_branch_assignments WHERE user_id=?1 ORDER BY branch_id",
        )?;
        user.branch_ids = statement
            .query_map([&user.id], |row| row.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
    }

    let mut statement = conn.prepare(
        "SELECT id,actor_id,action,entity_type,entity_id,created_at FROM audit_events ORDER BY created_at,id",
    )?;
    let audit_events = statement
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

    let mut statement = conn.prepare(
        "SELECT operation_key,request_body,response_body,created_at FROM operation_receipts ORDER BY created_at,operation_key",
    )?;
    let operation_receipts = statement
        .query_map([], |row| {
            Ok(OperationReceipt {
                operation_key: row.get(0)?,
                request_body: row.get(1)?,
                response_body: row.get(2)?,
                created_at: timestamp(row.get(3)?),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let settings = conn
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
        .unwrap_or_default();
    Ok(Backup {
        format_version: crate::backup::BACKUP_FORMAT_VERSION,
        created_at: Utc::now(),
        products: list_all_products_conn(conn)?,
        sales: all_sale_details(conn)?,
        customers: all_customers(conn)?,
        settings,
        business_records: backup_business_records(conn)?,
        branches,
        stock_movements,
        reservations,
        transfers,
        reservation_consumptions,
        users,
        audit_events,
        operation_receipts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database_with_accounts() -> Database {
        let db = Database::in_memory().unwrap();
        db.conn()
            .execute_batch(
                "INSERT INTO users(id,username,password_hash,role,active,created_at,permission_overrides) VALUES
                 ('admin','admin','hash-admin','admin',1,1,NULL),
                 ('employee','employee','hash-employee','vendedor',1,1,NULL),
                 ('jefe','jefe','hash-jefe','jefe',1,1,NULL);
                 INSERT INTO branches(id,name,active,created_at) VALUES('branch-2','Secundaria',1,1);
                 INSERT INTO user_branch_assignments(user_id,branch_id) VALUES
                 ('admin','main'),('admin','branch-2'),
                 ('employee','main'),('employee','branch-2'),('jefe','main');
                 INSERT INTO sessions(token_hash,user_id,expires_at) VALUES
                 ('admin-session','admin',4102444800000),
                 ('employee-session','employee',4102444800000),
                 ('jefe-session','jefe',4102444800000);",
            )
            .unwrap();
        db
    }

    fn sorted_branch_ids(db: &Database, user_id: &str) -> Vec<String> {
        let mut ids = db.branch_ids_for_user(user_id).unwrap();
        ids.sort();
        ids
    }

    #[test]
    fn backup_projection_limits_accounts_and_hashes_to_admin() {
        let db = database_with_accounts();
        let admin = db.backup_for_actor("admin").unwrap();
        assert_eq!(admin.users.len(), 3);
        let admin_user = admin.users.iter().find(|user| user.id == "admin").unwrap();
        assert!(!admin_user.password_hash.is_empty());
        let mut admin_branch_ids = admin_user.branch_ids.clone();
        admin_branch_ids.sort();
        assert_eq!(
            admin_branch_ids,
            vec!["branch-2".to_owned(), "main".to_owned()]
        );

        let jefe = db.backup_for_actor("jefe").unwrap();
        assert!(jefe.users.is_empty());
        assert!(jefe.operation_receipts.is_empty());
        assert!(!serde_json::to_string(&jefe)
            .unwrap()
            .contains("password_hash"));
    }

    #[test]
    fn commercial_restore_preserves_accounts_branches_and_assignments() {
        let mut db = database_with_accounts();
        let mut backup = db.backup().unwrap();
        backup.users.clear();
        backup.branches.retain(|branch| branch.id == "main");
        db.restore_backup(backup, None, &serde_json::json!({}), "admin")
            .unwrap();

        assert_eq!(
            sorted_branch_ids(&db, "admin"),
            vec!["branch-2".to_owned(), "main".to_owned()]
        );
        assert_eq!(
            sorted_branch_ids(&db, "employee"),
            vec!["branch-2".to_owned(), "main".to_owned()]
        );
        assert!(db.find_user_by_id("jefe").unwrap().is_some());
        let branch_exists: i64 = db
            .conn()
            .query_row("SELECT 1 FROM branches WHERE id='branch-2'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(branch_exists, 1);
        let sessions: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(sessions, 3);
        let history: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM backup_history", [], |row| row.get(0))
            .unwrap();
        assert_eq!(history, 1);
    }

    #[test]
    fn user_import_preserves_only_the_actor_when_he_is_omitted() {
        let mut db = database_with_accounts();
        let mut backup = db.backup().unwrap();
        backup.branches.retain(|branch| branch.id == "main");
        backup.users = vec![BackupUser {
            id: "new-admin".into(),
            username: "new-admin".into(),
            password_hash: "hash-new-admin".into(),
            role: "admin".into(),
            active: true,
            created_at: Utc::now(),
            branch_ids: vec!["main".into()],
            permission_overrides: None,
        }];
        db.restore_backup(backup, None, &serde_json::json!({}), "admin")
            .unwrap();

        assert!(db.find_user_by_id("employee").unwrap().is_none());
        assert_eq!(
            sorted_branch_ids(&db, "admin"),
            vec!["branch-2".to_owned(), "main".to_owned()]
        );
        assert_eq!(sorted_branch_ids(&db, "new-admin"), vec!["main".to_owned()]);
        assert!(db.find_user_by_id("new-admin").unwrap().is_some());
        let actor_session: Option<i64> = db
            .conn()
            .query_row("SELECT 1 FROM sessions WHERE user_id='admin'", [], |row| {
                row.get(0)
            })
            .optional()
            .unwrap();
        assert!(actor_session.is_some());
        let other_sessions: i64 = db
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM sessions WHERE user_id<>'admin'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(other_sessions, 0);
    }

    #[test]
    fn user_import_rolls_back_when_it_removes_the_last_admin() {
        let mut db = database_with_accounts();
        let mut backup = db.backup().unwrap();
        backup.users = vec![BackupUser {
            id: "admin".into(),
            username: "admin".into(),
            password_hash: "hash-admin".into(),
            role: "jefe".into(),
            active: true,
            created_at: Utc::now(),
            branch_ids: vec!["main".into()],
            permission_overrides: None,
        }];
        let result = db.restore_backup(backup, None, &serde_json::json!({}), "admin");
        assert!(matches!(result, Err(AppError::Conflict(_))));
        assert!(db.find_user_by_id("admin").unwrap().unwrap().active);
        let sessions: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(sessions, 3);
        let history: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM backup_history", [], |row| row.get(0))
            .unwrap();
        assert_eq!(history, 0);
    }
}
