//! Módulos operativos nuevos con persistencia versionada y autorización granular.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde_json::{json, Map, Value};
use vxp_web_core::{
    business::BusinessRecord,
    extra::StockMovement,
    model::{subtotal_centavos, Capability, Product},
};

use crate::{
    auth::{random_token, require_capability, AuthUser},
    db::{db_revision, get_product_any_conn, list_all_products_conn, Database},
    error::{AppError, AppResult},
    extended::{record_audit_conn, write_operation},
};

const COLUMNS: &str = "module,id,branch_id,data,revision,created_at,updated_at,deleted_at";
const MAX_DATA_BYTES: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module {
    Cuadre,
    Contabilidad,
    Monedas,
    Precios,
    FichasCosto,
    Fiados,
    Licencia,
    Impresiones,
}

impl Module {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "cuadre" | "caja" => Some(Self::Cuadre),
            "contabilidad" | "contable" => Some(Self::Contabilidad),
            "monedas" | "tasas-cambio" | "tasas_de_cambio" => Some(Self::Monedas),
            "precios" | "historial-precios" | "historial_de_precios" => Some(Self::Precios),
            "fichas-costo" | "fichas_costo" | "costo" | "ipv" => Some(Self::FichasCosto),
            "fiados" | "fiado" | "cuentas-por-cobrar" => Some(Self::Fiados),
            "licencia" | "license" => Some(Self::Licencia),
            "impresiones" | "impresion" | "prints" => Some(Self::Impresiones),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cuadre => "cuadre",
            Self::Contabilidad => "contabilidad",
            Self::Monedas => "monedas",
            Self::Precios => "precios",
            Self::FichasCosto => "fichas-costo",
            Self::Fiados => "fiados",
            Self::Licencia => "licencia",
            Self::Impresiones => "impresiones",
        }
    }

    pub const fn read_capability(self) -> Capability {
        match self {
            Self::Cuadre => Capability::CashRead,
            Self::Contabilidad => Capability::AccountingRead,
            Self::Monedas => Capability::FxManage,
            Self::Precios => Capability::PriceHistoryRead,
            Self::FichasCosto => Capability::CostSheetsRead,
            Self::Fiados => Capability::CustomersRead,
            Self::Licencia => Capability::LicenseManage,
            Self::Impresiones => Capability::AuditRead,
        }
    }

    pub const fn write_capability(self) -> Capability {
        match self {
            Self::Cuadre => Capability::CashWrite,
            Self::Contabilidad => Capability::AccountingWrite,
            Self::Monedas => Capability::FxManage,
            // El historial se consulta con PriceHistoryRead; sólo quien puede
            // editar el catálogo puede registrar una nueva versión de precio.
            Self::Precios => Capability::ProductsWrite,
            Self::FichasCosto => Capability::CostSheetsWrite,
            Self::Fiados => Capability::CustomersWrite,
            Self::Licencia => Capability::LicenseManage,
            Self::Impresiones => Capability::AuditRead,
        }
    }

    /// El borrado definitivo de registros financieros/operativos queda
    /// reservado a la administración. La licencia tiene su permiso propio.
    pub const fn purge_capability(self) -> Capability {
        match self {
            Self::Licencia => Capability::LicenseDelete,
            _ => Capability::SettingsManage,
        }
    }

    pub fn authorize_read(self, user: &AuthUser) -> AppResult<()> {
        require_capability(user, self.read_capability())
    }

    pub fn authorize_write(self, user: &AuthUser) -> AppResult<()> {
        // La escritura no debe permitir modificar un registro que el usuario
        // tampoco puede consultar. Los overrides granulares no amplían la
        // matriz de la imagen al combinar permisos de forma accidental.
        self.authorize_read(user)?;
        require_capability(user, self.write_capability())
    }

    pub fn authorize_purge(self, user: &AuthUser) -> AppResult<()> {
        require_capability(user, self.purge_capability())
    }

    pub fn can_view_deleted(self, user: &AuthUser) -> bool {
        user.has_capability(self.write_capability()) || user.has_capability(self.purge_capability())
    }
}

fn timestamp(value: i64) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(value)
        .single()
        .unwrap_or_else(Utc::now)
}

fn record_from_row(row: &Row<'_>) -> rusqlite::Result<BusinessRecord> {
    let raw: String = row.get(3)?;
    let data = serde_json::from_str(&raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(BusinessRecord {
        module: row.get(0)?,
        id: row.get(1)?,
        branch_id: row.get(2)?,
        data,
        revision: u64::try_from(row.get::<_, i64>(4)?).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Integer,
                Box::new(error),
            )
        })?,
        created_at: timestamp(row.get(5)?),
        updated_at: timestamp(row.get(6)?),
        deleted_at: row.get::<_, Option<i64>>(7)?.map(timestamp),
    })
}

