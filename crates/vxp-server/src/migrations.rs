//! Migraciones SQLite versionadas. La versión 1 es el esquema histórico sin
//! `user_version`; la versión 2 añade STRICT y CHECK sin descartar datos.

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::error::{AppError, AppResult};

pub(crate) const SCHEMA_VERSION: u32 = 3;

/// Añade el estado de usuario sin perder las sesiones ni los registros de una
/// base de la versión 2. El valor por defecto marca activos los usuarios legacy.
pub(crate) fn ensure_user_active_column(conn: &Connection) -> AppResult<()> {
    let mut statement = conn.prepare("PRAGMA table_info(users)")?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !columns.iter().any(|name| name == "active") {
        conn.execute(
            "ALTER TABLE users ADD COLUMN active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))",
            [],
        )?;
    }
    Ok(())
}

fn rebuild_table(
    tx: &Transaction,
    table: &str,
    definition: &str,
    columns: &str,
) -> AppResult<()> {
    let temporary = format!("{table}__vxp_v2");
    tx.execute_batch(&format!(
        "DROP TABLE IF EXISTS {temporary};
         CREATE TABLE {temporary} {definition} STRICT;
         INSERT INTO {temporary} ({columns}) SELECT {columns} FROM {table};
         DROP TABLE {table};
         ALTER TABLE {temporary} RENAME TO {table};"
    ))?;
    Ok(())
}

fn ensure_foreign_keys(conn: &Connection) -> AppResult<()> {
    let mut statement = conn.prepare("PRAGMA foreign_key_check")?;
    let violations = statement
        .query_map([], |_| Ok(()))?
        .collect::<Result<Vec<_>, _>>()?;
    if violations.is_empty() {
        Ok(())
    } else {
        Err(AppError::Internal(
            "La base o el respaldo contienen referencias huérfanas".into(),
        ))
    }
}

/// Comprueba la integridad física y las referencias antes de exportar o
/// confirmar una restauración. El costo es proporcional al tamaño de SQLite.
pub(crate) fn ensure_integrity(conn: &Connection) -> AppResult<()> {
    let status: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if status != "ok" {
        return Err(AppError::Internal(
            "PRAGMA integrity_check no fue correcto".into(),
        ));
    }
    ensure_foreign_keys(conn)
}

