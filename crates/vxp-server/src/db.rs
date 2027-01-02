use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{de::DeserializeOwned, Serialize};
use vxp_web_core::{
    extra::SaleOptions,
    model::{
        subtotal_centavos, Capability, CoreError, NewProduct, Permission, Product, Role, Sale,
        SaleLine, SaleLineInput,
    },
};

use crate::error::{AppError, AppResult};

pub struct Database {
    conn: Connection,
    // AppState serializa el acceso con un Mutex; el contexto pertenece a la
    // petición actual y no se comparte entre usuarios.
    active_branch_id: RefCell<String>,
}

impl Database {
    pub fn active_branch(&self) -> String {
        self.active_branch_id.borrow().clone()
    }

    pub fn set_active_branch(&self, branch_id: &str) {
        *self.active_branch_id.borrow_mut() = branch_id.to_owned();
    }

    fn ensure_active_branch(&self, branch_id: &str) -> AppResult<()> {
        if branch_id == self.active_branch() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    pub fn branch_ids_for_user(&self, user_id: &str) -> AppResult<Vec<String>> {
        branch_ids_for_user_conn(&self.conn, user_id)
    }

    pub fn active_branch_ids_for_user(&self, user_id: &str) -> AppResult<Vec<String>> {
        active_branch_ids_for_user_conn(&self.conn, user_id)
    }

    pub fn list_branches(&self) -> AppResult<Vec<vxp_web_core::extra::Branch>> {
        let mut statement = self
            .conn
            .prepare("SELECT id,name,active,created_at FROM branches ORDER BY created_at,id")?;
        let branches = statement
            .query_map([], |row| {
                Ok(vxp_web_core::extra::Branch {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    active: row.get::<_, i64>(2)? != 0,
                    created_at: timestamp_from_db(row.get(3)?),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(branches)
    }

    pub fn create_branch(&mut self, name: &str) -> AppResult<vxp_web_core::extra::Branch> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 120 {
            return Err(AppError::Validation(
                "El nombre de la sucursal debe tener entre 1 y 120 caracteres".into(),
            ));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = Utc::now();
        self.conn.execute(
            "INSERT INTO branches(id,name,active,created_at) VALUES(?1,?2,1,?3)",
            params![id, name, created_at.timestamp_millis()],
        )?;
        Ok(vxp_web_core::extra::Branch {
            id,
            name: name.to_owned(),
            active: true,
            created_at,
        })
    }

    pub fn set_user_branches(
        &mut self,
        actor_id: &str,
        user_id: &str,
        branch_ids: &[String],
    ) -> AppResult<()> {
        if branch_ids.is_empty() {
            return Err(AppError::Validation(
                "El usuario necesita al menos una sucursal".into(),
            ));
        }
        let tx = self
            .conn_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let actor = find_user_by_id_conn(&tx, actor_id)?.ok_or(AppError::Unauthorized)?;
        if !actor.active || !actor.has_capability(Capability::UsersManage)? {
            return Err(AppError::Forbidden);
        }
        let target = find_user_by_id_conn(&tx, user_id)?.ok_or(AppError::NotFound)?;
        let actor_role = Role::parse(&actor.role)
            .ok_or_else(|| AppError::Internal("Rol del actor desconocido".into()))?;
        let target_role = Role::parse(&target.role)
            .ok_or_else(|| AppError::Internal("Rol del usuario desconocido".into()))?;
        if target_role == Role::Admin && actor_role != Role::Admin {
            return Err(AppError::Forbidden);
        }
        if actor_role != Role::Admin {
            // Una asignación inactiva no confiere acceso ni permite una
            // llamada interna eludir el alcance activo del actuante.
            let actor_branches = active_branch_ids_for_user_conn(&tx, actor_id)?;
            let target_branches = active_branch_ids_for_user_conn(&tx, user_id)?;
            if actor_branches.is_empty()
                || target_branches.is_empty()
                || branch_ids
                    .iter()
                    .any(|branch_id| !actor_branches.contains(branch_id))
                || target_branches
                    .iter()
                    .any(|branch_id| !actor_branches.contains(branch_id))
            {
                return Err(AppError::Forbidden);
            }
        }
        for branch_id in branch_ids {
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM branches WHERE id=?1 AND active=1",
                    [branch_id],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(AppError::Validation(
                    "La sucursal no existe o está inactiva".into(),
                ));
            }
        }
        tx.execute(
            "DELETE FROM user_branch_assignments WHERE user_id=?1",
            params![user_id],
        )?;
        for branch_id in branch_ids {
            tx.execute(
                "INSERT INTO user_branch_assignments(user_id,branch_id) VALUES(?1,?2)",
                params![user_id, branch_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub role: String,
    pub active: bool,
    /// `None` hereda el rol; Some("[]") representa explícitamente ningún módulo.
    pub permission_overrides: Option<String>,
}

impl UserRecord {
    pub fn permissions(&self) -> AppResult<BTreeSet<Permission>> {
        let role =
            Role::parse(&self.role).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
        crate::auth::permissions_for(role, self.permission_overrides.as_deref())
    }

    pub fn capabilities(&self) -> AppResult<BTreeSet<Capability>> {
        let role =
            Role::parse(&self.role).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
        crate::auth::capabilities_for(role, self.permission_overrides.as_deref())
    }

    pub fn has_capability(&self, capability: Capability) -> AppResult<bool> {
        Ok(self.capabilities()?.contains(&capability))
    }
}

pub(crate) fn db_revision(value: u64) -> AppResult<i64> {
    i64::try_from(value).map_err(|_| AppError::from(CoreError::Overflow))
}

pub(crate) fn page_bound(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

pub(crate) fn page_total(value: i64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncChanges {
    pub products: Vec<Product>,
    pub sales: Vec<Sale>,
    pub server_time_ms: i64,
}

pub(crate) fn request_value<T: Serialize>(value: &T) -> AppResult<serde_json::Value> {
    serde_json::to_value(value).map_err(|error| {
        AppError::Internal(format!(
            "No se pudo preparar la operación idempotente: {error}"
        ))
    })
}

pub(crate) fn operation_request_value(
    method: &str,
    path: &str,
    body: &serde_json::Value,
) -> AppResult<serde_json::Value> {
    request_value(&serde_json::json!({
        "method": method,
        "path": path,
        "body": body,
    }))
}

fn canonical_product_raw_body(
    raw_body: &serde_json::Value,
    input: &NewProduct,
    expected_revision: Option<u64>,
) -> Option<serde_json::Value> {
    let object = raw_body.as_object()?;
    for required in [
        "sku",
        "name",
        "price_cents",
        "stock_on_hand_milesimas",
        "low_stock_threshold_milesimas",
    ] {
        if !object.contains_key(required) {
            return None;
        }
    }
    if expected_revision.is_some() && !object.contains_key("expected_revision") {
        return None;
    }

    let mut canonical = serde_json::Map::new();
    for (key, value) in object {
        if key.as_str() == "expected_revision" {
            match (expected_revision, value) {
                (Some(expected), _) => {
                    canonical.insert(key.clone(), serde_json::json!(expected));
                }
                (None, value) if value.is_null() => {
                    canonical.insert(key.clone(), serde_json::Value::Null);
                }
                _ => return None,
            }
            continue;
        }
        let typed_value = match key.as_str() {
            "sku" => serde_json::to_value(&input.sku).ok()?,
            "codigo_barras" => serde_json::to_value(&input.codigo_barras).ok()?,
            "name" => serde_json::to_value(&input.name).ok()?,
            "category" => serde_json::to_value(&input.category).ok()?,
            "price_cents" => serde_json::to_value(input.price_cents).ok()?,
            "standard_cost_cents" => serde_json::to_value(input.standard_cost_cents).ok()?,
            "stock_on_hand_milesimas" => serde_json::to_value(input.stock_on_hand).ok()?,
            "low_stock_threshold_milesimas" => {
                serde_json::to_value(input.low_stock_threshold).ok()?
            }
            _ => return None,
        };
        canonical.insert(key.clone(), typed_value);
    }
    Some(serde_json::Value::Object(canonical))
}

fn operation_request_with_raw(
    method: &str,
    path: &str,
    raw_body: &serde_json::Value,
    typed_body: serde_json::Value,
    canonical_raw_body: Option<serde_json::Value>,
) -> AppResult<serde_json::Value> {
    // Los recibos legacy guardaban la representación tipada. Si el JSON
    // recibido tiene campos adicionales, no debe reutilizar ese recibo.
    let legacy_body = match canonical_raw_body {
        Some(canonical) if raw_body == &canonical => typed_body,
        _ => raw_body.clone(),
    };
    request_value(&serde_json::json!({
        "method": method,
        "path": path,
        "body": legacy_body,
        "raw_body": raw_body,
    }))
}

pub(crate) fn operation_request<T: Serialize>(
    method: &str,
    path: &str,
    body: &T,
) -> AppResult<serde_json::Value> {
    let body = serde_json::to_value(body).map_err(|error| {
        AppError::Internal(format!(
            "No se pudo preparar la operación idempotente: {error}"
        ))
    })?;
    operation_request_value(method, path, &body)
}

/// Conserva el JSON recibido para que una clave idempotente no oculte
/// campos desconocidos o cambios de formato entre reintentos.
pub(crate) fn raw_operation_request(
    method: &str,
    path: &str,
    raw_body: &serde_json::Value,
) -> AppResult<serde_json::Value> {
    operation_request_value(method, path, raw_body)
}

fn idempotency_conflict() -> AppError {
    AppError::Conflict("Idempotency-Key ya se usó con otra solicitud".into())
}

const DEFAULT_RECEIPT_RETENTION_DAYS: i64 = 30;
const MAX_RECEIPT_RETENTION_DAYS: i64 = 3_650;

fn receipt_retention_days() -> i64 {
    std::env::var("VXP_RECEIPTS_RETENTION_DAYS")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(DEFAULT_RECEIPT_RETENTION_DAYS)
        .clamp(1, MAX_RECEIPT_RETENTION_DAYS)
}

fn receipt_cutoff_ms() -> i64 {
    let retention_ms = receipt_retention_days()
        .checked_mul(24 * 60 * 60 * 1_000)
        .unwrap_or(i64::MAX);
    Utc::now().timestamp_millis().saturating_sub(retention_ms)
}

/// Elimina solo recibos idempotentes antiguos; no borra productos, ventas,
/// clientes ni otros datos de negocio. La ventana reciente conserva la
/// idempotencia y los reintentos offline.
pub(crate) fn prune_operation_receipts(conn: &Connection) -> AppResult<usize> {
    Ok(conn.execute(
        "DELETE FROM operation_receipts WHERE created_at < ?1",
        params![receipt_cutoff_ms()],
    )?)
}

fn parse_operation_receipt<T: DeserializeOwned>(
    stored_request: Option<String>,
    response_body: Option<String>,
    request: &serde_json::Value,
    legacy: bool,
) -> AppResult<T> {
    // Un 204 legacy puede guardarse como cadena vacía; su respuesta es null.
    let response_body = if response_body.as_deref() == Some("")
        && request.get("method").and_then(|value| value.as_str()) == Some("DELETE")
    {
        Some("null".to_owned())
    } else {
        response_body
    };
    let (Some(stored_request), Some(response_body)) = (stored_request, response_body) else {
        // Sin la huella original no podemos demostrar que sea el mismo cuerpo.
        return Err(idempotency_conflict());
    };
    let stored_request: serde_json::Value =
        serde_json::from_str(&stored_request).map_err(|error| {
            AppError::Internal(format!("No se pudo leer la solicitud idempotente: {error}"))
        })?;
    let expected_request = if legacy {
        request
            .get("body")
            .ok_or_else(|| AppError::Internal("Recibo legacy sin cuerpo de solicitud".into()))?
    } else {
        request
    };
    if &stored_request != expected_request {
        return Err(idempotency_conflict());
    }
    serde_json::from_str(&response_body).map_err(|error| {
        AppError::Internal(format!("No se pudo leer la operación idempotente: {error}"))
    })
}

fn legacy_operation_key(key: &str) -> Option<(&str, &str, &str)> {
    let (user, rest) = key.split_once(':')?;
    if user.is_empty() {
        return None;
    }
    let (method, rest) = rest.split_once(':')?;
    if !matches!(method, "POST" | "PUT" | "DELETE") {
        return None;
    }
    let (path, raw_key) = rest.split_once(':')?;
    if !path.starts_with("/api/") || raw_key.is_empty() {
        return None;
    }
    Some((method, path, raw_key))
}

pub(crate) fn operation_receipt<T: DeserializeOwned>(
    conn: &Connection,
    operation_key: Option<&str>,
    request: &serde_json::Value,
) -> AppResult<Option<T>> {
    let Some(operation_key) = operation_key else {
        return Ok(None);
    };
    let receipt: Option<(Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT request_body, response_body FROM operation_receipts WHERE operation_key=?1",
            params![operation_key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((stored_request, response_body)) = receipt {
        return parse_operation_receipt(stored_request, response_body, request, false).map(Some);
    }

    // Las iteraciones anteriores incluían método y ruta en operation_key.
    // Buscamos ese formato sin reescribir la base y comparamos su cuerpo.
    let Some((user, raw_key)) = operation_key.split_once(':') else {
        return Ok(None);
    };
    let prefix = format!("{user}:");
    let prefix_len = prefix.chars().count() as i64;
    let mut statement = conn.prepare(
        "SELECT operation_key, request_body, response_body FROM operation_receipts
         WHERE substr(operation_key, 1, ?1) = ?2",
    )?;
    let rows = statement.query_map(params![prefix_len, prefix], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<String>>(2)?,
        ))
    })?;
    for row in rows {
        let (stored_key, stored_request, response_body) = row?;
        if stored_key == operation_key {
            continue;
        }
        let Some((method, path, legacy_key)) = legacy_operation_key(&stored_key) else {
            continue;
        };
        if legacy_key != raw_key {
            continue;
        }
        let expected_method = request.get("method").and_then(|value| value.as_str());
        let expected_path = request.get("path").and_then(|value| value.as_str());
        if expected_method != Some(method) || expected_path != Some(path) {
            return Err(idempotency_conflict());
        }
        return parse_operation_receipt(stored_request, response_body, request, true).map(Some);
    }
    Ok(None)
}

fn ensure_operation_receipt_columns(conn: &Connection) -> AppResult<()> {
    let columns = {
        let mut statement = conn.prepare("PRAGMA table_info(operation_receipts)")?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        columns
    };
    for column in ["request_body", "response_body"] {
        if !columns.iter().any(|name| name.as_str() == column) {
            conn.execute(
                &format!("ALTER TABLE operation_receipts ADD COLUMN {column} TEXT"),
                [],
            )?;
        }
    }
    Ok(())
}

pub(crate) fn store_operation_receipt<T: Serialize>(
    conn: &Connection,
    operation_key: Option<&str>,
    request: &serde_json::Value,
    value: &T,
) -> AppResult<()> {
    let Some(operation_key) = operation_key else {
        return Ok(());
    };
    let request_body = serde_json::to_string(request).map_err(|error| {
        AppError::Internal(format!(
            "No se pudo guardar la solicitud idempotente: {error}"
        ))
    })?;
    let response_body = serde_json::to_string(value).map_err(|error| {
        AppError::Internal(format!(
            "No se pudo guardar la operación idempotente: {error}"
        ))
    })?;
    conn.execute(
        "INSERT INTO operation_receipts
         (operation_key, request_body, response_body, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![
            operation_key,
            request_body,
            response_body,
            Utc::now().timestamp_millis()
        ],
    )?;
    // La poda forma parte de la misma transacción de la escritura.
    prune_operation_receipts(conn)?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub products: i64,
    pub low_stock: i64,
    pub sales_today: i64,
    pub revenue_today_cents: i64,
    pub inventory_value_cents: i64,
}

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)?;
        }
        // Sólo una base verdaderamente nueva recibe el Admin técnico de
        // fábrica. Una base legacy con datos no se expone con el PIN público.
        let is_new = path != Path::new(":memory:")
            && (!path.exists()
                || path
                    .metadata()
                    .map(|metadata| metadata.len() == 0)
                    .unwrap_or(false));
        let conn = if path == Path::new(":memory:") {
            Connection::open_in_memory()?
        } else {
            Connection::open(path)?
        };
        let mut database = Self {
            conn,
            active_branch_id: RefCell::new("main".into()),
        };
        database.initialize()?;
        if is_new {
            database.ensure_bootstrap_admin()?;
        }
        Ok(database)
    }

    pub fn in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        let mut database = Self {
            conn,
            active_branch_id: RefCell::new("main".into()),
        };
        database.initialize()?;
        Ok(database)
    }

    fn initialize(&mut self) -> AppResult<()> {
        let version = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
        if version > crate::migrations::SCHEMA_VERSION {
            return Err(AppError::Internal(format!(
                "La versión de esquema {version} es posterior a la soportada"
            )));
        }
        self.conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS users (
                 id TEXT PRIMARY KEY,
                 username TEXT NOT NULL UNIQUE,
                 password_hash TEXT NOT NULL,
                 role TEXT NOT NULL,
                 created_at INTEGER NOT NULL,
                 active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
                 permission_overrides TEXT
             );
             CREATE TABLE IF NOT EXISTS sessions (
                 token_hash TEXT PRIMARY KEY,
                 user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                 expires_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS products (
                 id TEXT PRIMARY KEY,
                 sku TEXT NOT NULL UNIQUE,
                 name TEXT NOT NULL,
                 category TEXT,
                 price_cents INTEGER NOT NULL,
                 stock_on_hand INTEGER NOT NULL,
                 stock_reserved INTEGER NOT NULL DEFAULT 0,
                 low_stock_threshold INTEGER NOT NULL,
                 active INTEGER NOT NULL DEFAULT 1,
                 revision INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS stock_movements (
                 id TEXT PRIMARY KEY,
                 product_id TEXT NOT NULL REFERENCES products(id),
                 quantity_delta INTEGER NOT NULL,
                 reason TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS sales (
                 id TEXT PRIMARY KEY,
                 total_cents INTEGER NOT NULL,
                 revision INTEGER NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS sale_items (
                 id TEXT PRIMARY KEY,
                 sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
                 product_id TEXT NOT NULL REFERENCES products(id),
                 quantity INTEGER NOT NULL,
                 unit_price_cents INTEGER NOT NULL,
                 line_total_cents INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS operation_receipts (
                 operation_key TEXT PRIMARY KEY,
                 request_body TEXT NOT NULL,
                 response_body TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_products_active ON products(active);
             CREATE INDEX IF NOT EXISTS idx_sales_created ON sales(created_at);
             CREATE INDEX IF NOT EXISTS idx_movements_product ON stock_movements(product_id);",
        )?;
        ensure_operation_receipt_columns(&self.conn)?;
        crate::migrations::ensure_user_active_column(&self.conn)?;
        crate::migrations::ensure_user_permission_overrides_column(&self.conn)?;
        crate::extended::initialize(&self.conn)?;
        crate::migrations::migrate(&mut self.conn)?;
        Ok(())
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn user_count(&self) -> AppResult<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?)
    }

    pub fn has_active_role(&self, role: Role) -> AppResult<bool> {
        let exists = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM users WHERE role=?1 AND active=1)",
            params![role.as_str()],
            |row| row.get::<_, i64>(0),
        )?;
        Ok(exists != 0)
    }

    /// Crea el superusuario técnico de una instalación nueva. El hash se
    /// genera al arrancar; el PIN de fábrica nunca se guarda en texto plano.
    pub(crate) fn ensure_bootstrap_admin(&mut self) -> AppResult<bool> {
        if self.user_count()? != 0 {
            return Ok(false);
        }
        let password_hash = crate::auth::hash_password(crate::auth::BOOTSTRAP_ADMIN_PIN)?;
        self.create_user(
            crate::auth::BOOTSTRAP_ADMIN_USERNAME,
            password_hash,
            "admin",
        )?;
        Ok(true)
    }

    pub fn create_user(
        &mut self,
        username: &str,
        password_hash: String,
        role: &str,
    ) -> AppResult<UserRecord> {
        self.create_user_with_permissions(username, password_hash, role, None)
    }

    pub fn create_user_with_permissions(
        &mut self,
        username: &str,
        password_hash: String,
        role: &str,
        permission_overrides: Option<&str>,
    ) -> AppResult<UserRecord> {
        self.create_user_with_permissions_inner(
            None,
            username,
            password_hash,
            role,
            permission_overrides,
        )
    }

    /// Crea un usuario y lo limita al ámbito activo del actuante. Admin conserva
    /// la asignación legacy `main`; un Jefe no puede dar acceso a otra sucursal.
    pub fn create_user_with_permissions_for_actor(
        &mut self,
        actor_id: &str,
        username: &str,
        password_hash: String,
        role: &str,
        permission_overrides: Option<&str>,
    ) -> AppResult<UserRecord> {
        self.create_user_with_permissions_inner(
            Some(actor_id),
            username,
            password_hash,
            role,
            permission_overrides,
        )
    }

    fn create_user_with_permissions_inner(
        &mut self,
        actor_id: Option<&str>,
        username: &str,
        password_hash: String,
        role: &str,
        permission_overrides: Option<&str>,
    ) -> AppResult<UserRecord> {
        let username = username.trim();
        if username.is_empty() || username.chars().count() > 64 {
            return Err(AppError::Validation(
                "El usuario debe tener entre 1 y 64 caracteres".into(),
            ));
        }
        let parsed_role =
            Role::parse(role).ok_or_else(|| AppError::Validation("Rol no válido".into()))?;
        // Validar también en la capa de persistencia: otros clientes pueden
        // llamar directamente a Database sin pasar por los handlers HTTP.
        crate::auth::permissions_for(parsed_role, permission_overrides)?;
        crate::auth::capabilities_for(parsed_role, permission_overrides)?;
        let mut stored_overrides = None;
        let tx = self
            .conn_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let branch_ids = if let Some(actor_id) = actor_id {
            // Las altas hechas por una sesión sólo admiten los ocho roles
            // canónicos; los roles legacy se conservan para bases existentes.
            if parsed_role.is_legacy() {
                return Err(AppError::Validation(
                    "Las altas nuevas solo admiten los ocho roles de la matriz".into(),
                ));
            }
            let actor = find_user_by_id_conn(&tx, actor_id)?.ok_or(AppError::Unauthorized)?;
            if !actor.active || !actor.has_capability(Capability::UsersManage)? {
                return Err(AppError::Forbidden);
            }
            let actor_role = Role::parse(&actor.role)
                .ok_or_else(|| AppError::Internal("Rol del actor desconocido".into()))?;
            crate::auth::ensure_override_delegation(actor_role, permission_overrides)?;
            let actor_capabilities = actor.capabilities()?;
            let capabilities = crate::auth::capabilities_for(parsed_role, permission_overrides)?;
            crate::auth::ensure_capability_delegation(
                actor_role,
                &actor_capabilities,
                &capabilities,
            )?;
            let branch_ids = if actor_role != Role::Admin {
                if parsed_role == Role::Admin {
                    return Err(AppError::Forbidden);
                }
                let scoped = active_branch_ids_for_user_conn(&tx, actor_id)?;
                if scoped.is_empty() {
                    return Err(AppError::Forbidden);
                }
                scoped
            } else {
                vec!["main".to_owned()]
            };
            if let Some(raw) = permission_overrides {
                // El alta siempre sanea los valores reservados heredados. Una
                // concesión explícita de Admin a otra cuenta Admin se conserva;
                // en cualquier cuenta no-Admin se retiran esos valores.
                stored_overrides = Some(crate::auth::normalize_override_for_storage(
                    raw,
                    parsed_role == Role::Admin && actor_role == Role::Admin,
                )?);
            }
            branch_ids
        } else {
            // Las llamadas internas también deben aplicar la misma política de
            // almacenamiento; no basta con sanear dentro del bloque actor-aware.
            if let Some(raw) = permission_overrides {
                stored_overrides = Some(crate::auth::normalize_override_for_storage(
                    raw,
                    parsed_role == Role::Admin,
                )?);
            }
            vec!["main".to_owned()]
        };
        for branch_id in &branch_ids {
            let exists: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM branches WHERE id=?1 AND active=1",
                    [branch_id],
                    |row| row.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(AppError::Validation(
                    "La sucursal no existe o está inactiva".into(),
                ));
            }
        }
        let user = UserRecord {
            id: uuid::Uuid::new_v4().to_string(),
            username: username.to_owned(),
            password_hash,
            role: parsed_role.as_str().to_owned(),
            active: true,
            permission_overrides: stored_overrides,
        };
        tx.execute(
            "INSERT INTO users (id, username, password_hash, role, created_at, active, permission_overrides) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![user.id, user.username, user.password_hash, user.role, Utc::now().timestamp_millis(), 1, user.permission_overrides],
        )?;
        for branch_id in &branch_ids {
            tx.execute(
                "INSERT INTO user_branch_assignments(user_id,branch_id) VALUES(?1,?2)",
                params![user.id, branch_id],
            )?;
        }
        tx.commit()?;
        Ok(user)
    }

    pub fn find_user_by_username(&self, username: &str) -> AppResult<Option<UserRecord>> {
        self.conn
            .query_row(
                "SELECT id, username, password_hash, role, active, permission_overrides FROM users WHERE username = ?1",
                params![username],
                user_from_row,
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn find_user_by_id(&self, id: &str) -> AppResult<Option<UserRecord>> {
        find_user_by_id_conn(&self.conn, id)
    }

    pub fn list_users(&self) -> AppResult<Vec<UserRecord>> {
        let mut statement = self.conn.prepare(
            "SELECT id, username, password_hash, role, active, permission_overrides FROM users ORDER BY username",
        )?;
        let users = statement
            .query_map([], user_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(users)
    }

    pub fn list_users_page(
        &self,
        limit: usize,
        offset: usize,
    ) -> AppResult<(Vec<UserRecord>, usize)> {
        let total = self
            .conn
            .query_row("SELECT COUNT(*) FROM users", [], |row| row.get::<_, i64>(0))?;
        let mut statement = self.conn.prepare(
            "SELECT id, username, password_hash, role, active, permission_overrides FROM users
             ORDER BY username LIMIT ?1 OFFSET ?2",
        )?;
        let users = statement
            .query_map(
                params![page_bound(limit), page_bound(offset)],
                user_from_row,
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((users, page_total(total)))
    }

    /// Lista los usuarios gestionables por un actuante. Admin ve la instalación
    /// completa; un Jefe sólo recibe empleados cuyo ámbito activo está contenido
    /// en el suyo. Las demás cuentas Admin permanecen como metadatos de protección,
    /// pero la cuenta técnica bootstrap `admin` se omite para actores no Admin y
    /// la actualización las rechaza para cualquier actor que no sea Admin.
    pub fn list_users_for_actor(&self, actor_id: &str) -> AppResult<Vec<UserRecord>> {
        let actor = find_user_by_id_conn(&self.conn, actor_id)?.ok_or(AppError::Unauthorized)?;
        if !actor.active || !actor.has_capability(Capability::UsersManage)? {
            return Err(AppError::Forbidden);
        }
        let actor_role = Role::parse(&actor.role)
            .ok_or_else(|| AppError::Internal("Rol del actor desconocido".into()))?;
        if actor_role == Role::Admin {
            return self.list_users();
        }
        if active_branch_ids_for_user_conn(&self.conn, actor_id)?.is_empty() {
            return Ok(Vec::new());
        }
        let mut visible = Vec::new();
        for user in self.list_users()? {
            // La cuenta técnica de fábrica permanece oculta para los actores
            // comerciales. Un Admin conserva la instalación completa para su
            // gestión; las demás cuentas Admin no cambian de visibilidad.
            if user.username == crate::auth::BOOTSTRAP_ADMIN_USERNAME {
                continue;
            }
            let role = Role::parse(&user.role)
                .ok_or_else(|| AppError::Internal("Rol del usuario desconocido".into()))?;
            if role == Role::Admin
                || user_scope_contains_actor_conn(&self.conn, actor_id, &user.id)?
            {
                visible.push(user);
            }
        }
        Ok(visible)
    }

    pub fn list_users_page_for_actor(
        &self,
        actor_id: &str,
        limit: usize,
        offset: usize,
    ) -> AppResult<(Vec<UserRecord>, usize)> {
        let users = self.list_users_for_actor(actor_id)?;
        let total = users.len();
        let items = users.into_iter().skip(offset).take(limit).collect();
        Ok((items, total))
    }

    /// Actualiza rol, estado o contraseña en una sola transacción. La
    /// comprobación se repite aquí para cerrar carreras entre dos administradores.
    pub fn update_user(
        &mut self,
        actor_id: &str,
        id: &str,
        role: Option<&str>,
        active: Option<bool>,
        password_hash: Option<String>,
    ) -> AppResult<UserRecord> {
        self.update_user_with_permissions(actor_id, id, role, active, password_hash, None)
    }

    /// `permission_overrides`: `None` conserva el valor actual, `Some(None)`
    /// vuelve a heredar el rol y `Some(Some(json))` guarda un override.
    pub fn update_user_with_permissions(
        &mut self,
        actor_id: &str,
        id: &str,
        role: Option<&str>,
        active: Option<bool>,
        password_hash: Option<String>,
        permission_overrides: Option<Option<&str>>,
    ) -> AppResult<UserRecord> {
        if role.is_none()
            && active.is_none()
            && password_hash.is_none()
            && permission_overrides.is_none()
        {
            return Err(AppError::Validation(
                "Indica rol, active, password o permisos para actualizar".into(),
            ));
        }
        let tx = self
            .conn_mut()
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let actor = find_user_by_id_conn(&tx, actor_id)?.ok_or(AppError::Unauthorized)?;
        if !actor.active || !actor.has_capability(Capability::UsersManage)? {
            return Err(AppError::Forbidden);
        }
        let target = find_user_by_id_conn(&tx, id)?.ok_or(AppError::NotFound)?;
        let parsed_role = Role::parse(role.unwrap_or(&target.role))
            .ok_or_else(|| AppError::Validation("Rol no válido".into()))?;
        let actor_role = Role::parse(&actor.role)
            .ok_or_else(|| AppError::Internal("Rol del actor desconocido".into()))?;
        let target_role = Role::parse(&target.role)
            .ok_or_else(|| AppError::Internal("Rol del usuario desconocido".into()))?;
        if parsed_role.is_legacy() && parsed_role != target_role {
            return Err(AppError::Validation(
                "Solo los ocho roles de la matriz pueden asignarse".into(),
            ));
        }
        let previous_capabilities = target.capabilities()?;
        // Jefe administra el negocio y sus empleados, pero no las cuentas
        // técnicas Admin del desarrollador ni puede crear nuevas cuentas Admin.
        if actor_role != Role::Admin && (target_role == Role::Admin || parsed_role == Role::Admin) {
            return Err(AppError::Forbidden);
        }
        if actor_role != Role::Admin && !user_scope_contains_actor_conn(&tx, actor_id, id)? {
            return Err(AppError::Forbidden);
        }
        // Guardamos siempre el código canónico persistido por `Role::parse`.
        let new_role = parsed_role.as_str();
        let explicit_override = match permission_overrides {
            Some(Some(raw)) => Some(raw),
            _ => None,
        };
        let new_overrides = match permission_overrides {
            Some(Some(raw)) => {
                crate::auth::permissions_for(parsed_role, Some(raw))?;
                crate::auth::capabilities_for(parsed_role, Some(raw))?;
                // Sólo una lista nueva se rechaza si un no-Admin escribe
                // explícitamente una capacidad reservada. Un override legacy
                // conservado se sanea abajo en lugar de bloquear la cuenta.
                crate::auth::ensure_override_delegation(actor_role, Some(raw))?;
                Some(raw.to_owned())
            }
            Some(None) => None,
            None => target.permission_overrides.clone(),
        };
        let new_overrides = match new_overrides {
            Some(raw) if parsed_role != Role::Admin => {
                Some(crate::auth::normalize_override_for_storage(&raw, false)?)
            }
            Some(raw) if parsed_role == Role::Admin && target_role != Role::Admin => {
                // Al promocionar una cuenta legacy sin un override nuevo, no
                // permitimos que administration o un valor reservado latente
                // reaparezca como capacidad Admin. Un Admin puede entregar un
                // override nuevo para concederlas expresamente.
                Some(crate::auth::normalize_override_for_storage(
                    &raw,
                    explicit_override.is_some(),
                )?)
            }
            other => other,
        };
        let new_capabilities =
            crate::auth::capabilities_for(parsed_role, new_overrides.as_deref())?;
        // Sólo las capacidades que el destino gana son objeto de delegación.
        // Así se puede actualizar el PIN o sanear un override heredado sin
        // exigir al actuante poseer capacidades que el target ya tenía.
        let gained_capabilities = new_capabilities
            .difference(&previous_capabilities)
            .copied()
            .collect::<BTreeSet<_>>();
        let actor_capabilities = actor.capabilities()?;
        crate::auth::ensure_capability_delegation(
            actor_role,
            &actor_capabilities,
            &gained_capabilities,
        )?;
        let new_active = active.unwrap_or(target.active);
        if target.id == actor_id && !new_active {
            return Err(AppError::Conflict(
                "No puedes desactivar tu propio usuario".into(),
            ));
        }
        let removes_administrator = target_role == Role::Admin
            && target.active
            && target.has_capability(Capability::UsersManage)?
            && (parsed_role != Role::Admin
                || !new_active
                || !new_capabilities.contains(&Capability::UsersManage));
        if removes_administrator {
            let remaining_active_administrators = count_active_administrators_conn(&tx)? - 1;
            if remaining_active_administrators == 0 {
                return Err(AppError::Conflict(
                    "Debe quedar al menos un administrador activo".into(),
                ));
            }
        }
        let password_changed = password_hash.is_some();
        if let Some(password_hash) = password_hash {
            tx.execute(
                "UPDATE users SET password_hash=?1 WHERE id=?2",
                params![password_hash, id],
            )?;
        }
        tx.execute(
            "UPDATE users SET role=?1, active=?2, permission_overrides=?3 WHERE id=?4",
            params![new_role, new_active, new_overrides, id],
        )?;
        if !new_active || password_changed {
            tx.execute("DELETE FROM sessions WHERE user_id=?1", params![id])?;
        }
        crate::extended::record_audit_conn(&tx, actor_id, "update_user", "user", id)?;
        let updated = find_user_by_id_conn(&tx, id)?.ok_or_else(|| {
            AppError::Internal("El usuario actualizado no está disponible".into())
        })?;
        tx.commit()?;
        Ok(updated)
    }

    pub fn list_products(&self) -> AppResult<Vec<Product>> {
        let branch = self.active_branch();
        Ok(list_products_conn(&self.conn)?
            .into_iter()
            .filter(|product| product.branch_id == branch)
            .collect())
    }

    pub fn list_products_page(
        &self,
        limit: usize,
        offset: usize,
    ) -> AppResult<(Vec<Product>, usize)> {
        let branch = self.active_branch();
        let total = self.conn.query_row(
            "SELECT COUNT(*) FROM products WHERE active=1 AND branch_id=?1",
            params![branch],
            |row| row.get::<_, i64>(0),
        )?;
        let mut statement = self.conn.prepare(
            "SELECT id, branch_id, sku, name, category, price_cents, standard_cost_cents, stock_on_hand, stock_reserved,
             low_stock_threshold, active, revision, updated_at, codigo_barras FROM products
             WHERE active=1 AND branch_id=?3 ORDER BY name COLLATE NOCASE LIMIT ?1 OFFSET ?2",
        )?;
        let products = statement
            .query_map(
                params![page_bound(limit), page_bound(offset), branch],
                product_from_row,
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok((products, page_total(total)))
    }

    pub fn get_product(&self, id: &str) -> AppResult<Option<Product>> {
        let product = get_product_conn(&self.conn, id)?;
        if let Some(product) = &product {
            self.ensure_active_branch(&product.branch_id)?;
        }
        Ok(product)
    }

    pub fn create_product(
        &mut self,
        input: NewProduct,
        operation_key: Option<&str>,
    ) -> AppResult<Product> {
        self.create_product_inner(input, operation_key, None)
    }

    pub fn create_product_with_raw_body(
        &mut self,
        input: NewProduct,
        operation_key: Option<&str>,
        raw_body: &serde_json::Value,
    ) -> AppResult<Product> {
        self.create_product_inner(input, operation_key, Some(raw_body))
    }

    fn create_product_inner(
        &mut self,
        input: NewProduct,
        operation_key: Option<&str>,
        raw_body: Option<&serde_json::Value>,
    ) -> AppResult<Product> {
        let request = match raw_body {
            Some(body) => {
                let typed_body = request_value(&input)?;
                let canonical_raw_body = canonical_product_raw_body(body, &input, None);
                operation_request_with_raw(
                    "POST",
                    "/api/products",
                    body,
                    typed_body,
                    canonical_raw_body,
                )?
            }
            None => operation_request("POST", "/api/products", &input)?,
        };
        let active_branch = self.active_branch();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(product) = operation_receipt(&tx, operation_key, &request)? {
            return Ok(product);
        }
        let mut product = Product::new(input)?;
        product.branch_id = active_branch;
        tx.execute(
            "INSERT INTO products
             (id,branch_id,sku,name,category,price_cents,standard_cost_cents,stock_on_hand,stock_reserved,
              low_stock_threshold,active,revision,updated_at,codigo_barras)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![
                product.id,
                product.branch_id,
                product.sku,
                product.name,
                product.category,
                product.price_cents,
                product.standard_cost_cents,
                product.stock_on_hand,
                product.stock_reserved,
                product.low_stock_threshold,
                if product.active { 1 } else { 0 },
                db_revision(product.revision)?,
                product.updated_at.timestamp_millis(),
                product.codigo_barras,
            ],
        )?;
        store_operation_receipt(&tx, operation_key, &request, &product)?;
        tx.commit()?;
        Ok(product)
    }

    pub fn update_product(
        &mut self,
        id: &str,
        input: NewProduct,
        expected_revision: u64,
        operation_key: Option<&str>,
    ) -> AppResult<Product> {
        self.update_product_inner(id, input, expected_revision, operation_key, None)
    }

    pub fn update_product_with_raw_body(
        &mut self,
        id: &str,
        input: NewProduct,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: &serde_json::Value,
    ) -> AppResult<Product> {
        self.update_product_inner(id, input, expected_revision, operation_key, Some(raw_body))
    }

    fn update_product_inner(
        &mut self,
        id: &str,
        input: NewProduct,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: Option<&serde_json::Value>,
    ) -> AppResult<Product> {
        let request = match raw_body {
            Some(body) => {
                let typed_body = request_value(&(&input, expected_revision))?;
                let canonical_raw_body =
                    canonical_product_raw_body(body, &input, Some(expected_revision));
                operation_request_with_raw(
                    "PUT",
                    &format!("/api/products/{id}"),
                    body,
                    typed_body,
                    canonical_raw_body,
                )?
            }
            None => operation_request(
                "PUT",
                &format!("/api/products/{id}"),
                &(&input, expected_revision),
            )?,
        };
        let active_branch = self.active_branch();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(product) = operation_receipt(&tx, operation_key, &request)? {
            return Ok(product);
        }
        let mut product = get_product_conn(&tx, id)?.ok_or(AppError::NotFound)?;
        if product.branch_id != active_branch {
            return Err(AppError::Forbidden);
        }
        product.check_revision(expected_revision)?;
        product.update_details(input)?;
        tx.execute(
            "UPDATE products SET sku=?2, name=?3, category=?4, price_cents=?5,
             standard_cost_cents=?6, low_stock_threshold=?7, revision=?8, updated_at=?9, codigo_barras=?12
             WHERE id=?1 AND branch_id=?10 AND revision=?11",
            params![
                product.id,
                product.sku,
                product.name,
                product.category,
                product.price_cents,
                product.standard_cost_cents,
                product.low_stock_threshold,
                db_revision(product.revision)?,
                product.updated_at.timestamp_millis(),
                active_branch,
                db_revision(expected_revision)?,
                product.codigo_barras,
            ],
        )?;
        store_operation_receipt(&tx, operation_key, &request, &product)?;
        tx.commit()?;
        Ok(product)
    }

    pub fn delete_product(
        &mut self,
        id: &str,
        expected_revision: u64,
        operation_key: Option<&str>,
    ) -> AppResult<bool> {
        let request =
            operation_request("DELETE", &format!("/api/products/{id}"), &expected_revision)?;
        let active_branch = self.active_branch();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if operation_receipt::<serde_json::Value>(&tx, operation_key, &request)?.is_some() {
            tx.commit()?;
            return Ok(false);
        }
        let mut product = get_product_conn(&tx, id)?.ok_or(AppError::NotFound)?;
        if product.branch_id != active_branch {
            return Err(AppError::Forbidden);
        }
        product.check_revision(expected_revision)?;
        product.active = false;
        product.touch();
        tx.execute(
            "UPDATE products SET active=0, revision=?2, updated_at=?3 WHERE id=?1",
            params![
                product.id,
                db_revision(product.revision)?,
                product.updated_at.timestamp_millis()
            ],
        )?;
        store_operation_receipt(&tx, operation_key, &request, &serde_json::Value::Null)?;
        tx.commit()?;
        Ok(true)
    }

    pub fn adjust_stock(
        &mut self,
        id: &str,
        delta: i64,
        reason: &str,
        expected_revision: u64,
        operation_key: Option<&str>,
    ) -> AppResult<Product> {
        self.adjust_stock_inner(id, delta, reason, expected_revision, operation_key, None)
    }

    pub fn adjust_stock_with_raw_body(
        &mut self,
        id: &str,
        delta: i64,
        reason: &str,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: &serde_json::Value,
    ) -> AppResult<Product> {
        self.adjust_stock_inner(
            id,
            delta,
            reason,
            expected_revision,
            operation_key,
            Some(raw_body),
        )
    }

    fn adjust_stock_inner(
        &mut self,
        id: &str,
        delta: i64,
        reason: &str,
        expected_revision: u64,
        operation_key: Option<&str>,
        raw_body: Option<&serde_json::Value>,
    ) -> AppResult<Product> {
        let normalized_reason = reason.trim();
        if normalized_reason.is_empty() {
            return Err(AppError::Validation(
                "El motivo del movimiento de stock es obligatorio".into(),
            ));
        }
        let request = match raw_body {
            Some(body) => {
                let typed_body = request_value(&(&delta, reason, expected_revision))?;
                let canonical_raw_body = Some(request_value(&serde_json::json!({
                    "delta": delta,
                    "reason": reason,
                    "expected_revision": expected_revision,
                }))?);
                operation_request_with_raw(
                    "POST",
                    &format!("/api/products/{id}/stock"),
                    body,
                    typed_body,
                    canonical_raw_body,
                )?
            }
            None => operation_request(
                "POST",
                &format!("/api/products/{id}/stock"),
                &(&delta, reason, expected_revision),
            )?,
        };
        let active_branch = self.active_branch();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(product) = operation_receipt(&tx, operation_key, &request)? {
            return Ok(product);
        }
        let mut product = get_product_conn(&tx, id)?.ok_or(AppError::NotFound)?;
        if product.branch_id != active_branch {
            return Err(AppError::Forbidden);
        }
        product.check_revision(expected_revision)?;
        product.apply_stock_delta(delta)?;
        tx.execute(
            "UPDATE products SET stock_on_hand=?2, revision=?3, updated_at=?4 WHERE id=?1",
            params![
                product.id,
                product.stock_on_hand,
                db_revision(product.revision)?,
                product.updated_at.timestamp_millis()
            ],
        )?;
        tx.execute(
            "INSERT INTO stock_movements(id,product_id,branch_id,quantity_delta,reason,created_at)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                uuid::Uuid::new_v4().to_string(),
                product.id,
                product.branch_id,
                delta,
                normalized_reason,
                Utc::now().timestamp_millis(),
            ],
        )?;
        store_operation_receipt(&tx, operation_key, &request, &product)?;
        tx.commit()?;
        Ok(product)
    }

    pub fn create_sale(
        &mut self,
        lines: Vec<SaleLineInput>,
        operation_key: Option<&str>,
    ) -> AppResult<Sale> {
        self.create_sale_inner(lines, SaleOptions::default(), operation_key, None)
    }

    pub fn create_sale_with_raw_body(
        &mut self,
        lines: Vec<SaleLineInput>,
        operation_key: Option<&str>,
        raw_body: &serde_json::Value,
    ) -> AppResult<Sale> {
        self.create_sale_inner(lines, SaleOptions::default(), operation_key, Some(raw_body))
    }

    pub fn create_sale_with_options(
        &mut self,
        lines: Vec<SaleLineInput>,
        options: SaleOptions,
        operation_key: Option<&str>,
    ) -> AppResult<Sale> {
        self.create_sale_inner(lines, options, operation_key, None)
    }

    pub fn create_sale_with_options_and_raw_body(
        &mut self,
        lines: Vec<SaleLineInput>,
        options: SaleOptions,
        operation_key: Option<&str>,
        raw_body: &serde_json::Value,
    ) -> AppResult<Sale> {
        self.create_sale_inner(lines, options, operation_key, Some(raw_body))
    }

    fn create_sale_inner(
        &mut self,
        lines: Vec<SaleLineInput>,
        options: SaleOptions,
        operation_key: Option<&str>,
        raw_body: Option<&serde_json::Value>,
    ) -> AppResult<Sale> {
        let options_body = serde_json::json!({
            "lines": lines.clone(),
            "customer_id": options.customer_id.clone(),
            "payment_method": options.payment_method.clone(),
            "notes": options.notes.clone(),
            "discount_cents": options.discount_cents,
            "tax_cents": options.tax_cents,
            "discount_basis_points": options.discount_basis_points,
            "tax_basis_points": options.tax_basis_points,
        });
        let request = match raw_body {
            Some(body) => {
                let typed_body = if options == SaleOptions::default() {
                    request_value(&lines)?
                } else {
                    request_value(&options_body)?
                };
                let canonical_raw_body = (options == SaleOptions::default())
                    .then(|| request_value(&serde_json::json!({ "lines": lines.clone() })))
                    .transpose()?;
                operation_request_with_raw(
                    "POST",
                    "/api/sales",
                    body,
                    typed_body,
                    canonical_raw_body,
                )?
            }
            None if options == SaleOptions::default() => {
                operation_request("POST", "/api/sales", &lines)?
            }
            None => operation_request("POST", "/api/sales", &options_body)?,
        };
        if options.discount_cents < 0
            || options.tax_cents < 0
            || !(0..=10_000).contains(&options.discount_basis_points)
            || !(0..=10_000).contains(&options.tax_basis_points)
        {
            return Err(AppError::Validation(
                "Descuento, impuesto o porcentaje no válido".into(),
            ));
        }
        let active_branch = self.active_branch();
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(sale) = operation_receipt(&tx, operation_key, &request)? {
            return Ok(sale);
        }

        let customer_name = if let Some(customer_id) = options.customer_id.as_deref() {
            let customer = tx
                .query_row(
                    "SELECT name,active,branch_id FROM customers WHERE id=?1",
                    params![customer_id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, i64>(1)?,
                            row.get::<_, String>(2)?,
                        ))
                    },
                )
                .optional()?
                .ok_or_else(|| {
                    AppError::Validation("El cliente no existe o está inactivo".into())
                })?;
            if customer.2 != active_branch {
                return Err(AppError::Forbidden);
            }
            if customer.1 != 1 {
                return Err(AppError::Validation(
                    "El cliente no existe o está inactivo".into(),
                ));
            }
            Some(customer.0)
        } else {
            None
        };

        // El precio del cliente se descarta antes de validar y calcular. Así
        // un request manipulado no puede alterar el importe de la venta.
        let mut authoritative_lines = lines.clone();
        for line in &mut authoritative_lines {
            line.unit_price_cents = 0;
        }
        let mut sale = Sale::new(authoritative_lines)?;
        sale.branch_id = active_branch.clone();
        let mut products = BTreeMap::<String, Product>::new();
        let mut subtotal_cents = 0i64;
        for line in &mut sale.lines {
            if !products.contains_key(&line.product_id) {
                let product =
                    get_product_any_conn(&tx, &line.product_id)?.ok_or(AppError::NotFound)?;
                if product.branch_id != active_branch {
                    return Err(AppError::Forbidden);
                }
                if !product.active {
                    return Err(AppError::Validation("El producto está inactivo".into()));
                }
                products.insert(line.product_id.clone(), product);
            }
            let product = products.get(&line.product_id).ok_or(AppError::NotFound)?;
            line.unit_price_cents = product.price_cents;
            line.product_name = Some(product.name.clone());
            line.product_sku = Some(product.sku.clone());
            line.product_codigo_barras = product.codigo_barras.clone();
            line.line_total_cents = subtotal_centavos(product.price_cents, line.quantity)
                .map_err(|_| CoreError::Overflow)?;
            subtotal_cents = subtotal_cents
                .checked_add(line.line_total_cents)
                .ok_or(CoreError::Overflow)?;
        }
        sale.total_cents = subtotal_cents;

        let percentage_amount = |subtotal: i64, basis_points: i64| -> AppResult<i64> {
            subtotal
                .checked_mul(basis_points)
                .ok_or(CoreError::Overflow)?
                .checked_div(10_000)
                .ok_or_else(|| AppError::from(CoreError::Overflow))
        };
        let discount_cents = if options.discount_basis_points != 0 {
            percentage_amount(subtotal_cents, options.discount_basis_points)?
        } else {
            options.discount_cents
        };
        let tax_cents = if options.tax_basis_points != 0 {
            percentage_amount(subtotal_cents, options.tax_basis_points)?
        } else {
            options.tax_cents
        };
        sale.total_cents = subtotal_cents
            .checked_add(tax_cents)
            .and_then(|total| total.checked_sub(discount_cents))
            .ok_or(CoreError::Overflow)?;
        if sale.total_cents < 0 {
            return Err(AppError::Validation(
                "El descuento no puede superar el total de la venta".into(),
            ));
        }

        let mut quantities = BTreeMap::<String, i64>::new();
        for line in &sale.lines {
            let quantity = quantities.entry(line.product_id.clone()).or_default();
            *quantity = quantity
                .checked_add(line.quantity)
                .ok_or(CoreError::Overflow)?;
        }
        tx.execute(
            "INSERT INTO sales(id,branch_id,total_cents,revision,created_at) VALUES(?1,?2,?3,?4,?5)",
            params![
                sale.id,
                sale.branch_id,
                sale.total_cents,
                db_revision(sale.revision)?,
                sale.created_at.timestamp_millis()
            ],
        )?;

        for (product_id, quantity) in quantities {
            let product = products.get(&product_id).ok_or(AppError::NotFound)?;
            let mut product = product.clone();
            crate::inventory::consume_reservations_for_sale(&tx, &mut product, quantity, &sale.id)?;
            if quantity > product.available_stock() {
                return Err(AppError::Validation(format!(
                    "Existentes insuficientes para {}",
                    product.name
                )));
            }
            product.apply_stock_delta(-quantity)?;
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
                    uuid::Uuid::new_v4().to_string(),
                    product.id,
                    product.branch_id,
                    -quantity,
                    format!("Venta {}", sale.id),
                    sale.created_at.timestamp_millis(),
                ],
            )?;
        }

        for line in &sale.lines {
            tx.execute(
                "INSERT INTO sale_items
                 (id,sale_id,product_id,product_name,product_sku,quantity,unit_price_cents,line_total_cents,product_codigo_barras)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![
                    line.id,
                    sale.id,
                    line.product_id,
                    line.product_name,
                    line.product_sku,
                    line.quantity,
                    line.unit_price_cents,
                    line.line_total_cents,
                    line.product_codigo_barras,
                ],
            )?;
        }
        tx.execute(
            "INSERT INTO sale_metadata
             (sale_id,status,customer_id,customer_name,payment_method,notes,discount_cents,tax_cents,revision,updated_at,cancelled_at,cancellation_reason)
             VALUES(?1,'completed',?2,?3,?4,?5,?6,?7,1,?8,NULL,NULL)",
            params![
                sale.id,
                options.customer_id,
                customer_name,
                options.payment_method,
                options.notes,
                discount_cents,
                tax_cents,
                sale.created_at.timestamp_millis(),
            ],
        )?;
        store_operation_receipt(&tx, operation_key, &request, &sale)?;
        tx.commit()?;
        Ok(sale)
    }

    pub fn list_sales(&self) -> AppResult<Vec<Sale>> {
        let branch = self.active_branch();
        Ok(list_sales_conn(&self.conn)?
            .into_iter()
            .filter(|sale| sale.branch_id == branch)
            .collect())
    }

    pub fn list_sales_page(&self, limit: usize, offset: usize) -> AppResult<(Vec<Sale>, usize)> {
        let branch = self.active_branch();
        let total = self.conn.query_row(
            "SELECT COUNT(*) FROM sales WHERE branch_id=?1",
            params![branch],
            |row| row.get::<_, i64>(0),
        )?;
        let ids = {
            let mut statement = self.conn.prepare(
                "SELECT id FROM sales WHERE branch_id=?3 ORDER BY created_at DESC LIMIT ?1 OFFSET ?2",
            )?;
            let ids = statement
                .query_map(
                    params![page_bound(limit), page_bound(offset), branch],
                    |row| row.get::<_, String>(0),
                )?
                .collect::<Result<Vec<_>, _>>()?;
            ids
        };
        let sales = ids
            .iter()
            .map(|id| get_sale_conn(&self.conn, id))
            .collect::<AppResult<Vec<_>>>()?;
        Ok((sales, page_total(total)))
    }

    pub fn summary(&self) -> AppResult<Summary> {
        let products: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM products WHERE active=1 AND branch_id=?1",
            params![self.active_branch()],
            |row| row.get(0),
        )?;
        let low_stock: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM products
             WHERE active=1 AND branch_id=?1 AND (stock_on_hand-stock_reserved) <= low_stock_threshold",
            params![self.active_branch()],
            |row| row.get(0),
        )?;
        let utc_offset_minutes: i64 = self
            .conn
            .query_row(
                "SELECT utc_offset_minutes FROM settings WHERE id=1",
                [],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let local_now = Utc::now() + chrono::Duration::minutes(utc_offset_minutes.clamp(-840, 840));
        let start_of_today = local_now
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .ok_or_else(|| AppError::Internal("No se pudo calcular el inicio del día".into()))?
            .and_utc()
            .timestamp_millis()
            - utc_offset_minutes.clamp(-840, 840) * 60_000;
        let end_of_today = start_of_today
            .checked_add(86_400_000)
            .ok_or_else(|| AppError::Internal("No se pudo calcular el fin del día".into()))?;
        let mut sales_today = 0i64;
        let mut revenue_today_cents = 0i64;
        {
            let mut statement = self.conn.prepare(
                "SELECT s.total_cents FROM sales s
                 LEFT JOIN sale_metadata m ON m.sale_id=s.id
                 WHERE s.created_at >= ?1 AND s.created_at < ?2
                 AND s.branch_id=?3
                 AND COALESCE(m.status,'completed') <> 'cancelled'",
            )?;
            let rows = statement.query_map(
                params![start_of_today, end_of_today, self.active_branch()],
                |row| row.get::<_, i64>(0),
            )?;
            for total in rows {
                sales_today = sales_today.checked_add(1).ok_or(CoreError::Overflow)?;
                revenue_today_cents = revenue_today_cents
                    .checked_add(total?)
                    .ok_or(CoreError::Overflow)?;
            }
        }
        let mut inventory_value_cents = 0i64;
        {
            let mut statement = self.conn.prepare(
                "SELECT price_cents, stock_on_hand FROM products WHERE active=1 AND branch_id=?1",
            )?;
            let rows = statement.query_map(params![self.active_branch()], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
            })?;
            for value in rows {
                let (price, stock) = value?;
                let line_value =
                    subtotal_centavos(price, stock).map_err(|_| CoreError::Overflow)?;
                inventory_value_cents = inventory_value_cents
                    .checked_add(line_value)
                    .ok_or(CoreError::Overflow)?;
            }
        }
        Ok(Summary {
            products,
            low_stock,
            sales_today,
            revenue_today_cents,
            inventory_value_cents,
        })
    }

    pub fn low_stock_products(&self) -> AppResult<Vec<Product>> {
        Ok(self
            .list_products()?
            .into_iter()
            .filter(Product::is_low_stock)
            .collect())
    }

    pub fn sync_changes(&self, since_ms: i64) -> AppResult<SyncChanges> {
        let products = self
            .list_products()?
            .into_iter()
            .filter(|product| product.updated_at.timestamp_millis() > since_ms)
            .collect();
        let sales = self
            .list_sales()?
            .into_iter()
            .filter(|sale| sale.created_at.timestamp_millis() > since_ms)
            .collect();
        Ok(SyncChanges {
            products,
            sales,
            server_time_ms: Utc::now().timestamp_millis(),
        })
    }
}

fn user_from_row(row: &Row<'_>) -> rusqlite::Result<UserRecord> {
    Ok(UserRecord {
        id: row.get(0)?,
        username: row.get(1)?,
        password_hash: row.get(2)?,
        role: row.get(3)?,
        active: row.get::<_, i64>(4)? != 0,
        permission_overrides: row.get(5)?,
    })
}

fn branch_ids_for_user_conn(conn: &Connection, user_id: &str) -> AppResult<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT branch_id FROM user_branch_assignments WHERE user_id=?1 ORDER BY branch_id",
    )?;
    let branch_ids = statement
        .query_map([user_id], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    Ok(branch_ids)
}

fn active_branch_ids_for_user_conn(conn: &Connection, user_id: &str) -> AppResult<Vec<String>> {
    let mut statement = conn.prepare(
        "SELECT a.branch_id FROM user_branch_assignments a
         JOIN branches b ON b.id=a.branch_id
         WHERE a.user_id=?1 AND b.active=1 ORDER BY a.branch_id",
    )?;
    let branch_ids = statement
        .query_map([user_id], |row| row.get(0))?
        .collect::<Result<Vec<String>, _>>()?;
    Ok(branch_ids)
}

/// Un usuario sólo es gestionable por un no-Admin si todas sus sucursales
/// activas están dentro del ámbito activo del actuante. Así una sucursal
/// compartida no se convierte en una puerta para modificar datos externos.
fn user_scope_contains_actor_conn(
    conn: &Connection,
    actor_id: &str,
    target_id: &str,
) -> AppResult<bool> {
    let actor_branches = active_branch_ids_for_user_conn(conn, actor_id)?;
    let target_branches = active_branch_ids_for_user_conn(conn, target_id)?;
    Ok(!actor_branches.is_empty()
        && !target_branches.is_empty()
        && target_branches
            .iter()
            .all(|branch_id| actor_branches.contains(branch_id)))
}

fn find_user_by_id_conn(conn: &Connection, id: &str) -> AppResult<Option<UserRecord>> {
    conn.query_row(
        "SELECT id, username, password_hash, role, active, permission_overrides FROM users WHERE id=?1",
        params![id],
        user_from_row,
    )
    .optional()
    .map_err(AppError::from)
}

pub(crate) fn count_active_administrators_conn(conn: &Connection) -> AppResult<i64> {
    let mut statement = conn.prepare(
        "SELECT id, username, password_hash, role, active, permission_overrides FROM users WHERE active=1",
    )?;
    let users = statement
        .query_map([], user_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    let mut count = 0_i64;
    for user in users {
        let role =
            Role::parse(&user.role).ok_or_else(|| AppError::Internal("Rol desconocido".into()))?;
        // Jefe y los empleados delegados con users_manage no sustituyen a la
        // cuenta técnica Admin del desarrollador.
        if role == Role::Admin && user.has_capability(Capability::UsersManage)? {
            count += 1;
        }
    }
    Ok(count)
}

pub(crate) fn product_from_row(row: &Row<'_>) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        branch_id: row.get(1)?,
        sku: row.get(2)?,
        name: row.get(3)?,
        category: row.get(4)?,
        price_cents: row.get(5)?,
        standard_cost_cents: row.get(6)?,
        stock_on_hand: row.get(7)?,
        stock_reserved: row.get(8)?,
        low_stock_threshold: row.get(9)?,
        active: row.get::<_, i64>(10)? != 0,
        revision: row.get::<_, i64>(11)? as u64,
        updated_at: timestamp_from_db(row.get(12)?),
        codigo_barras: row.get(13)?,
    })
}

pub(crate) fn get_product_conn(conn: &Connection, id: &str) -> AppResult<Option<Product>> {
    conn.query_row(
        "SELECT id, branch_id, sku, name, category, price_cents, standard_cost_cents, stock_on_hand, stock_reserved,
         low_stock_threshold, active, revision, updated_at, codigo_barras FROM products WHERE id=?1 AND active=1",
        params![id],
        product_from_row,
    )
    .optional()
    .map_err(AppError::from)
}

pub(crate) fn get_product_any_conn(conn: &Connection, id: &str) -> AppResult<Option<Product>> {
    conn.query_row(
        "SELECT id, branch_id, sku, name, category, price_cents, standard_cost_cents, stock_on_hand, stock_reserved,
         low_stock_threshold, active, revision, updated_at, codigo_barras FROM products WHERE id=?1",
        params![id],
        product_from_row,
    )
    .optional()
    .map_err(AppError::from)
}

fn list_products_conn(conn: &Connection) -> AppResult<Vec<Product>> {
    list_products_where(conn, true)
}

pub(crate) fn list_all_products_conn(conn: &Connection) -> AppResult<Vec<Product>> {
    list_products_where(conn, false)
}

fn list_products_where(conn: &Connection, active_only: bool) -> AppResult<Vec<Product>> {
    let sql = if active_only {
        "SELECT id, branch_id, sku, name, category, price_cents, standard_cost_cents, stock_on_hand, stock_reserved,
         low_stock_threshold, active, revision, updated_at, codigo_barras FROM products
         WHERE active=1 ORDER BY name COLLATE NOCASE"
    } else {
        "SELECT id, branch_id, sku, name, category, price_cents, standard_cost_cents, stock_on_hand, stock_reserved,
         low_stock_threshold, active, revision, updated_at, codigo_barras FROM products
         ORDER BY name COLLATE NOCASE"
    };
    let mut statement = conn.prepare(sql)?;
    let products = statement
        .query_map([], product_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(products)
}

pub(crate) fn list_sales_conn(conn: &Connection) -> AppResult<Vec<Sale>> {
    let ids = {
        let mut statement = conn.prepare("SELECT id FROM sales ORDER BY created_at DESC")?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ids
    };
    ids.iter().map(|id| get_sale_conn(conn, id)).collect()
}

pub(crate) fn get_sale_conn(conn: &Connection, id: &str) -> AppResult<Sale> {
    let (branch_id, total_cents, revision, created_at): (String, i64, i64, i64) = conn.query_row(
        "SELECT branch_id,total_cents,revision,created_at FROM sales WHERE id=?1",
        params![id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    let mut statement = conn.prepare(
        "SELECT id,product_id,product_name,product_sku,quantity,unit_price_cents,line_total_cents,product_codigo_barras
         FROM sale_items WHERE sale_id=?1 ORDER BY rowid",
    )?;
    let lines = statement
        .query_map(params![id], |row| {
            Ok(SaleLine {
                id: row.get(0)?,
                product_id: row.get(1)?,
                product_name: row.get(2)?,
                product_sku: row.get(3)?,
                quantity: row.get(4)?,
                unit_price_cents: row.get(5)?,
                line_total_cents: row.get(6)?,
                product_codigo_barras: row.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Sale {
        id: id.to_owned(),
        branch_id,
        lines,
        total_cents,
        revision: revision as u64,
        created_at: timestamp_from_db(created_at),
    })
}

fn timestamp_from_db(value: i64) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(value)
        .single()
        .unwrap_or_else(Utc::now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::hash_password;

    fn q(unidades: i64) -> i64 {
        unidades.checked_mul(1_000).unwrap()
    }

    fn input(sku: &str, stock: i64) -> NewProduct {
        // `stock` ya está expresado en milésimas de unidad.
        NewProduct {
            sku: sku.into(),
            codigo_barras: None,
            name: format!("Producto {sku}"),
            category: Some("Prueba".into()),
            price_cents: 1_000,
            standard_cost_cents: 0,
            stock_on_hand: stock,
            low_stock_threshold: q(2),
        }
    }

    #[test]
    fn fresh_database_uses_versioned_strict_schema() {
        let db = Database::in_memory().unwrap();
        let version = db
            .conn()
            .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
            .unwrap();
        assert_eq!(version, crate::migrations::SCHEMA_VERSION);
        let sql = db
            .conn()
            .query_row(
                "SELECT sql FROM sqlite_master WHERE type='table' AND name='products'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap();
        assert!(sql.contains("STRICT"));
        assert!(sql.contains("price_cents >= 0"));
    }

    #[test]
    fn legacy_rows_survive_migration_and_checks_reject_invalid_roles() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE users (
                 id TEXT PRIMARY KEY, username TEXT NOT NULL UNIQUE,
                 password_hash TEXT NOT NULL, role TEXT NOT NULL, created_at INTEGER NOT NULL
             );
             CREATE TABLE products (
                 id TEXT PRIMARY KEY, sku TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
                 category TEXT, price_cents INTEGER NOT NULL, stock_on_hand INTEGER NOT NULL,
                 stock_reserved INTEGER NOT NULL DEFAULT 0, low_stock_threshold INTEGER NOT NULL,
                 active INTEGER NOT NULL DEFAULT 1, revision INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             INSERT INTO users VALUES('legacy-user','admin','hash','admin',1);
             INSERT INTO products VALUES('legacy-product','LEGACY','Producto heredado',NULL,100,4,0,2,1,1,1);",
        )
        .unwrap();
        let mut db = Database {
            conn,
            active_branch_id: RefCell::new("main".into()),
        };
        db.initialize().unwrap();
        assert_eq!(
            db.conn()
                .query_row(
                    "SELECT name FROM products WHERE id='legacy-product'",
                    [],
                    |row| { row.get::<_, String>(0) }
                )
                .unwrap(),
            "Producto heredado"
        );
        assert!(db
            .conn()
            .execute(
                "INSERT INTO users(id,username,password_hash,role,created_at)
                 VALUES('bad','bad','hash','invalid',1)",
                [],
            )
            .is_err());
        assert_eq!(db.user_count().unwrap(), 1);
    }

    #[test]
    fn migration_conserva_tablas_y_filas_de_compras_legacy() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE suppliers (id TEXT PRIMARY KEY, name TEXT NOT NULL);
             CREATE TABLE purchase_orders (id TEXT PRIMARY KEY, supplier_id TEXT NOT NULL);
             CREATE TABLE purchase_order_items (id TEXT PRIMARY KEY, order_id TEXT NOT NULL, quantity INTEGER NOT NULL);
             INSERT INTO suppliers VALUES('supplier-1','Proveedor heredado');
             INSERT INTO purchase_orders VALUES('order-1','supplier-1');
             INSERT INTO purchase_order_items VALUES('item-1','order-1',7);",
        )
        .unwrap();
        let mut db = Database {
            conn,
            active_branch_id: RefCell::new("main".into()),
        };
        db.initialize().unwrap();
        for (table, expected) in [
            ("suppliers", "Proveedor heredado"),
            ("purchase_orders", "order-1"),
            ("purchase_order_items", "item-1"),
        ] {
            let value: String = db
                .conn()
                .query_row(&format!("SELECT * FROM {table} LIMIT 1"), [], |row| {
                    row.get(if table == "suppliers" { 1 } else { 0 })
                })
                .unwrap();
            assert_eq!(value, expected);
        }
        let quantity: i64 = db
            .conn()
            .query_row("SELECT quantity FROM purchase_order_items", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(quantity, 7);
    }

    #[test]
    fn v5_database_repairs_missing_additive_v4_schema() {
        let mut db = Database::in_memory().unwrap();
        db.conn()
            .execute_batch(
                "PRAGMA foreign_keys=OFF;
                 DELETE FROM user_branch_assignments;
                 DROP TABLE branches;
                 DROP TABLE schema_metadata;
                 DROP TABLE business_records;
                 ALTER TABLE sale_items DROP COLUMN product_codigo_barras;
                 ALTER TABLE products DROP COLUMN codigo_barras;
                 PRAGMA user_version=5;",
            )
            .unwrap();

        crate::migrations::migrate(db.conn_mut()).unwrap();

        let version = db
            .conn()
            .query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))
            .unwrap();
        assert_eq!(version, crate::migrations::SCHEMA_VERSION);
        let scale: String = db
            .conn()
            .query_row(
                "SELECT value FROM schema_metadata WHERE key='quantity_scale'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(scale, "3");
        assert_eq!(
            db.conn()
                .query_row("SELECT COUNT(*) FROM branches WHERE id='main'", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            1
        );
        let columns = db
            .conn()
            .prepare("PRAGMA table_info(users)")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert!(columns.iter().any(|name| name == "permission_overrides"));
    }

    #[test]
    fn user_updates_protect_last_admin_and_invalidate_sessions() {
        let mut db = Database::in_memory().unwrap();
        let first = db.create_user("first", "hash-1".into(), "admin").unwrap();
        let second = db.create_user("second", "hash-2".into(), "admin").unwrap();
        assert!(db
            .update_user(&first.id, &first.id, None, Some(false), None)
            .is_err());
        let token = crate::auth::create_session(&mut db, &second.id).unwrap();
        let deactivated = db
            .update_user(&first.id, &second.id, None, Some(false), None)
            .unwrap();
        assert!(!deactivated.active);
        assert_eq!(
            db.conn()
                .query_row("SELECT COUNT(*) FROM sessions", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert!(db
            .update_user(
                &first.id,
                &second.id,
                None,
                Some(true),
                Some("new-hash".into())
            )
            .is_ok());
        assert!(db
            .conn()
            .query_row(
                "SELECT 1 FROM sessions WHERE token_hash=?1",
                params![crate::auth::hash_token(&token)],
                |_| Ok(())
            )
            .is_err());

        // Con otro administrador activo se permite la auto-degradación de rol.
        let demoted = db
            .update_user(&first.id, &first.id, Some("vendedor"), None, None)
            .unwrap();
        assert_eq!(demoted.role, "vendedor");

        let mut single = Database::in_memory().unwrap();
        let only = single.create_user("only", "hash".into(), "admin").unwrap();
        assert!(single
            .update_user(&only.id, &only.id, Some("vendedor"), None, None)
            .is_err());
        // Jefe hereda users_manage, pero no sustituye a la cuenta técnica Admin.
        assert!(single
            .update_user(&only.id, &only.id, Some("jefe"), None, None)
            .is_err());
    }

    #[test]
    fn jefe_gestiona_empleados_pero_no_cuentas_admin() {
        let mut db = Database::in_memory().unwrap();
        let admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let jefe = db.create_user("jefe", "hash-jefe".into(), "jefe").unwrap();
        let employee = db
            .create_user("empleado", "hash-empleado".into(), "vendedor")
            .unwrap();
        assert!(matches!(
            db.update_user(&jefe.id, &admin.id, Some("jefe"), None, None),
            Err(AppError::Forbidden)
        ));
        assert!(db
            .update_user(&admin.id, &admin.id, Some("jefe"), None, None)
            .is_err());
        let updated = db
            .update_user(&jefe.id, &employee.id, Some("supervisor"), None, None)
            .unwrap();
        assert_eq!(updated.role, "supervisor");
    }

    #[test]
    fn jefe_sanea_overrides_reservados_sin_bloquear_cuenta() {
        let mut db = Database::in_memory().unwrap();
        let admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let jefe = db.create_user("jefe", "hash-jefe".into(), "jefe").unwrap();
        let target = db
            .create_user_with_permissions(
                "empleado-legacy",
                "hash-empleado".into(),
                "vendedor",
                None,
            )
            .unwrap();
        // Simula una base legacy: el alta nuevo ya sanea estos valores, pero
        // la actualización debe tolerar y retirar los persistidos antes.
        db.conn()
            .execute(
                "UPDATE users SET permission_overrides=?1 WHERE id=?2",
                params!["[\"license_delete\"]", target.id],
            )
            .unwrap();
        let target = db.find_user_by_id(&target.id).unwrap().unwrap();

        // Un override legacy reservado no bloquea una edición de rol: se
        // retira al persistir y la cuenta sigue siendo gestionable.
        let updated = db
            .update_user(&jefe.id, &target.id, Some("supervisor"), None, None)
            .unwrap();
        assert_eq!(updated.role, "supervisor");
        assert!(!updated
            .capabilities()
            .unwrap()
            .contains(&Capability::LicenseDelete));
        assert!(matches!(
            db.update_user_with_permissions(
                &jefe.id,
                &target.id,
                None,
                None,
                None,
                Some(Some("[\"license_delete\"]")),
            ),
            Err(AppError::Forbidden)
        ));

        // Admin puede retirar el override; después Jefe puede gestionar la cuenta.
        db.update_user_with_permissions(&admin.id, &target.id, None, None, None, Some(None))
            .unwrap();
        assert!(db
            .update_user(&jefe.id, &target.id, Some("supervisor"), None, None)
            .is_ok());
    }

    #[test]
    fn promocion_no_reactiva_un_umbrella_legacy_conservado() {
        let mut db = Database::in_memory().unwrap();
        let admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let target = db
            .create_user_with_permissions(
                "empleado-legacy",
                "hash-empleado".into(),
                "vendedor",
                None,
            )
            .unwrap();
        db.conn()
            .execute(
                "UPDATE users SET permission_overrides=?1 WHERE id=?2",
                params!["[\"administration\"]", target.id],
            )
            .unwrap();
        let target = db.find_user_by_id(&target.id).unwrap().unwrap();

        // El umbrella conservado no debe llevar license_delete a Admin.
        let promoted = db
            .update_user(&admin.id, &target.id, Some("admin"), None, None)
            .unwrap();
        assert!(!promoted
            .capabilities()
            .unwrap()
            .contains(&Capability::LicenseDelete));

        // Admin sí puede conceder la capacidad técnica de forma granular.
        let granted = db
            .update_user_with_permissions(
                &admin.id,
                &target.id,
                None,
                None,
                None,
                Some(Some("[\"license_delete\"]")),
            )
            .unwrap();
        assert!(granted
            .capabilities()
            .unwrap()
            .contains(&Capability::LicenseDelete));
    }

    #[test]
    fn branch_assignment_checks_actor_scope_and_admin_accounts() {
        let mut db = Database::in_memory().unwrap();
        let admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let jefe = db.create_user("jefe", "hash-jefe".into(), "jefe").unwrap();
        let employee = db
            .create_user("empleado", "hash-empleado".into(), "vendedor")
            .unwrap();
        let reader = db
            .create_user("lector", "hash-lector".into(), "reader")
            .unwrap();
        let second = db.create_branch("Segunda").unwrap();
        let outside = db.create_branch("Fuera del ámbito").unwrap();
        let main = "main".to_owned();
        let second_id = second.id.clone();
        let outside_id = outside.id.clone();

        // Admin puede ampliar el ámbito del Jefe; después Jefe sólo puede
        // moverse dentro de las sucursales que él mismo tiene asignadas.
        db.set_user_branches(&admin.id, &jefe.id, &[main.clone(), second_id.clone()])
            .unwrap();
        db.set_user_branches(&admin.id, &employee.id, std::slice::from_ref(&main))
            .unwrap();
        assert!(matches!(
            db.set_user_branches(&reader.id, &employee.id, std::slice::from_ref(&main)),
            Err(AppError::Forbidden)
        ));
        assert_eq!(
            db.branch_ids_for_user(&employee.id).unwrap(),
            vec![main.clone()]
        );
        db.set_user_branches(&jefe.id, &employee.id, &[main.clone(), second_id.clone()])
            .unwrap();
        assert!(matches!(
            db.set_user_branches(&jefe.id, &employee.id, std::slice::from_ref(&outside_id)),
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            db.set_user_branches(&jefe.id, &admin.id, std::slice::from_ref(&main)),
            Err(AppError::Forbidden)
        ));

        // Aunque el usuario objetivo tenga una sucursal externa, Jefe no puede
        // usar esa asignación como puerta para salir de su ámbito.
        db.set_user_branches(&admin.id, &employee.id, std::slice::from_ref(&outside_id))
            .unwrap();
        assert!(matches!(
            db.set_user_branches(&jefe.id, &employee.id, std::slice::from_ref(&main)),
            Err(AppError::Forbidden)
        ));

        db.conn()
            .execute("UPDATE branches SET active=0 WHERE id=?1", [&outside_id])
            .unwrap();
        // Sin sucursales activas el objetivo no puede ocultarse detrás de una
        // asignación externa para eludir el alcance del Jefe.
        assert!(matches!(
            db.set_user_branches(&jefe.id, &employee.id, std::slice::from_ref(&main)),
            Err(AppError::Forbidden)
        ));
        assert!(matches!(
            db.set_user_branches(&admin.id, &employee.id, &[outside_id]),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn branch_assignment_ignores_inactive_actor_scope() {
        let mut db = Database::in_memory().unwrap();
        let admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let jefe = db.create_user("jefe", "hash-jefe".into(), "jefe").unwrap();
        let employee = db
            .create_user("empleado", "hash-empleado".into(), "vendedor")
            .unwrap();
        let second = db.create_branch("Segunda inactiva").unwrap();
        let main = "main".to_owned();
        let second_id = second.id.clone();

        db.set_user_branches(&admin.id, &jefe.id, std::slice::from_ref(&second_id))
            .unwrap();
        db.set_user_branches(&admin.id, &employee.id, std::slice::from_ref(&main))
            .unwrap();
        db.conn()
            .execute("UPDATE branches SET active=0 WHERE id=?1", [&second_id])
            .unwrap();

        assert!(matches!(
            db.set_user_branches(&jefe.id, &employee.id, std::slice::from_ref(&main)),
            Err(AppError::Forbidden)
        ));
        assert_eq!(db.branch_ids_for_user(&employee.id).unwrap(), vec![main]);
    }

    #[test]
    fn jefe_scopes_user_creation_updates_and_listing() {
        let mut db = Database::in_memory().unwrap();
        let admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let jefe = db.create_user("jefe", "hash-jefe".into(), "jefe").unwrap();
        let outside_employee = db
            .create_user("externo", "hash-externo".into(), "vendedor")
            .unwrap();
        let second = db.create_branch("Sólo del Jefe").unwrap();
        let second_id = second.id.clone();
        db.set_user_branches(&admin.id, &jefe.id, std::slice::from_ref(&second_id))
            .unwrap();

        assert!(matches!(
            db.update_user(
                &jefe.id,
                &outside_employee.id,
                Some("supervisor"),
                None,
                None,
            ),
            Err(AppError::Forbidden)
        ));
        assert!(!db
            .list_users_for_actor(&jefe.id)
            .unwrap()
            .iter()
            .any(|user| user.id == outside_employee.id));

        let created = db
            .create_user_with_permissions_for_actor(
                &jefe.id,
                "nuevo-empleado",
                "hash-nuevo".into(),
                "vendedor",
                None,
            )
            .unwrap();
        assert_eq!(
            db.branch_ids_for_user(&created.id).unwrap(),
            vec![second_id]
        );
        assert!(db
            .update_user(&jefe.id, &created.id, Some("supervisor"), None, None)
            .is_ok());
        assert!(db
            .update_user(
                &admin.id,
                &outside_employee.id,
                Some("supervisor"),
                None,
                None,
            )
            .is_ok());
    }

    #[test]
    fn bootstrap_admin_is_hidden_only_from_non_admin_actors() {
        let mut db = Database::in_memory().unwrap();
        let admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let other_admin = db
            .create_user("admin-secundario", "hash-other".into(), "admin")
            .unwrap();
        let jefe = db.create_user("jefe", "hash-jefe".into(), "jefe").unwrap();
        let employee = db
            .create_user("empleado", "hash-empleado".into(), "vendedor")
            .unwrap();
        let branch = db.create_branch("Sucursal comercial").unwrap();
        db.set_user_branches(&admin.id, &jefe.id, std::slice::from_ref(&branch.id))
            .unwrap();
        db.set_user_branches(&admin.id, &employee.id, &[branch.id])
            .unwrap();

        let visible = db.list_users_for_actor(&jefe.id).unwrap();
        assert!(!visible
            .iter()
            .any(|user| user.username == crate::auth::BOOTSTRAP_ADMIN_USERNAME));
        assert!(visible.iter().any(|user| user.id == other_admin.id));
        assert!(visible.iter().any(|user| user.id == employee.id));

        let (page, total) = db.list_users_page_for_actor(&jefe.id, 50, 0).unwrap();
        assert_eq!(total, visible.len());
        assert!(!page
            .iter()
            .any(|user| user.username == crate::auth::BOOTSTRAP_ADMIN_USERNAME));

        let admin_view = db.list_users_for_actor(&admin.id).unwrap();
        assert!(admin_view
            .iter()
            .any(|user| user.username == crate::auth::BOOTSTRAP_ADMIN_USERNAME));
    }

    #[test]
    fn database_pages_apply_limit_offset_and_total() {
        let mut db = Database::in_memory().unwrap();
        let mut products = Vec::new();
        for sku in ["P-1", "P-2", "P-3"] {
            products.push(db.create_product(input(sku, q(5)), None).unwrap());
        }
        let (first, total) = db.list_products_page(2, 0).unwrap();
        assert_eq!(first.len(), 2);
        assert_eq!(total, 3);
        let (last, total) = db.list_products_page(2, 2).unwrap();
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].id, products[2].id);
        assert_eq!(total, 3);

        db.create_sale(
            vec![SaleLineInput {
                product_id: products[0].id.clone(),
                quantity: q(1),
                unit_price_cents: 1_000,
            }],
            None,
        )
        .unwrap();
        let (sales, total) = db.list_sales_page(1, 0).unwrap();
        assert_eq!(sales.len(), 1);
        assert_eq!(total, 1);
        let (empty, total) = db.list_sales_page(1, 1).unwrap();
        assert!(empty.is_empty());
        assert_eq!(total, 1);

        db.create_user("a-user", "hash-a".into(), "reader").unwrap();
        db.create_user("b-user", "hash-b".into(), "reader").unwrap();
        let (users, total) = db.list_users_page(1, 1).unwrap();
        assert_eq!(users.len(), 1);
        assert_eq!(users[0].username, "b-user");
        assert_eq!(total, 2);
    }

    #[test]
    fn product_and_sale_flow_is_transactional() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("A-1", q(5)), None).unwrap();
        let sale = db
            .create_sale(
                vec![SaleLineInput {
                    product_id: product.id.clone(),
                    quantity: q(2),
                    unit_price_cents: 1_000,
                }],
                None,
            )
            .unwrap();
        assert_eq!(sale.total_cents, 2_000);
        assert_eq!(
            db.get_product(&product.id).unwrap().unwrap().stock_on_hand,
            q(3)
        );
        assert_eq!(db.summary().unwrap().sales_today, 1);
        assert!(db
            .create_sale(
                vec![SaleLineInput {
                    product_id: product.id.clone(),
                    quantity: q(99),
                    unit_price_cents: 1_000,
                }],
                None,
            )
            .is_err());
        assert_eq!(
            db.get_product(&sale.lines[0].product_id)
                .unwrap()
                .unwrap()
                .stock_on_hand,
            q(3)
        );
    }

    #[test]
    fn revisions_prevent_lost_updates() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("B-1", q(5)), None).unwrap();
        db.adjust_stock(&product.id, q(1), "Entrada", 1, None)
            .unwrap();
        assert!(db
            .adjust_stock(&product.id, q(1), "Entrada", 1, None)
            .is_err());
    }

    #[test]
    fn product_details_update_preserves_inventory_and_checks_revision() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("C-1", q(5)), None).unwrap();
        let updated = db
            .update_product(
                &product.id,
                NewProduct {
                    sku: "c-1".into(),
                    codigo_barras: None,
                    name: "Nombre actualizado".into(),
                    category: Some("Actualizada".into()),
                    price_cents: 1_250,
                    standard_cost_cents: 0,
                    stock_on_hand: q(5),
                    low_stock_threshold: q(4),
                },
                product.revision,
                None,
            )
            .unwrap();
        assert_eq!(updated.sku, "C-1");
        assert_eq!(updated.name, "Nombre actualizado");
        assert_eq!(updated.price_cents, 1_250);
        assert_eq!(updated.stock_on_hand, q(5));
        assert_eq!(updated.revision, 2);
        assert!(db
            .update_product(&product.id, input("C-1", q(5)), product.revision, None)
            .is_err());
    }

    #[test]
    fn initial_user_is_created() {
        let mut db = Database::in_memory().unwrap();
        assert_eq!(db.user_count().unwrap(), 0);
        let user = db
            .create_user(
                "admin",
                hash_password("una-clave-segura-de-prueba").unwrap(),
                "admin",
            )
            .unwrap();
        assert_eq!(db.user_count().unwrap(), 1);
        assert_eq!(
            db.find_user_by_username("admin").unwrap().unwrap().id,
            user.id
        );
    }

    #[test]
    fn stock_adjustment_requires_a_reason() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("D-1", q(5)), None).unwrap();
        assert!(db
            .adjust_stock(&product.id, q(1), "  ", product.revision, None)
            .is_err());
        assert_eq!(
            db.get_product(&product.id).unwrap().unwrap().stock_on_hand,
            q(5)
        );
    }

    #[test]
    fn idempotent_product_retry_returns_the_original_record() {
        let mut db = Database::in_memory().unwrap();
        let first = db
            .create_product(input("E-1", q(5)), Some("product-operation"))
            .unwrap();
        let retry = db
            .create_product(input("E-1", q(5)), Some("product-operation"))
            .unwrap();
        assert_eq!(first.id, retry.id);
        let conflict = db.create_product(input("OTHER", q(99)), Some("product-operation"));
        assert!(matches!(conflict, Err(AppError::Conflict(_))));
        assert_eq!(db.list_products().unwrap().len(), 1);
    }

    #[test]
    fn idempotent_delete_retry_does_not_require_the_product_again() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("E-2", q(5)), None).unwrap();
        assert!(db
            .delete_product(&product.id, product.revision, Some("delete-operation"))
            .unwrap());
        assert!(!db
            .delete_product(&product.id, product.revision, Some("delete-operation"))
            .unwrap());
        assert!(db.get_product(&product.id).unwrap().is_none());
    }