fn get_record_conn(
    conn: &Connection,
    module: Module,
    id: &str,
    branch: &str,
) -> AppResult<Option<BusinessRecord>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM business_records WHERE module=?1 AND id=?2 AND branch_id=?3"
    );
    Ok(conn
        .query_row(&sql, params![module.as_str(), id, branch], record_from_row)
        .optional()?)
}

fn insert_record(tx: &Transaction, record: &BusinessRecord) -> AppResult<()> {
    let data = serde_json::to_string(&record.data)
        .map_err(|_| AppError::Internal("No se pudo serializar el módulo".into()))?;
    tx.execute(
        "INSERT INTO business_records(module,id,branch_id,data,revision,created_at,updated_at,deleted_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            record.module,
            record.id,
            record.branch_id,
            data,
            db_revision(record.revision)?,
            record.created_at.timestamp_millis(),
            record.updated_at.timestamp_millis(),
            record.deleted_at.as_ref().map(|value| value.timestamp_millis())
        ],
    )?;
    Ok(())
}

fn update_record_row(tx: &Transaction, record: &BusinessRecord) -> AppResult<()> {
    let data = serde_json::to_string(&record.data)
        .map_err(|_| AppError::Internal("No se pudo serializar el módulo".into()))?;
    let changed = tx.execute(
        "UPDATE business_records SET data=?1,revision=?2,updated_at=?3,deleted_at=?4 WHERE module=?5 AND id=?6 AND branch_id=?7",
        params![
            data,
            db_revision(record.revision)?,
            record.updated_at.timestamp_millis(),
            record.deleted_at.as_ref().map(|value| value.timestamp_millis()),
            record.module,
            record.id,
            record.branch_id
        ],
    )?;
    if changed != 1 {
        return Err(AppError::Conflict("El registro ya no existe".into()));
    }
    Ok(())
}

fn object(data: &Value) -> AppResult<&Map<String, Value>> {
    data.as_object().ok_or_else(|| {
        AppError::Validation("El contenido del módulo debe ser un objeto JSON".into())
    })
}

fn required_string<'a>(data: &'a Map<String, Value>, key: &str) -> AppResult<&'a str> {
    data.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::Validation(format!("{key} es obligatorio")))
}

fn optional_string<'a>(data: &'a Map<String, Value>, key: &str) -> AppResult<Option<&'a str>> {
    match data.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(Some(value.trim())),
        _ => Err(AppError::Validation(format!("{key} debe ser una cadena"))),
    }
}

fn integer(data: &Map<String, Value>, key: &str, minimum: i64) -> AppResult<i64> {
    let value = data
        .get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| AppError::Validation(format!("{key} debe ser un entero")))?;
    if value < minimum {
        return Err(AppError::Validation(format!(
            "{key} debe ser mayor o igual a {minimum}"
        )));
    }
    Ok(value)
}

fn optional_integer(data: &Map<String, Value>, key: &str, minimum: i64) -> AppResult<Option<i64>> {
    match data.get(key) {
        None | Some(Value::Null) => Ok(None),
        _ => integer(data, key, minimum).map(Some),
    }
}

fn date(data: &Map<String, Value>, key: &str) -> AppResult<NaiveDate> {
    let value = required_string(data, key)?;
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("{key} debe tener formato YYYY-MM-DD")))
}

fn currency(data: &Map<String, Value>, key: &str) -> AppResult<String> {
    let value = required_string(data, key)?;
    if value.len() != 3 || !value.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return Err(AppError::Validation(format!(
            "{key} debe ser un código ISO de tres letras"
        )));
    }
    Ok(value.to_ascii_uppercase())
}

