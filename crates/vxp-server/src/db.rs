use std::{collections::BTreeMap, path::Path};

use chrono::{DateTime, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use vxp_core::model::{DeviceRole, NewProduct, Product, Sale, SaleLine, SaleLineInput};

use crate::{
    auth::{hash_token, random_token},
    error::{AppError, AppResult},
};

pub struct Database {
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: String,
    pub username: String,
    pub password_hash: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub role: DeviceRole,
    pub created_at: i64,
    pub last_seen_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceCredentials {
    pub id: String,
    pub name: String,
    pub role: DeviceRole,
    pub token: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingChallenge {
    pub token: String,
    pub url: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncChanges {
    pub products: Vec<Product>,
    pub sales: Vec<Sale>,
    pub server_time_ms: i64,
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
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }
        let conn = if path == Path::new(":memory:") {
            Connection::open_in_memory()?
        } else {
            Connection::open(path)?
        };
        let database = Self { conn };
        database.initialize()?;
        Ok(database)
    }

    pub fn in_memory() -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        let database = Self { conn };
        database.initialize()?;
        Ok(database)
    }

    fn initialize(&self) -> AppResult<()> {
        self.conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS users (
                 id TEXT PRIMARY KEY,
                 username TEXT NOT NULL UNIQUE,
                 password_hash TEXT NOT NULL,
                 role TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS sessions (
                 token_hash TEXT PRIMARY KEY,
                 user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
                 expires_at INTEGER NOT NULL,
                 device_id TEXT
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
             CREATE TABLE IF NOT EXISTS devices (
                 id TEXT PRIMARY KEY,
                 name TEXT NOT NULL,
                 token_hash TEXT NOT NULL UNIQUE,
                 role TEXT NOT NULL DEFAULT 'secondary',
                 created_at INTEGER NOT NULL,
                 last_seen_at INTEGER,
                 revoked_at TEXT
             );
             CREATE TABLE IF NOT EXISTS pairing_tokens (
                 token_hash TEXT PRIMARY KEY,
                 expires_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_products_active ON products(active);
             CREATE INDEX IF NOT EXISTS idx_sales_created ON sales(created_at);
             CREATE INDEX IF NOT EXISTS idx_movements_product ON stock_movements(product_id);",
        )?;

        ensure_column(
            &self.conn,
            "sessions",
            "device_id",
            "TEXT",
        )?;
        let version: i64 = self
            .conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 1 {
            // Los roles antiguos de dispositivo (reader/operator) mezclaban
            // conexión y permisos comerciales. Se revocan y se vuelven a
            // emparejar como primary/secondary sin heredar autorización.
            self.conn.execute(
                "UPDATE devices
                 SET role='secondary', revoked_at=COALESCE(revoked_at, ?1)
                 WHERE role NOT IN ('primary', 'secondary')",
                params![Utc::now().to_rfc3339()],
            )?;
            self.conn.execute("PRAGMA user_version = 1", [])?;
        }
        Ok(())
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn user_count(&self) -> AppResult<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))?)
    }

    pub fn create_user(&mut self, username: &str, password_hash: String, role: &str) -> AppResult<UserRecord> {
        let username = username.trim();
        if username.is_empty() {
            return Err(AppError::Validation("El usuario no puede estar vacío".into()));
        }
        if !matches!(role, "admin" | "manager" | "operator" | "reader") {
            return Err(AppError::Validation("Rol no válido".into()));
        }
        let user = UserRecord {
            id: uuid::Uuid::new_v4().to_string(),
            username: username.to_owned(),
            password_hash,
            role: role.to_owned(),
        };
        self.conn.execute(
            "INSERT INTO users (id, username, password_hash, role, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![user.id, user.username, user.password_hash, user.role, Utc::now().timestamp_millis()],
        )?;
        Ok(user)
    }

    pub fn find_user_by_username(&self, username: &str) -> AppResult<Option<UserRecord>> {
        self.conn
            .query_row(
                "SELECT id, username, password_hash, role FROM users WHERE username = ?1",
                params![username],
                user_from_row,
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn list_users(&self) -> AppResult<Vec<UserRecord>> {
        let mut statement = self.conn.prepare(
            "SELECT id, username, password_hash, role FROM users ORDER BY username",
        )?;
        let users = statement
            .query_map([], user_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(users)
    }

    pub fn list_products(&self) -> AppResult<Vec<Product>> {
        list_products_conn(&self.conn)
    }

    pub fn get_product(&self, id: &str) -> AppResult<Option<Product>> {
        get_product_conn(&self.conn, id)
    }

    pub fn create_product(&mut self, input: NewProduct) -> AppResult<Product> {
        let product = Product::new(input)?;
        self.conn.execute(
            "INSERT INTO products
             (id, sku, name, category, price_cents, stock_on_hand, stock_reserved,
              low_stock_threshold, active, revision, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
                product.updated_at.timestamp_millis(),
            ],
        )?;
        Ok(product)
    }

    pub fn update_product(&mut self, id: &str, input: NewProduct, expected_revision: u64) -> AppResult<Product> {
        let tx = self.conn.transaction()?;
        let mut product = get_product_conn(&tx, id)?.ok_or(AppError::NotFound)?;
        product.check_revision(expected_revision)?;
        product.update_details(input)?;
        tx.execute(
            "UPDATE products SET sku=?2, name=?3, category=?4, price_cents=?5,
             low_stock_threshold=?6, revision=?7, updated_at=?8 WHERE id=?1 AND revision=?9",
            params![
                product.id,
                product.sku,
                product.name,
                product.category,
                product.price_cents,
                product.low_stock_threshold,
                product.revision,
                product.updated_at.timestamp_millis(),
                expected_revision,
            ],
        )?;
        tx.commit()?;
        Ok(product)
    }

    pub fn delete_product(&mut self, id: &str, expected_revision: u64) -> AppResult<Product> {
        let tx = self.conn.transaction()?;
        let mut product = get_product_conn(&tx, id)?.ok_or(AppError::NotFound)?;
        product.check_revision(expected_revision)?;
        product.active = false;
        product.touch();
        tx.execute(
            "UPDATE products SET active=0, revision=?2, updated_at=?3 WHERE id=?1",
            params![product.id, product.revision, product.updated_at.timestamp_millis()],
        )?;
        tx.commit()?;
        Ok(product)
    }

    pub fn adjust_stock(
        &mut self,
        id: &str,
        delta: i64,
        reason: &str,
        expected_revision: u64,
    ) -> AppResult<Product> {
        let tx = self.conn.transaction()?;
        let mut product = get_product_conn(&tx, id)?.ok_or(AppError::NotFound)?;
        product.check_revision(expected_revision)?;
        product.apply_stock_delta(delta)?;
        tx.execute(
            "UPDATE products SET stock_on_hand=?2, revision=?3, updated_at=?4 WHERE id=?1",
            params![product.id, product.stock_on_hand, product.revision, product.updated_at.timestamp_millis()],
        )?;
        tx.execute(
            "INSERT INTO stock_movements (id, product_id, quantity_delta, reason, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                uuid::Uuid::new_v4().to_string(),
                product.id,
                delta,
                reason.trim(),
                Utc::now().timestamp_millis(),
            ],
        )?;
        tx.commit()?;
        Ok(product)
    }

    pub fn create_sale(&mut self, lines: Vec<SaleLineInput>) -> AppResult<Sale> {
        let sale = Sale::new(lines.clone())?;
        let tx = self.conn.transaction()?;
        let mut quantities = BTreeMap::<String, i64>::new();
        for line in &lines {
            if line.product_id.trim().is_empty() {
                return Err(AppError::Validation("El producto de la línea es obligatorio".into()));
            }
            *quantities.entry(line.product_id.clone()).or_default() += line.quantity;
        }

        for (product_id, quantity) in quantities {
            let mut product = get_product_conn(&tx, &product_id)?.ok_or(AppError::NotFound)?;
            if !product.active {
                return Err(AppError::Validation("El producto está inactivo".into()));
            }
            if quantity > product.available_stock() {
                return Err(AppError::Validation(format!(
                    "Existentes insuficientes para {}",
                    product.name
                )));
            }
            product.apply_stock_delta(-quantity)?;
            tx.execute(
                "UPDATE products SET stock_on_hand=?2, revision=?3, updated_at=?4 WHERE id=?1",
                params![product.id, product.stock_on_hand, product.revision, product.updated_at.timestamp_millis()],
            )?;
            tx.execute(
                "INSERT INTO stock_movements (id, product_id, quantity_delta, reason, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    product.id,
                    -quantity,
                    format!("Venta {}", sale.id),
                    sale.created_at.timestamp_millis(),
                ],
            )?;
        }

        tx.execute(
            "INSERT INTO sales (id, total_cents, revision, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![sale.id, sale.total_cents, sale.revision, sale.created_at.timestamp_millis()],
        )?;
        for line in &sale.lines {
            tx.execute(
                "INSERT INTO sale_items
                 (id, sale_id, product_id, quantity, unit_price_cents, line_total_cents)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    line.id,
                    sale.id,
                    line.product_id,
                    line.quantity,
                    line.unit_price_cents,
                    line.line_total_cents,
                ],
            )?;
        }
        tx.commit()?;
        Ok(sale)
    }

    pub fn list_sales(&self) -> AppResult<Vec<Sale>> {
        list_sales_conn(&self.conn)
    }

    pub fn summary(&self) -> AppResult<Summary> {
        let products: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM products WHERE active=1",
            [],
            |row| row.get(0),
        )?;
        let low_stock: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM products
             WHERE active=1 AND (stock_on_hand-stock_reserved) <= low_stock_threshold",
            [],
            |row| row.get(0),
        )?;
        let start_of_today = Utc::now()
            .date_naive()
            .and_hms_opt(0, 0, 0)
            .expect("medianight is valid")
            .and_utc()
            .timestamp_millis();
        let (sales_today, revenue_today_cents): (i64, i64) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(total_cents), 0) FROM sales WHERE created_at >= ?1",
            params![start_of_today],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let inventory_value_cents: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(price_cents * stock_on_hand), 0) FROM products WHERE active=1",
            [],
            |row| row.get(0),
        )?;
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

    pub fn create_pairing_challenge(&mut self, base_url: &str) -> AppResult<PairingChallenge> {
        let token = random_token();
        let expires_at = (Utc::now() + chrono::Duration::minutes(5)).timestamp();
        self.conn.execute(
            "INSERT INTO pairing_tokens (token_hash, expires_at) VALUES (?1, ?2)",
            params![hash_token(&token), expires_at],
        )?;
        let mut url = url::Url::parse("vxp://pair")
            .map_err(|error| AppError::Internal(error.to_string()))?;
        url.query_pairs_mut()
            .append_pair("token", &token)
            .append_pair("server", base_url.trim_end_matches('/'));
        let url = url.to_string();
        Ok(PairingChallenge {
            token,
            url,
            expires_at,
        })
    }

    /// Registra una conexión primary/secondary. El token devuelto es solo de
    /// emparejamiento; la API comercial exige una sesión de usuario aparte.
    pub fn complete_pairing(
        &mut self,
        token: &str,
        name: &str,
        role: DeviceRole,
    ) -> AppResult<DeviceCredentials> {
        let token_hash = hash_token(token);
        let tx = self.conn.transaction()?;
        let expires_at: i64 = tx
            .query_row(
                "SELECT expires_at FROM pairing_tokens WHERE token_hash=?1",
                params![token_hash],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AppError::Validation("El token de emparejamiento es inválido".into()))?;
        if expires_at < Utc::now().timestamp() {
            tx.execute("DELETE FROM pairing_tokens WHERE token_hash=?1", params![token_hash])?;
            tx.commit()?;
            return Err(AppError::Validation("El token de emparejamiento expiró".into()));
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(AppError::Validation("El nombre del dispositivo es obligatorio".into()));
        }
        let device_token = random_token();
        let credentials = DeviceCredentials {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_owned(),
            role,
            token: device_token.clone(),
        };
        tx.execute(
            "INSERT INTO devices (id, name, token_hash, role, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                credentials.id,
                credentials.name,
                hash_token(&device_token),
                credentials.role.as_str(),
                Utc::now().timestamp_millis()
            ],
        )?;
        // La eliminación dentro de la misma transacción hace el token de un solo uso.
        tx.execute("DELETE FROM pairing_tokens WHERE token_hash=?1", params![token_hash])?;
        tx.commit()?;
        Ok(credentials)
    }

    pub fn device_id_for_token(&self, token: &str) -> AppResult<Option<String>> {
        self.conn
            .query_row(
                "SELECT id FROM devices WHERE token_hash=?1 AND revoked_at IS NULL",
                params![hash_token(token)],
                |row| row.get(0),
            )
            .optional()
            .map_err(AppError::from)
    }

    pub fn list_devices(&self) -> AppResult<Vec<DeviceInfo>> {
        let mut statement = self.conn.prepare(
            "SELECT id, name, role, created_at, last_seen_at FROM devices WHERE revoked_at IS NULL ORDER BY name",
        )?;
        let devices = statement
            .query_map([], device_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(devices)
    }

    pub fn revoke_device(&mut self, id: &str) -> AppResult<()> {
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE devices SET revoked_at=?2 WHERE id=?1 AND revoked_at IS NULL",
            params![id, Utc::now().to_rfc3339()],
        )?;
        if changed == 0 {
            return Err(AppError::NotFound);
        }
        tx.execute("DELETE FROM sessions WHERE device_id=?1", params![id])?;
        tx.commit()?;
        Ok(())
    }
}