    #[test]
    fn idempotent_sale_retry_does_not_apply_stock_twice() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("F-1", q(5)), None).unwrap();
        let lines = || {
            vec![SaleLineInput {
                product_id: product.id.clone(),
                quantity: q(2),
                unit_price_cents: 1_000,
            }]
        };
        let first = db.create_sale(lines(), Some("sale-operation")).unwrap();
        let second = db.create_sale(lines(), Some("sale-operation")).unwrap();
        assert_eq!(first.id, second.id);
        assert_eq!(db.list_sales().unwrap().len(), 1);
        assert_eq!(
            db.get_product(&product.id).unwrap().unwrap().stock_on_hand,
            q(3)
        );
    }

    #[test]
    fn idempotency_key_cannot_be_reused_for_another_operation() {
        let mut db = Database::in_memory().unwrap();
        let product = db
            .create_product(input("I-1", q(5)), Some("shared-operation"))
            .unwrap();
        let conflict = db.create_sale(
            vec![SaleLineInput {
                product_id: product.id.clone(),
                quantity: q(1),
                unit_price_cents: 1_000,
            }],
            Some("shared-operation"),
        );
        assert!(matches!(conflict, Err(AppError::Conflict(_))));
        assert!(db.list_sales().unwrap().is_empty());
        assert_eq!(
            db.get_product(&product.id).unwrap().unwrap().stock_on_hand,
            q(5)
        );
    }

    #[test]
    fn canonical_product_body_preserves_optional_fields() {
        let input = input("R-0", q(5));
        let mut raw_body = serde_json::to_value(&input).unwrap();
        raw_body.as_object_mut().unwrap().remove("category");
        let canonical = canonical_product_raw_body(&raw_body, &input, None).unwrap();
        assert_eq!(canonical, raw_body);
        raw_body
            .as_object_mut()
            .unwrap()
            .insert("unknown".into(), serde_json::Value::Null);
        assert!(canonical_product_raw_body(&raw_body, &input, None).is_none());
    }

    #[test]
    fn raw_body_change_conflicts_even_with_same_typed_input() {
        let mut db = Database::in_memory().unwrap();
        let input = input("R-1", q(5));
        let mut raw_body = serde_json::to_value(&input).unwrap();
        raw_body
            .as_object_mut()
            .unwrap()
            .insert("extra".into(), serde_json::Value::from(1));
        let first = db
            .create_product_with_raw_body(input.clone(), Some("raw-operation"), &raw_body)
            .unwrap();
        let retry = db
            .create_product_with_raw_body(input.clone(), Some("raw-operation"), &raw_body)
            .unwrap();
        assert_eq!(first.id, retry.id);
        raw_body.as_object_mut().unwrap().remove("extra");
        let conflict = db.create_product_with_raw_body(input, Some("raw-operation"), &raw_body);
        assert!(matches!(conflict, Err(AppError::Conflict(_))));
        assert_eq!(db.list_products().unwrap().len(), 1);
    }

    #[test]
    fn legacy_receipt_with_request_body_is_reused() {
        let mut db = Database::in_memory().unwrap();
        let input = input("L-1", q(5));
        let expected = Product::new(input.clone()).unwrap();
        db.conn()
            .execute(
                "INSERT INTO operation_receipts
                 (operation_key, request_body, response_body, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    "user-1:POST:/api/products:legacy",
                    serde_json::to_string(&input).unwrap(),
                    serde_json::to_string(&expected).unwrap(),
                    0
                ],
            )
            .unwrap();
        let replay = db.create_product(input, Some("user-1:legacy")).unwrap();
        assert_eq!(replay.id, expected.id);
        assert!(db.list_products().unwrap().is_empty());
    }

    #[test]
    fn legacy_receipt_without_request_body_fails_closed() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE operation_receipts (
                 operation_key TEXT PRIMARY KEY,
                 response_body TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             INSERT INTO operation_receipts
             (operation_key, response_body, created_at)
             VALUES ('user-1:POST:/api/products:legacy', 'null', 0);",
        )
        .unwrap();
        let mut db = Database {
            conn,
            active_branch_id: RefCell::new("main".into()),
        };
        db.initialize().unwrap();
        let result = db.create_product(input("L-2", q(5)), Some("user-1:legacy"));
        assert!(matches!(result, Err(AppError::Conflict(_))));
        assert!(db.list_products().unwrap().is_empty());
    }

    #[test]
    fn old_receipts_are_pruned_without_touching_recent_retries() {
        let db = Database::in_memory().unwrap();
        let now = Utc::now().timestamp_millis();
        let old = now - 31 * 24 * 60 * 60 * 1_000;
        for (key, created_at) in [("old-receipt", old), ("recent-receipt", now)] {
            db.conn()
                .execute(
                    "INSERT INTO operation_receipts
                     (operation_key,request_body,response_body,created_at)
                     VALUES(?1,'{}','null',?2)",
                    params![key, created_at],
                )
                .unwrap();
        }
        assert_eq!(prune_operation_receipts(db.conn()).unwrap(), 1);
        let remaining = db
            .conn()
            .query_row("SELECT COUNT(*) FROM operation_receipts", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap();
        assert_eq!(remaining, 1);
        assert!(db
            .conn()
            .query_row(
                "SELECT 1 FROM operation_receipts WHERE operation_key='recent-receipt'",
                [],
                |_| Ok(()),
            )
            .is_ok());
    }

    #[test]
    fn summary_rejects_arithmetic_overflow() {
        let mut db = Database::in_memory().unwrap();
        let mut product_input = input("H-1", q(2));
        product_input.price_cents = i64::MAX;
        db.create_product(product_input, None).unwrap();
        assert!(matches!(db.summary(), Err(AppError::Validation(_))));
    }

    #[test]
    fn mixed_legacy_and_detailed_consumptions_restore_each_sale_once() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("MIX-1", q(20)), None).unwrap();
        let reservation = db
            .create_reservation(
                &product.id,
                q(7),
                Some(product.revision),
                None,
                &serde_json::json!({}),
                "test-actor",
            )
            .unwrap();
        let legacy_sale = db
            .create_sale(
                vec![SaleLineInput {
                    product_id: product.id.clone(),
                    quantity: q(3),
                    unit_price_cents: 1,
                }],
                None,
            )
            .unwrap();
        let detailed_sale = db
            .create_sale(
                vec![SaleLineInput {
                    product_id: product.id.clone(),
                    quantity: q(2),
                    unit_price_cents: 1,
                }],
                None,
            )
            .unwrap();

        // Convertimos la venta legacy en el formato anterior: sale_id y
        // consumed_quantity agregado, sin su fila detallada. La otra venta
        // conserva su detalle y debe seguir siendo autoritativa.
        db.conn()
            .execute(
                "UPDATE stock_reservations SET sale_id=?1 WHERE id=?2",
                params![legacy_sale.id, reservation.id],
            )
            .unwrap();
        db.conn()
            .execute(
                "DELETE FROM reservation_sale_consumptions
                 WHERE reservation_id=?1 AND sale_id=?2",
                params![reservation.id, legacy_sale.id],
            )
            .unwrap();

        db.cancel_sale(
            &legacy_sale.id,
            1,
            "cancelar legacy",
            None,
            &serde_json::json!({"expected_revision":1,"reason":"cancelar legacy"}),
            "test-actor",
        )
        .unwrap();
        let current = db.get_product(&product.id).unwrap().unwrap();
        assert_eq!(
            (current.stock_on_hand, current.stock_reserved),
            (q(18), q(5))
        );
        let current_reservation = db
            .list_reservations()
            .unwrap()
            .into_iter()
            .find(|item| item.id == reservation.id)
            .unwrap();
        assert_eq!(current_reservation.consumed_quantity, q(2));
        assert_eq!(current_reservation.status, "active");
        assert_eq!(current_reservation.sale_id, None);
        assert_eq!(
            db.list_reservation_consumptions()
                .unwrap()
                .iter()
                .filter(|item| item.reservation_id == reservation.id)
                .map(|item| (item.sale_id.clone(), item.quantity))
                .collect::<Vec<_>>(),
            vec![(detailed_sale.id.clone(), q(2))]
        );

        db.cancel_sale(
            &detailed_sale.id,
            1,
            "cancelar detalle restante",
            None,
            &serde_json::json!({"expected_revision":1,"reason":"cancelar detalle restante"}),
            "test-actor",
        )
        .unwrap();
        let current = db.get_product(&product.id).unwrap().unwrap();
        assert_eq!(
            (current.stock_on_hand, current.stock_reserved),
            (q(20), q(7))
        );
        let current_reservation = db
            .list_reservations()
            .unwrap()
            .into_iter()
            .find(|item| item.id == reservation.id)
            .unwrap();
        assert_eq!(current_reservation.consumed_quantity, 0);
        assert_eq!(current_reservation.status, "active");
        assert_eq!(current_reservation.sale_id, None);
        assert!(db.list_reservation_consumptions().unwrap().is_empty());
    }

    #[test]
    fn delegation_is_limited_to_new_capabilities_the_actor_has() {
        let mut db = Database::in_memory().unwrap();
        let _admin = db
            .create_user("admin", "hash-admin".into(), "admin")
            .unwrap();
        let restricted = db
            .create_user_with_permissions(
                "restricted-manager",
                "hash-manager".into(),
                "supervisor",
                Some("[\"users_manage\"]"),
            )
            .unwrap();
        let target = db
            .create_user_with_permissions(
                "empty-target",
                "hash-target".into(),
                "vendedor",
                Some("[]"),
            )
            .unwrap();

        assert!(matches!(
            db.update_user_with_permissions(
                &restricted.id,
                &target.id,
                None,
                None,
                None,
                Some(Some("[\"sales_write\"]")),
            ),
            Err(AppError::Forbidden)
        ));
        let delegated = db
            .update_user_with_permissions(
                &restricted.id,
                &target.id,
                None,
                None,
                None,
                Some(Some("[\"users_manage\"]")),
            )
            .unwrap();
        assert!(delegated
            .capabilities()
            .unwrap()
            .contains(&Capability::UsersManage));

        // Un valor reservado heredado se retira al guardar, pero no convierte
        // una edición de estado en una delegación nueva para el actuante.
        db.conn()
            .execute(
                "UPDATE users SET permission_overrides=?1 WHERE id=?2",
                params!["[\"users_manage\",\"license_delete\"]", target.id],
            )
            .unwrap();
        let updated = db
            .update_user(&restricted.id, &target.id, None, Some(false), None)
            .unwrap();
        assert!(!updated.active);
        assert_eq!(
            updated.permission_overrides.as_deref(),
            Some("[\"users_manage\"]")
        );
    }

    #[test]
    fn internal_create_normalizes_reserved_overrides() {
        let mut db = Database::in_memory().unwrap();
        let employee = db
            .create_user_with_permissions(
                "internal-employee",
                "hash".into(),
                "vendedor",
                Some("[\"license_delete\",\"sales_write\"]"),
            )
            .unwrap();
        assert_eq!(
            employee.permission_overrides.as_deref(),
            Some("[\"sales_write\"]")
        );
        assert!(!employee
            .capabilities()
            .unwrap()
            .contains(&Capability::LicenseDelete));

        let technical = db
            .create_user_with_permissions(
                "internal-admin",
                "hash".into(),
                "admin",
                Some("[\"license_delete\"]"),
            )
            .unwrap();
        assert!(technical
            .capabilities()
            .unwrap()
            .contains(&Capability::LicenseDelete));
    }

    #[test]
    fn user_permission_reset_and_empty_override_are_distinct() {
        let mut db = Database::in_memory().unwrap();
        let actor = db
            .create_user(
                "actor",
                hash_password("una-clave-segura-de-prueba").unwrap(),
                "admin",
            )
            .unwrap();
        let target = db
            .create_user_with_permissions(
                "target",
                hash_password("una-clave-segura-de-prueba").unwrap(),
                "operator",
                Some("[\"sales\"]"),
            )
            .unwrap();
        let inherited = db
            .update_user_with_permissions(&actor.id, &target.id, None, None, None, Some(None))
            .unwrap();
        assert_eq!(inherited.permission_overrides, None);
        assert_eq!(
            inherited.permissions().unwrap(),
            Role::Operator.permissions()
        );

        let empty = db
            .update_user_with_permissions(&actor.id, &target.id, None, None, None, Some(Some("[]")))
            .unwrap();
        assert_eq!(empty.permission_overrides.as_deref(), Some("[]"));
        assert!(empty.permissions().unwrap().is_empty());
    }

    #[test]
    fn cannot_remove_the_last_active_administrator() {
        let mut db = Database::in_memory().unwrap();
        let actor = db
            .create_user(
                "actor",
                hash_password("una-clave-segura-de-prueba").unwrap(),
                "admin",
            )
            .unwrap();
        let result = db.update_user_with_permissions(
            &actor.id,
            &actor.id,
            Some("vendedor"),
            None,
            None,
            Some(Some("[]")),
        );
        assert!(matches!(result, Err(AppError::Conflict(_))));
        assert!(db
            .find_user_by_id(&actor.id)
            .unwrap()
            .unwrap()
            .capabilities()
            .unwrap()
            .contains(&Capability::UsersManage));
    }

    #[test]
    fn sale_quantities_cannot_overflow() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("G-1", i64::MAX), None).unwrap();
        let result = db.create_sale(
            vec![
                SaleLineInput {
                    product_id: product.id.clone(),
                    quantity: i64::MAX,
                    unit_price_cents: 0,
                },
                SaleLineInput {
                    product_id: product.id.clone(),
                    quantity: i64::MAX,
                    unit_price_cents: 0,
                },
            ],
            None,
        );
        assert!(result.is_err());
        assert_eq!(
            db.get_product(&product.id).unwrap().unwrap().stock_on_hand,
            i64::MAX
        );
    }
}