pub(crate) fn normalize_data(module: Module, data: Value) -> AppResult<Value> {
    if serde_json::to_string(&data)
        .map(|value| value.len())
        .unwrap_or(MAX_DATA_BYTES + 1)
        > MAX_DATA_BYTES
    {
        return Err(AppError::Validation(
            "El contenido del módulo supera 1 MiB".into(),
        ));
    }
    let mut object = object(&data)?.clone();
    match module {
        Module::Cuadre => {
            date(&object, "day")?;
            let _opening = integer(&object, "opening_cents", 0)?;
            let expected = integer(&object, "expected_cents", 0)?;
            let counted = integer(&object, "counted_cents", 0)?;
            let difference = counted
                .checked_sub(expected)
                .ok_or_else(|| AppError::Validation("La diferencia de cuadre desborda".into()))?;
            object.insert("difference_cents".into(), Value::from(difference));
            let status = optional_string(&object, "status")?.unwrap_or("open");
            if !matches!(status, "open" | "closed") {
                return Err(AppError::Validation("status debe ser open o closed".into()));
            }
            object.insert("status".into(), Value::String(status.into()));
        }
        Module::Contabilidad => {
            required_string(&object, "description")?;
            let standard = required_string(&object, "standard")?.to_ascii_uppercase();
            if !matches!(standard.as_str(), "NCIF" | "NIIF") {
                return Err(AppError::Validation("standard debe ser NCIF o NIIF".into()));
            }
            object.insert("standard".into(), Value::String(standard));
            if !object.contains_key("date") && !object.contains_key("entry_date") {
                return Err(AppError::Validation("date es obligatorio".into()));
            }
            if object.contains_key("date") {
                date(&object, "date")?;
            }
            if object.contains_key("entry_date") {
                date(&object, "entry_date")?;
            }
            let entries = object
                .get("entries")
                .and_then(Value::as_array)
                .ok_or_else(|| AppError::Validation("entries debe ser un array".into()))?;
            if entries.is_empty() {
                return Err(AppError::Validation("entries no puede estar vacío".into()));
            }
            let mut debit = 0_i128;
            let mut credit = 0_i128;
            for entry in entries {
                let entry = entry.as_object().ok_or_else(|| {
                    AppError::Validation("Cada asiento debe ser un objeto".into())
                })?;
                required_string(entry, "account")?;
                let line_debit = integer(entry, "debit_cents", 0)?;
                let line_credit = integer(entry, "credit_cents", 0)?;
                if (line_debit > 0 && line_credit > 0) || (line_debit == 0 && line_credit == 0) {
                    return Err(AppError::Validation(
                        "Cada línea debe tener un único lado positivo".into(),
                    ));
                }
                debit += i128::from(line_debit);
                credit += i128::from(line_credit);
            }
            if debit != credit || debit == 0 {
                return Err(AppError::Validation(
                    "Los asientos deben balancear débitos y créditos con importe positivo".into(),
                ));
            }
            object.insert("status".into(), Value::String("posted".into()));
        }
        Module::Monedas => {
            let base = currency(&object, "base")?;
            let quote = currency(&object, "quote")?;
            if base == quote {
                return Err(AppError::Validation(
                    "base y quote deben ser monedas distintas".into(),
                ));
            }
            integer(&object, "rate_millionths", 1)?;
            object.insert("base".into(), Value::String(base));
            object.insert("quote".into(), Value::String(quote));
            object.insert("active".into(), Value::Bool(true));
        }
        Module::Precios => {
            required_string(&object, "product_id")?;
            integer(&object, "price_cents", 0)?;
            let from = date(&object, "valid_from")?;
            if let Some(raw) = optional_string(&object, "valid_to")? {
                let to = NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| {
                    AppError::Validation("valid_to debe tener formato YYYY-MM-DD".into())
                })?;
                if to < from {
                    return Err(AppError::Validation(
                        "valid_to no puede ser anterior a valid_from".into(),
                    ));
                }
            }
            object.insert("active".into(), Value::Bool(true));
        }
        Module::FichasCosto => {
            required_string(&object, "product_id")?;
            let components = object
                .get("components")
                .and_then(Value::as_array)
                .ok_or_else(|| AppError::Validation("components debe ser un array".into()))?;
            let labor = optional_integer(&object, "labor_cents", 0)?.unwrap_or(0);
            let other = optional_integer(&object, "other_cents", 0)?.unwrap_or(0);
            optional_integer(&object, "ipv_cents", 0)?;
            let mut total = i128::from(labor) + i128::from(other);
            for component in components {
                let component = component.as_object().ok_or_else(|| {
                    AppError::Validation("Cada componente debe ser un objeto".into())
                })?;
                required_string(component, "name")?;
                let quantity = integer(component, "quantity_milesimas", 1)?;
                let cost = integer(component, "cost_unit_cents", 0)?;
                let subtotal = subtotal_centavos(cost, quantity).map_err(|_| {
                    AppError::Validation("El subtotal del componente desborda".into())
                })?;
                total += i128::from(subtotal);
            }
            let total = i64::try_from(total)
                .map_err(|_| AppError::Validation("El costo total desborda".into()))?;
            object.insert("total_cents".into(), Value::from(total));
        }
        Module::Fiados => {
            required_string(&object, "customer_id")?;
            let limit = integer(&object, "credit_limit_cents", 0)?;
            let balance = integer(&object, "balance_cents", 0)?;
            if balance > limit {
                return Err(AppError::Validation(
                    "El saldo del fiado supera el límite de crédito".into(),
                ));
            }
            if let Some(movements) = object.get("movements") {
                let movements = movements
                    .as_array()
                    .ok_or_else(|| AppError::Validation("movements debe ser un array".into()))?;
                for movement in movements {
                    let movement = movement.as_object().ok_or_else(|| {
                        AppError::Validation("Cada movimiento de fiado debe ser un objeto".into())
                    })?;
                    let kind = required_string(movement, "kind")?;
                    if !matches!(kind, "charge" | "payment") {
                        return Err(AppError::Validation(
                            "kind debe ser charge o payment".into(),
                        ));
                    }
                    integer(movement, "amount_cents", 1)?;
                    required_string(movement, "reason")?;
                    if let Some(day) = optional_string(movement, "date")? {
                        NaiveDate::parse_from_str(day, "%Y-%m-%d").map_err(|_| {
                            AppError::Validation("date debe tener formato YYYY-MM-DD".into())
                        })?;
                    }
                }
            }
        }
        Module::Impresiones => {
            required_string(&object, "document_type")?;
            required_string(&object, "document_id")?;
            required_string(&object, "content")?;
            let status = optional_string(&object, "status")?.unwrap_or("queued");
            if !matches!(status, "queued" | "printed" | "failed") {
                return Err(AppError::Validation("status de impresión no válido".into()));
            }
            object.insert("status".into(), Value::String(status.into()));
        }
        Module::Licencia => {
            required_string(&object, "device_id")?;
            let perpetual = object
                .get("perpetual")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if !perpetual {
                let days = integer(&object, "days", 1)?;
                if days > 3_650 {
                    return Err(AppError::Validation("days no puede superar 3650".into()));
                }
            } else if object.contains_key("days") {
                return Err(AppError::Validation(
                    "Una licencia perpetua no admite days".into(),
                ));
            }
            object.insert("perpetual".into(), Value::Bool(perpetual));
            let status = optional_string(&object, "status")?.unwrap_or("active");
            if !matches!(status, "active" | "revoked" | "expired") {
                return Err(AppError::Validation("Estado de licencia no válido".into()));
            }
            object.insert("status".into(), Value::String(status.into()));
            if let Some(day) = optional_string(&object, "expires_at")? {
                NaiveDate::parse_from_str(day, "%Y-%m-%d").map_err(|_| {
                    AppError::Validation("expires_at debe tener formato YYYY-MM-DD".into())
                })?;
            }
            if optional_string(&object, "code")?.is_none() {
                object.insert(
                    "code".into(),
                    Value::String(format!("VXP-{}", random_token())),
                );
            }
        }
    }
    Ok(Value::Object(object))
}