fn ensure_column(
    conn: &Connection,
    table: &str,
    column: &str,
    definition: &str,
) -> AppResult<()> {
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name=?2",
        params![table, column],
        |row| row.get(0),
    )?;
    if exists == 0 {
        // Los nombres proceden de constantes del código, no de entrada HTTP.
        conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
            [],
        )?;
    }
    Ok(())
}

fn device_from_row(row: &Row<'_>) -> rusqlite::Result<DeviceInfo> {
    let role: String = row.get(2)?;
    Ok(DeviceInfo {
        id: row.get(0)?,
        name: row.get(1)?,
        role: DeviceRole::parse(&role).unwrap_or(DeviceRole::Secondary),
        created_at: row.get(3)?,
        last_seen_at: row.get(4)?,
    })
}

fn user_from_row(row: &Row<'_>) -> rusqlite::Result<UserRecord> {
    Ok(UserRecord {
        id: row.get(0)?,
        username: row.get(1)?,
        password_hash: row.get(2)?,
        role: row.get(3)?,
    })
}

fn product_from_row(row: &Row<'_>) -> rusqlite::Result<Product> {
    Ok(Product {
        id: row.get(0)?,
        sku: row.get(1)?,
        name: row.get(2)?,
        category: row.get(3)?,
        price_cents: row.get(4)?,
        stock_on_hand: row.get(5)?,
        stock_reserved: row.get(6)?,
        low_stock_threshold: row.get(7)?,
        active: row.get::<_, i64>(8)? != 0,
        revision: row.get::<_, i64>(9)? as u64,
        updated_at: timestamp_from_db(row.get(10)?),
    })
}