fn migrate_inner(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

    // Primero los hijos y después los padres. Foreign keys está OFF fuera de
    // esta transacción; se valida antes de hacer commit.
    rebuild_table(
        &tx,
        "operation_receipts",
        r#"(
            operation_key TEXT PRIMARY KEY,
            request_body TEXT,
            response_body TEXT,
            created_at INTEGER NOT NULL
        )"#,
        "operation_key,request_body,response_body,created_at",
    )?;
    rebuild_table(
        &tx,
        "sessions",
        r#"(
            token_hash TEXT PRIMARY KEY,
            user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            expires_at INTEGER NOT NULL
        )"#,
        "token_hash,user_id,expires_at",
    )?;
    rebuild_table(
        &tx,
        "stock_movements",
        r#"(
            id TEXT PRIMARY KEY,
            product_id TEXT NOT NULL REFERENCES products(id),
            quantity_delta INTEGER NOT NULL,
            reason TEXT NOT NULL,
            created_at INTEGER NOT NULL
        )"#,
        "id,product_id,quantity_delta,reason,created_at",
    )?;
    rebuild_table(
        &tx,
        "sale_items",
        r#"(
            id TEXT PRIMARY KEY,
            sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
            product_id TEXT NOT NULL REFERENCES products(id),
            quantity INTEGER NOT NULL CHECK(quantity > 0),
            unit_price_cents INTEGER NOT NULL CHECK(unit_price_cents >= 0),
            line_total_cents INTEGER NOT NULL CHECK(
                line_total_cents >= 0 AND line_total_cents = quantity * unit_price_cents
            )
        )"#,
        "id,sale_id,product_id,quantity,unit_price_cents,line_total_cents",
    )?;
    rebuild_table(
        &tx,
        "sale_metadata",
        r#"(
            sale_id TEXT PRIMARY KEY REFERENCES sales(id) ON DELETE CASCADE,
            status TEXT NOT NULL DEFAULT 'completed' CHECK(status IN ('completed','cancelled')),
            customer_id TEXT,
            payment_method TEXT,
            notes TEXT,
            discount_cents INTEGER NOT NULL DEFAULT 0 CHECK(discount_cents >= 0),
            tax_cents INTEGER NOT NULL DEFAULT 0 CHECK(tax_cents >= 0),
            revision INTEGER NOT NULL DEFAULT 1 CHECK(revision >= 0),
            updated_at INTEGER NOT NULL,
            cancelled_at INTEGER,
            cancellation_reason TEXT
        )"#,
        "sale_id,status,customer_id,payment_method,notes,discount_cents,tax_cents,revision,updated_at,cancelled_at,cancellation_reason",
    )?;
    rebuild_table(
        &tx,
        "purchase_order_items",
        r#"(
            id TEXT PRIMARY KEY,
            order_id TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
            product_id TEXT NOT NULL REFERENCES products(id),
            quantity INTEGER NOT NULL CHECK(quantity > 0),
            unit_price_cents INTEGER NOT NULL CHECK(unit_price_cents >= 0),
            received_quantity INTEGER NOT NULL DEFAULT 0 CHECK(
                received_quantity >= 0 AND received_quantity <= quantity
            )
        )"#,
        "id,order_id,product_id,quantity,unit_price_cents,received_quantity",
    )?;
    rebuild_table(
        &tx,
        "users",
        r#"(
            id TEXT PRIMARY KEY,
            username TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL,
            role TEXT NOT NULL CHECK(role IN ('admin','manager','operator','reader')),
            created_at INTEGER NOT NULL,
            active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))
        )"#,
        "id,username,password_hash,role,created_at,active",
    )?;
    rebuild_table(
        &tx,
        "products",
        r#"(
            id TEXT PRIMARY KEY,
            sku TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            category TEXT,
            price_cents INTEGER NOT NULL CHECK(price_cents >= 0),
            stock_on_hand INTEGER NOT NULL CHECK(stock_on_hand >= 0),
            stock_reserved INTEGER NOT NULL DEFAULT 0 CHECK(stock_reserved >= 0),
            low_stock_threshold INTEGER NOT NULL CHECK(low_stock_threshold >= 0),
            active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
            revision INTEGER NOT NULL CHECK(revision >= 0),
            updated_at INTEGER NOT NULL
        )"#,
        "id,sku,name,category,price_cents,stock_on_hand,stock_reserved,low_stock_threshold,active,revision,updated_at",
    )?;
    rebuild_table(
        &tx,
        "sales",
        r#"(
            id TEXT PRIMARY KEY,
            total_cents INTEGER NOT NULL CHECK(total_cents >= 0),
            revision INTEGER NOT NULL CHECK(revision >= 0),
            created_at INTEGER NOT NULL
        )"#,
        "id,total_cents,revision,created_at",
    )?;
    rebuild_table(
        &tx,
        "customers",
        r#"(
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            email TEXT,
            phone TEXT,
            active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
            revision INTEGER NOT NULL CHECK(revision >= 0),
            updated_at INTEGER NOT NULL
        )"#,
        "id,name,email,phone,active,revision,updated_at",
    )?;
    rebuild_table(
        &tx,
        "suppliers",
        r#"(
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            email TEXT,
            phone TEXT,
            active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
            revision INTEGER NOT NULL CHECK(revision >= 0),
            updated_at INTEGER NOT NULL
        )"#,
        "id,name,email,phone,active,revision,updated_at",
    )?;
    rebuild_table(
        &tx,
        "purchase_orders",
        r#"(
            id TEXT PRIMARY KEY,
            supplier_id TEXT NOT NULL REFERENCES suppliers(id),
            status TEXT NOT NULL CHECK(status IN ('pending','received')),
            notes TEXT,
            total_cents INTEGER NOT NULL CHECK(total_cents >= 0),
            revision INTEGER NOT NULL CHECK(revision >= 0),
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            received_at INTEGER
        )"#,
        "id,supplier_id,status,notes,total_cents,revision,created_at,updated_at,received_at",
    )?;
    rebuild_table(
        &tx,
        "settings",
        r#"(
            id INTEGER PRIMARY KEY CHECK(id=1),
            currency TEXT NOT NULL CHECK(length(trim(currency)) > 0),
            locale TEXT NOT NULL CHECK(length(trim(locale)) > 0),
            time_zone TEXT NOT NULL CHECK(length(trim(time_zone)) > 0),
            utc_offset_minutes INTEGER NOT NULL DEFAULT 0 CHECK(
                utc_offset_minutes BETWEEN -840 AND 840
            )
        )"#,
        "id,currency,locale,time_zone,utc_offset_minutes",
    )?;
    rebuild_table(
        &tx,
        "audit_events",
        r#"(
            id TEXT PRIMARY KEY,
            actor_id TEXT NOT NULL,
            action TEXT NOT NULL,
            entity_type TEXT NOT NULL,
            entity_id TEXT NOT NULL,
            created_at INTEGER NOT NULL
        )"#,
        "id,actor_id,action,entity_type,entity_id,created_at",
    )?;

    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_products_active ON products(active);
         CREATE INDEX IF NOT EXISTS idx_sales_created ON sales(created_at);
         CREATE INDEX IF NOT EXISTS idx_movements_product ON stock_movements(product_id);
         CREATE INDEX IF NOT EXISTS idx_customers_active ON customers(active);
         CREATE INDEX IF NOT EXISTS idx_suppliers_active ON suppliers(active);
         CREATE INDEX IF NOT EXISTS idx_purchase_orders_created ON purchase_orders(created_at);
         CREATE INDEX IF NOT EXISTS idx_sale_metadata_status ON sale_metadata(status);
         CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_events(created_at);",
    )?;
    ensure_integrity(&tx)?;
    tx.execute_batch(&format!("PRAGMA user_version={SCHEMA_VERSION};"))?;
    tx.commit()?;
    Ok(())
}

pub(crate) fn migrate(conn: &mut Connection) -> AppResult<()> {
    // SQLite no permite cambiar foreign_keys dentro de una transacción.
    conn.execute_batch("PRAGMA foreign_keys=OFF;")?;
    let result = migrate_inner(conn);
    let restore = conn.execute_batch("PRAGMA foreign_keys=ON;");
    match (result, restore) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), _) => Err(error),
        (Ok(()), Err(error)) => Err(error.into()),
    }
}