pub fn list_product_trash(db: &Database) -> AppResult<Vec<Product>> {
    let branch = db.active_branch();
    Ok(list_all_products_conn(db.conn())?
        .into_iter()
        .filter(|product| product.branch_id == branch && !product.active)
        .collect())
}

pub fn restore_product(
    db: &mut Database,
    id: &str,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<Product> {
    let branch = db.active_branch();
    let path = format!("/api/products/{id}/restore");
    write_operation(db, "POST", &path, raw_body, operation_key, |tx| {
        let mut product = get_product_any_conn(tx, id)?.ok_or(AppError::NotFound)?;
        if product.branch_id != branch {
            return Err(AppError::Forbidden);
        }
        product.check_revision(expected_revision)?;
        if product.active {
            return Err(AppError::Conflict("El producto ya está activo".into()));
        }
        product.active = true;
        product.touch();
        tx.execute(
            "UPDATE products SET active=1,revision=?2,updated_at=?3 WHERE id=?1 AND branch_id=?4",
            params![
                product.id,
                db_revision(product.revision)?,
                product.updated_at.timestamp_millis(),
                branch
            ],
        )?;
        record_audit_conn(tx, actor_id, "restore_product", "product", id)?;
        Ok(product)
    })
}

pub fn purge_product(
    db: &mut Database,
    id: &str,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<Value> {
    let branch = db.active_branch();
    let path = format!("/api/products/{id}/purge");
    write_operation(db, "DELETE", &path, raw_body, operation_key, |tx| {
        let product = get_product_any_conn(tx, id)?.ok_or(AppError::NotFound)?;
        if product.branch_id != branch {
            return Err(AppError::Forbidden);
        }
        product.check_revision(expected_revision)?;
        if product.active {
            return Err(AppError::Conflict(
                "Desactiva el producto antes de purgarlo".into(),
            ));
        }
        let references: i64 = tx.query_row(
            "SELECT
                EXISTS(SELECT 1 FROM sale_items WHERE product_id=?1) +
                EXISTS(SELECT 1 FROM stock_reservations WHERE product_id=?1) +
                EXISTS(SELECT 1 FROM stock_transfers WHERE product_id=?1)",
            params![id],
            |row| row.get(0),
        )?;
        if references > 0 {
            return Err(AppError::Conflict(
                "El producto tiene ventas, reservas o transferencias; se conserva para no romper su historial".into(),
            ));
        }
        let movements: i64 = tx.query_row(
            "SELECT COUNT(*) FROM stock_movements WHERE product_id=?1",
            params![id],
            |row| row.get(0),
        )?;
        if movements > 0 {
            return Err(AppError::Conflict(
                "Purga primero los movimientos de la papelera; no se borra su historial de stock"
                    .into(),
            ));
        }
        let changed = tx.execute(
            "DELETE FROM products WHERE id=?1 AND branch_id=?2 AND active=0",
            params![id, branch],
        )?;
        if changed != 1 {
            return Err(AppError::NotFound);
        }
        record_audit_conn(tx, actor_id, "purge_product", "product", id)?;
        Ok(json!({ "id": id, "purged": true }))
    })
}

fn movement_from_row(row: &Row<'_>) -> rusqlite::Result<StockMovement> {
    Ok(StockMovement {
        id: row.get(0)?,
        product_id: row.get(1)?,
        branch_id: row.get(2)?,
        quantity_delta: row.get(3)?,
        reason: row.get(4)?,
        created_at: timestamp(row.get(5)?),
        deleted_at: row.get::<_, Option<i64>>(6)?.map(timestamp),
    })
}

fn get_movement_conn(conn: &Connection, id: &str) -> AppResult<Option<StockMovement>> {
    Ok(conn
        .query_row(
            "SELECT id,product_id,branch_id,quantity_delta,reason,created_at,deleted_at FROM stock_movements WHERE id=?1",
            params![id],
            movement_from_row,
        )
        .optional()?)
}

pub fn get_movement(db: &Database, id: &str) -> AppResult<StockMovement> {
    let movement = get_movement_conn(db.conn(), id)?.ok_or(AppError::NotFound)?;
    if movement.branch_id != db.active_branch() {
        return Err(AppError::Forbidden);
    }
    Ok(movement)
}

pub fn list_movements(db: &Database, include_deleted: bool) -> AppResult<Vec<StockMovement>> {
    let branch = db.active_branch();
    let sql = if include_deleted {
        "SELECT id,product_id,branch_id,quantity_delta,reason,created_at,deleted_at FROM stock_movements WHERE branch_id=?1 ORDER BY created_at,id"
    } else {
        "SELECT id,product_id,branch_id,quantity_delta,reason,created_at,deleted_at FROM stock_movements WHERE branch_id=?1 AND deleted_at IS NULL ORDER BY created_at,id"
    };
    let mut statement = db.conn().prepare(sql)?;
    let movements = statement
        .query_map(params![branch], movement_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(movements)
}

pub fn set_movement_deleted(
    db: &mut Database,
    id: &str,
    deleted: bool,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<StockMovement> {
    let branch = db.active_branch();
    let (method, action) = if deleted {
        ("DELETE", "trash")
    } else {
        ("POST", "restore")
    };
    let path = if deleted {
        format!("/api/movements/{id}")
    } else {
        format!("/api/movements/{id}/restore")
    };
    write_operation(db, method, &path, raw_body, operation_key, |tx| {
        let mut movement = get_movement_conn(tx, id)?.ok_or(AppError::NotFound)?;
        if movement.branch_id != branch {
            return Err(AppError::Forbidden);
        }
        if movement.deleted_at.is_some() == deleted {
            return Err(AppError::Conflict(
                "El movimiento ya está en ese estado".into(),
            ));
        }
        movement.deleted_at = deleted.then(Utc::now);
        tx.execute(
            "UPDATE stock_movements SET deleted_at=?2 WHERE id=?1 AND branch_id=?3",
            params![
                movement.id,
                movement.deleted_at.map(|value| value.timestamp_millis()),
                branch
            ],
        )?;
        record_audit_conn(tx, actor_id, action, "stock_movement", id)?;
        Ok(movement)
    })
}

pub fn purge_movement(
    db: &mut Database,
    id: &str,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<Value> {
    let branch = db.active_branch();
    let path = format!("/api/movements/{id}/purge");
    write_operation(db, "DELETE", &path, raw_body, operation_key, |tx| {
        let movement = get_movement_conn(tx, id)?.ok_or(AppError::NotFound)?;
        if movement.branch_id != branch {
            return Err(AppError::Forbidden);
        }
        if movement.deleted_at.is_none() {
            return Err(AppError::Conflict(
                "El movimiento debe estar en la papelera".into(),
            ));
        }
        // No alterar el stock al purgar: sólo se permite cuando el producto ya
        // está fuera de operación y no tiene ventas, reservas o transferencias.
        // Así el borrado definitivo no crea un saldo sin trazabilidad.
        let product = get_product_any_conn(tx, &movement.product_id)?.ok_or(AppError::NotFound)?;
        if product.branch_id != branch || product.active {
            return Err(AppError::Conflict(
                "Desactiva el producto antes de purgar sus movimientos".into(),
            ));
        }
        let references: i64 = tx.query_row(
            "SELECT
                EXISTS(SELECT 1 FROM sale_items WHERE product_id=?1) +
                EXISTS(SELECT 1 FROM stock_reservations WHERE product_id=?1) +
                EXISTS(SELECT 1 FROM stock_transfers WHERE product_id=?1)",
            params![movement.product_id],
            |row| row.get(0),
        )?;
        if references > 0 {
            return Err(AppError::Conflict(
                "El producto tiene historial comercial; el movimiento se conserva".into(),
            ));
        }
        let changed = tx.execute(
            "DELETE FROM stock_movements WHERE id=?1 AND branch_id=?2",
            params![id, branch],
        )?;
        if changed != 1 {
            return Err(AppError::NotFound);
        }
        record_audit_conn(tx, actor_id, "purge_movement", "stock_movement", id)?;
        Ok(json!({ "id": id, "purged": true }))
    })
}

fn validate_references_conn(
    conn: &Connection,
    module: Module,
    data: &Value,
    branch: &str,
) -> AppResult<()> {
    let object = data
        .as_object()
        .ok_or_else(|| AppError::Validation("Datos no válidos".into()))?;
    match module {
        Module::Precios | Module::FichasCosto => {
            let product_id = required_string(object, "product_id")?;
            let product = get_product_any_conn(conn, product_id)?.ok_or(AppError::NotFound)?;
            if product.branch_id != branch {
                return Err(AppError::Forbidden);
            }
            if !product.active {
                return Err(AppError::Validation(
                    "El producto está en la papelera".into(),
                ));
            }
        }
        Module::Fiados => {
            let customer_id = required_string(object, "customer_id")?;
            let customer = conn
                .query_row(
                    "SELECT branch_id,active FROM customers WHERE id=?1",
                    params![customer_id],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
                )
                .optional()?;
            let Some((customer_branch, active)) = customer else {
                return Err(AppError::NotFound);
            };
            if customer_branch != branch {
                return Err(AppError::Forbidden);
            }
            if active != 1 {
                return Err(AppError::Validation("El cliente está inactivo".into()));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Convierte un importe entre monedas con la tasa guardada en millonésimas.
/// El redondeo es half-up y no pasa por punto flotante.
pub fn convert_cents(amount_cents: i64, rate_millionths: i64) -> AppResult<i64> {
    if rate_millionths <= 0 {
        return Err(AppError::Validation("La tasa debe ser positiva".into()));
    }
    let product = i128::from(amount_cents)
        .checked_mul(i128::from(rate_millionths))
        .ok_or_else(|| AppError::Validation("La conversión desborda".into()))?;
    let negative = product < 0;
    let magnitude = product.unsigned_abs();
    let divisor = 1_000_000_u128;
    let quotient = magnitude / divisor;
    let remainder = magnitude % divisor;
    let rounded = if remainder >= divisor - remainder {
        quotient
            .checked_add(1)
            .ok_or_else(|| AppError::Validation("La conversión desborda".into()))?
    } else {
        quotient
    };
    let signed = if negative {
        -(rounded as i128)
    } else {
        rounded as i128
    };
    i64::try_from(signed).map_err(|_| AppError::Validation("La conversión desborda".into()))
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Documento de impresión autocontenido. Todo el contenido externo se escapa.
pub fn render_print(record: &BusinessRecord) -> AppResult<String> {
    if record.module != Module::Impresiones.as_str() {
        return Err(AppError::Validation(
            "El registro no es una impresión".into(),
        ));
    }
    let data = object(&record.data)?;
    let title = required_string(data, "document_type")?;
    let content = required_string(data, "content")?;
    Ok(format!(
        "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\"><title>{}</title><style>body{{font-family:system-ui,sans-serif;max-width:52rem;margin:2rem auto;padding:0 1rem}}pre{{white-space:pre-wrap}}</style></head><body><h1>{}</h1><pre>{}</pre></body></html>",
        escape_html(title),
        escape_html(title),
        escape_html(content)
    ))
}

pub fn list_records(
    db: &Database,
    module: Module,
    include_deleted: bool,
) -> AppResult<Vec<BusinessRecord>> {
    let branch = db.active_branch();
    let sql = if include_deleted {
        format!("SELECT {COLUMNS} FROM business_records WHERE module=?1 AND branch_id=?2 ORDER BY created_at,id")
    } else {
        format!("SELECT {COLUMNS} FROM business_records WHERE module=?1 AND branch_id=?2 AND deleted_at IS NULL ORDER BY created_at,id")
    };
    let mut statement = db.conn().prepare(&sql)?;
    let records = statement
        .query_map(params![module.as_str(), branch], record_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(records)
}

pub fn get_record(db: &Database, module: Module, id: &str) -> AppResult<BusinessRecord> {
    get_record_conn(db.conn(), module, id, &db.active_branch())?.ok_or(AppError::NotFound)
}

pub fn create_record(
    db: &mut Database,
    module: Module,
    data: Value,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<BusinessRecord> {
    let data = normalize_data(module, data)?;
    let branch = db.active_branch();
    let path = format!("/api/business/{}", module.as_str());
    write_operation(db, "POST", &path, raw_body, operation_key, |tx| {
        validate_references_conn(tx, module, &data, &branch)?;
        let record = BusinessRecord::new(module.as_str().into(), branch, data);
        insert_record(tx, &record)?;
        record_audit_conn(tx, actor_id, "create_business", module.as_str(), &record.id)?;
        Ok(record)
    })
}

#[allow(clippy::too_many_arguments)]
pub fn update_record(
    db: &mut Database,
    module: Module,
    id: &str,
    data: Value,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<BusinessRecord> {
    let data = normalize_data(module, data)?;
    let branch = db.active_branch();
    let path = format!("/api/business/{}/{id}", module.as_str());
    write_operation(db, "PUT", &path, raw_body, operation_key, |tx| {
        validate_references_conn(tx, module, &data, &branch)?;
        let current = get_record_conn(tx, module, id, &branch)?.ok_or(AppError::NotFound)?;
        if current.deleted_at.is_some() {
            return Err(AppError::Conflict("El registro está en la papelera".into()));
        }
        if current.revision != expected_revision {
            return Err(AppError::Conflict(format!(
                "La revisión actual es {}; se esperaba {expected_revision}",
                current.revision
            )));
        }
        let mut updated = current;
        updated.data = data;
        updated.revision = updated.revision.saturating_add(1);
        updated.updated_at = Utc::now();
        update_record_row(tx, &updated)?;
        record_audit_conn(tx, actor_id, "update_business", module.as_str(), id)?;
        Ok(updated)
    })
}

pub fn soft_delete_record(
    db: &mut Database,
    module: Module,
    id: &str,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<BusinessRecord> {
    let branch = db.active_branch();
    let path = format!("/api/business/{}/{id}", module.as_str());
    write_operation(db, "DELETE", &path, raw_body, operation_key, |tx| {
        let current = get_record_conn(tx, module, id, &branch)?.ok_or(AppError::NotFound)?;
        if current.deleted_at.is_some() {
            return Err(AppError::Conflict(
                "El registro ya está en la papelera".into(),
            ));
        }
        if current.revision != expected_revision {
            return Err(AppError::Conflict(
                "La revisión del registro no coincide".into(),
            ));
        }
        let mut deleted = current;
        deleted.deleted_at = Some(Utc::now());
        deleted.revision = deleted.revision.saturating_add(1);
        deleted.updated_at = Utc::now();
        update_record_row(tx, &deleted)?;
        record_audit_conn(tx, actor_id, "trash_business", module.as_str(), id)?;
        Ok(deleted)
    })
}

pub fn restore_record(
    db: &mut Database,
    module: Module,
    id: &str,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<BusinessRecord> {
    let branch = db.active_branch();
    let path = format!("/api/business/{}/{id}/restore", module.as_str());
    write_operation(db, "POST", &path, raw_body, operation_key, |tx| {
        let current = get_record_conn(tx, module, id, &branch)?.ok_or(AppError::NotFound)?;
        if current.deleted_at.is_none() {
            return Err(AppError::Conflict(
                "El registro no está en la papelera".into(),
            ));
        }
        if current.revision != expected_revision {
            return Err(AppError::Conflict(
                "La revisión del registro no coincide".into(),
            ));
        }
        let mut restored = current;
        restored.deleted_at = None;
        restored.revision = restored.revision.saturating_add(1);
        restored.updated_at = Utc::now();
        update_record_row(tx, &restored)?;
        record_audit_conn(tx, actor_id, "restore_business", module.as_str(), id)?;
        Ok(restored)
    })
}

pub fn purge_record(
    db: &mut Database,
    module: Module,
    id: &str,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<Value> {
    let branch = db.active_branch();
    let path = format!("/api/business/{}/{id}", module.as_str());
    write_operation(db, "DELETE", &path, raw_body, operation_key, |tx| {
        let current = get_record_conn(tx, module, id, &branch)?.ok_or(AppError::NotFound)?;
        if module != Module::Licencia && current.deleted_at.is_none() {
            return Err(AppError::Conflict(
                "El registro debe estar en la papelera".into(),
            ));
        }
        if current.revision != expected_revision {
            return Err(AppError::Conflict(
                "La revisión del registro no coincide".into(),
            ));
        }
        let changed = tx.execute(
            "DELETE FROM business_records WHERE module=?1 AND id=?2 AND branch_id=?3",
            params![module.as_str(), id, branch],
        )?;
        if changed != 1 {
            return Err(AppError::NotFound);
        }
        record_audit_conn(tx, actor_id, "purge_business", module.as_str(), id)?;
        Ok(json!({ "id": id, "purged": true }))
    })
}

/// Registra un cargo o pago de fiado y recalcula el saldo sin confiar en
/// importes de saldo enviados por el cliente. La revisión optimista evita
/// sobrescribir otro movimiento.
#[allow(clippy::too_many_arguments)]
pub fn add_fiado_movement(
    db: &mut Database,
    id: &str,
    kind: &str,
    amount_cents: i64,
    reason: &str,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<BusinessRecord> {
    if !matches!(kind, "charge" | "payment") || amount_cents <= 0 {
        return Err(AppError::Validation("Movimiento de fiado no válido".into()));
    }
    let reason = reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(AppError::Validation(
            "El motivo debe tener entre 1 y 200 caracteres".into(),
        ));
    }
    let branch = db.active_branch();
    let path = format!("/api/business/fiados/{id}/movements");
    write_operation(db, "POST", &path, raw_body, operation_key, |tx| {
        let current =
            get_record_conn(tx, Module::Fiados, id, &branch)?.ok_or(AppError::NotFound)?;
        if current.deleted_at.is_some() {
            return Err(AppError::Conflict("El fiado está en la papelera".into()));
        }
        if current.revision != expected_revision {
            return Err(AppError::Conflict(
                "La revisión del fiado no coincide".into(),
            ));
        }
        let mut data = current.data.clone();
        let object = data
            .as_object_mut()
            .ok_or_else(|| AppError::Internal("Fiado dañado".into()))?;
        let limit = integer(object, "credit_limit_cents", 0)?;
        let balance = integer(object, "balance_cents", 0)?;
        let next = if kind == "charge" {
            balance.checked_add(amount_cents)
        } else {
            balance.checked_sub(amount_cents)
        }
        .ok_or_else(|| AppError::Validation("El saldo del fiado desborda".into()))?;
        if next < 0 || next > limit {
            return Err(AppError::Validation(
                "El movimiento supera el saldo o límite permitido".into(),
            ));
        }
        object.insert("balance_cents".into(), Value::from(next));
        let movement = json!({
            "id": uuid::Uuid::new_v4().to_string(),
            "kind": kind,
            "amount_cents": amount_cents,
            "reason": reason,
            "date": Utc::now().date_naive().format("%Y-%m-%d").to_string()
        });
        let movements = object
            .entry("movements")
            .or_insert_with(|| Value::Array(Vec::new()));
        movements
            .as_array_mut()
            .ok_or_else(|| AppError::Internal("Movimientos de fiado dañados".into()))?
            .push(movement);
        let normalized = normalize_data(Module::Fiados, data)?;
        let mut updated = current;
        updated.data = normalized;
        updated.revision = updated.revision.saturating_add(1);
        updated.updated_at = Utc::now();
        update_record_row(tx, &updated)?;
        record_audit_conn(tx, actor_id, "fiado_movement", "fiado", id)?;
        Ok(updated)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CashAction {
    Close,
    Reopen,
}

pub fn cash_action(
    db: &mut Database,
    id: &str,
    action: CashAction,
    expected_revision: u64,
    actor_id: &str,
    operation_key: Option<&str>,
    raw_body: &Value,
) -> AppResult<BusinessRecord> {
    let branch = db.active_branch();
    let path = format!(
        "/api/business/cuadre/{id}/{}",
        match action {
            CashAction::Close => "close",
            CashAction::Reopen => "reopen",
        }
    );
    write_operation(db, "POST", &path, raw_body, operation_key, |tx| {
        let current =
            get_record_conn(tx, Module::Cuadre, id, &branch)?.ok_or(AppError::NotFound)?;
        if current.deleted_at.is_some() {
            return Err(AppError::Conflict("El cuadre está en la papelera".into()));
        }
        if current.revision != expected_revision {
            return Err(AppError::Conflict(
                "La revisión del cuadre no coincide".into(),
            ));
        }
        let is_closed = current.data.get("status").and_then(Value::as_str) == Some("closed");
        if (action == CashAction::Close && is_closed)
            || (action == CashAction::Reopen && !is_closed)
        {
            return Err(AppError::Conflict(
                "El cuadre no está en el estado solicitado".into(),
            ));
        }
        let mut updated = current;
        let object = updated
            .data
            .as_object_mut()
            .ok_or_else(|| AppError::Internal("Cuadre dañado".into()))?;
        match action {
            CashAction::Close => {
                object.insert("status".into(), Value::String("closed".into()));
                object.insert("closed_at".into(), Value::String(Utc::now().to_rfc3339()));
            }
            CashAction::Reopen => {
                object.insert("status".into(), Value::String("open".into()));
                object.insert("reopened_at".into(), Value::String(Utc::now().to_rfc3339()));
            }
        }
        updated.revision = updated.revision.saturating_add(1);
        updated.updated_at = Utc::now();
        update_record_row(tx, &updated)?;
        record_audit_conn(tx, actor_id, "cash_action", "cuadre", id)?;
        Ok(updated)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounting_must_balance() {
        let data = json!({
            "date": "2026-12-18", "description": "Prueba", "standard": "NCIF",
            "entries": [
                {"account": "1000", "debit_cents": 100, "credit_cents": 0},
                {"account": "4000", "debit_cents": 0, "credit_cents": 100}
            ]
        });
        assert!(normalize_data(Module::Contabilidad, data).is_ok());
        let invalid = json!({
            "date": "2026-12-18", "description": "Prueba", "standard": "NIIF",
            "entries": [{"account": "1000", "debit_cents": 100, "credit_cents": 0}]
        });
        assert!(normalize_data(Module::Contabilidad, invalid).is_err());
    }

    #[test]
    fn cost_sheet_uses_milesimas_and_validates_pin_independent_data() {
        let data = json!({
            "product_id": "p1",
            "components": [{"name": "Café", "quantity_milesimas": 1250, "cost_unit_cents": 100}],
            "labor_cents": 50,
            "other_cents": 25
        });
        let normalized = normalize_data(Module::FichasCosto, data).unwrap();
        assert_eq!(normalized["total_cents"], 200);
    }
}