fn get_product_conn(conn: &Connection, id: &str) -> AppResult<Option<Product>> {
    conn.query_row(
        "SELECT id, sku, name, category, price_cents, stock_on_hand, stock_reserved,
         low_stock_threshold, active, revision, updated_at FROM products WHERE id=?1 AND active=1",
        params![id],
        product_from_row,
    )
    .optional()
    .map_err(AppError::from)
}

fn list_products_conn(conn: &Connection) -> AppResult<Vec<Product>> {
    let mut statement = conn.prepare(
        "SELECT id, sku, name, category, price_cents, stock_on_hand, stock_reserved,
         low_stock_threshold, active, revision, updated_at FROM products
         WHERE active=1 ORDER BY name COLLATE NOCASE",
    )?;
    let products = statement
        .query_map([], product_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(products)
}

fn list_sales_conn(conn: &Connection) -> AppResult<Vec<Sale>> {
    let ids = {
        let mut statement = conn.prepare("SELECT id FROM sales ORDER BY created_at DESC")?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        ids
    };
    ids.iter().map(|id| get_sale_conn(conn, id)).collect()
}

fn get_sale_conn(conn: &Connection, id: &str) -> AppResult<Sale> {
    let (total_cents, revision, created_at): (i64, i64, i64) = conn.query_row(
        "SELECT total_cents, revision, created_at FROM sales WHERE id=?1",
        params![id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let mut statement = conn.prepare(
        "SELECT id, product_id, quantity, unit_price_cents, line_total_cents
         FROM sale_items WHERE sale_id=?1 ORDER BY rowid",
    )?;
    let lines = statement
        .query_map(params![id], |row| {
            Ok(SaleLine {
                id: row.get(0)?,
                product_id: row.get(1)?,
                quantity: row.get(2)?,
                unit_price_cents: row.get(3)?,
                line_total_cents: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Sale {
        id: id.to_owned(),
        lines,
        total_cents,
        revision: revision as u64,
        created_at: timestamp_from_db(created_at),
    })
}

fn timestamp_from_db(value: i64) -> DateTime<Utc> {
    Utc.timestamp_millis_opt(value).single().unwrap_or_else(Utc::now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::hash_password;

    fn input(sku: &str, stock: i64) -> NewProduct {
        NewProduct {
            sku: sku.into(),
            name: format!("Producto {sku}"),
            category: Some("Prueba".into()),
            price_cents: 1_000,
            stock_on_hand: stock,
            low_stock_threshold: 2,
        }
    }

    #[test]
    fn product_and_sale_flow_is_transactional() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("A-1", 5)).unwrap();
        let sale = db
            .create_sale(vec![SaleLineInput {
                product_id: product.id.clone(),
                quantity: 2,
                unit_price_cents: 1_000,
            }])
            .unwrap();
        assert_eq!(sale.total_cents, 2_000);
        assert_eq!(db.get_product(&product.id).unwrap().unwrap().stock_on_hand, 3);
        assert_eq!(db.summary().unwrap().sales_today, 1);
        assert!(db
            .create_sale(vec![SaleLineInput {
                product_id: product.id,
                quantity: 99,
                unit_price_cents: 1_000,
            }])
            .is_err());
        assert_eq!(db.get_product(&sale.lines[0].product_id).unwrap().unwrap().stock_on_hand, 3);
    }

    #[test]
    fn revisions_prevent_lost_updates() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("B-1", 5)).unwrap();
        db.adjust_stock(&product.id, 1, "Entrada", 1).unwrap();
        assert!(db.adjust_stock(&product.id, 1, "Entrada", 1).is_err());
    }

    #[test]
    fn product_details_update_preserves_inventory_and_checks_revision() {
        let mut db = Database::in_memory().unwrap();
        let product = db.create_product(input("C-1", 5)).unwrap();
        let updated = db
            .update_product(
                &product.id,
                NewProduct {
                    sku: "c-1".into(),
                    name: "Nombre actualizado".into(),
                    category: Some("Actualizada".into()),
                    price_cents: 1_250,
                    stock_on_hand: 5,
                    low_stock_threshold: 4,
                },
                product.revision,
            )
            .unwrap();
        assert_eq!(updated.sku, "C-1");
        assert_eq!(updated.name, "Nombre actualizado");
        assert_eq!(updated.price_cents, 1_250);
        assert_eq!(updated.stock_on_hand, 5);
        assert_eq!(updated.revision, 2);
        assert!(db
            .update_product(&product.id, input("C-1", 5), product.revision)
            .is_err());
    }

    #[test]
    fn initial_user_and_pairing_flow() {
        let mut db = Database::in_memory().unwrap();
        assert_eq!(db.user_count().unwrap(), 0);
        let user = db
            .create_user("admin", hash_password("una-clave-segura-de-prueba").unwrap(), "admin")
            .unwrap();
        assert_eq!(db.user_count().unwrap(), 1);
        let challenge = db.create_pairing_challenge("http://192.168.1.2:8787").unwrap();
        let device = db
            .complete_pairing(&challenge.token, "Android", DeviceRole::Secondary)
            .unwrap();
        assert_eq!(device.role, DeviceRole::Secondary);
        assert_eq!(db.list_devices().unwrap().len(), 1);
        assert!(user.id.len() > 0);
    }
}
