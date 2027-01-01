//! Migraciones SQLite versionadas. La versión 1 es el esquema histórico sin
//! `user_version`; la versión 2 añade STRICT y CHECK sin descartar datos.

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::error::{AppError, AppResult};

pub(crate) const SCHEMA_VERSION: u32 = 8;

const QUANTITY_SCALE_KEY: &str = "quantity_scale";
const QUANTITY_SCALE_MILESIMAS: &str = "3";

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

/// `NULL` significa heredar los permisos del rol. No se rellena con valores
/// predeterminados para que una migración no convierta accidentalmente un
/// override explícito vacío en permisos amplios.
pub(crate) fn ensure_user_permission_overrides_column(conn: &Connection) -> AppResult<()> {
    let mut statement = conn.prepare("PRAGMA table_info(users)")?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !columns.iter().any(|name| name == "permission_overrides") {
        conn.execute("ALTER TABLE users ADD COLUMN permission_overrides TEXT", [])?;
    }
    Ok(())
}

fn ensure_column(conn: &Connection, table: &str, column: &str, definition: &str) -> AppResult<()> {
    let mut statement = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let columns = statement
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !columns.iter().any(|name| name == column) {
        // Los nombres proceden únicamente del catálogo interno de migraciones.
        conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
            [],
        )?;
    }
    Ok(())
}

fn rebuild_table(tx: &Transaction, table: &str, definition: &str, columns: &str) -> AppResult<()> {
    // Copiar una lista parcial borraría columnas aditivas. Toda reconstrucción
    // exige un esquema conocido; una base desconocida se detiene con rollback.
    rebuild_table_inner(tx, table, definition, columns, true)
}

fn rebuild_table_checked(
    tx: &Transaction,
    table: &str,
    definition: &str,
    columns: &str,
) -> AppResult<()> {
    rebuild_table_inner(tx, table, definition, columns, true)
}

fn rebuild_table_inner(
    tx: &Transaction,
    table: &str,
    definition: &str,
    columns: &str,
    verify_columns: bool,
) -> AppResult<()> {
    let temporary = format!("{table}__vxp_v2");
    if verify_columns {
        let expected: Vec<&str> = columns.split(',').map(str::trim).collect();
        let mut statement = tx.prepare(&format!("PRAGMA table_info({table})"))?;
        let actual = statement
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(unexpected) = actual
            .iter()
            .find(|column| !expected.contains(&column.as_str()))
        {
            return Err(AppError::Internal(format!(
                "La tabla {table} contiene la columna no reconocida {unexpected}; la migración se abortó sin descartarla"
            )));
        }
    }
    let temporary_exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        params![temporary],
        |row| row.get(0),
    )?;
    if temporary_exists {
        return Err(AppError::Internal(format!(
            "Existe el temporal {temporary}; no se sobrescribirá"
        )));
    }
    tx.execute_batch(&format!(
        "CREATE TABLE {temporary} {definition} STRICT;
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

fn migrate_v3_inner(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_user_active_column(&tx)?;
    ensure_user_permission_overrides_column(&tx)?;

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
        "users",
        r#"(
            id TEXT PRIMARY KEY,
            username TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL,
            role TEXT NOT NULL CHECK(role IN ('admin','jefe','supervisor','economico','contador','auditor','almacenero','vendedor','manager','operator','reader')),
            created_at INTEGER NOT NULL,
            active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
            permission_overrides TEXT
        )"#,
        "id,username,password_hash,role,created_at,active,permission_overrides",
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
         CREATE INDEX IF NOT EXISTS idx_sale_metadata_status ON sale_metadata(status);
         CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_events(created_at);",
    )?;
    ensure_integrity(&tx)?;
    tx.execute_batch("PRAGMA user_version=3;")?;
    tx.commit()?;
    Ok(())
}

fn migrate_v4_inner(conn: &mut Connection) -> AppResult<()> {
    // Este pase es aditivo e idempotente. Se ejecuta también en bases que ya
    // declaran v5 para reparar instalaciones creadas por versiones interim.
    let declared_version = conn.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS branches (
             id TEXT PRIMARY KEY,
             name TEXT NOT NULL,
             active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
             created_at INTEGER NOT NULL
         );
         INSERT OR IGNORE INTO branches(id,name,active,created_at)
         VALUES('main','Sucursal principal',1,0);",
    )?;

    for (table, column, definition) in [
        ("products", "branch_id", "TEXT NOT NULL DEFAULT 'main'"),
        (
            "products",
            "standard_cost_cents",
            "INTEGER NOT NULL DEFAULT 0 CHECK(standard_cost_cents >= 0)",
        ),
        ("customers", "branch_id", "TEXT NOT NULL DEFAULT 'main'"),
        ("sales", "branch_id", "TEXT NOT NULL DEFAULT 'main'"),
        (
            "stock_movements",
            "branch_id",
            "TEXT NOT NULL DEFAULT 'main'",
        ),
        ("sale_items", "product_name", "TEXT"),
        ("sale_items", "product_sku", "TEXT"),
        ("sale_metadata", "customer_name", "TEXT"),
    ] {
        ensure_column(&tx, table, column, definition)?;
    }

    // El esquema legacy imponía SKU único en toda la base. La versión 4 lo
    // cambia a unicidad por sucursal sin perder los productos existentes.
    let product_sql: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type='table' AND name='products'",
        [],
        |row| row.get(0),
    )?;
    if product_sql.contains("sku TEXT NOT NULL UNIQUE") {
        rebuild_table(
            &tx,
            "products",
            r#"(
                id TEXT PRIMARY KEY,
                branch_id TEXT NOT NULL DEFAULT 'main' REFERENCES branches(id),
                sku TEXT NOT NULL,
                name TEXT NOT NULL,
                category TEXT,
                price_cents INTEGER NOT NULL CHECK(price_cents >= 0),
                standard_cost_cents INTEGER NOT NULL DEFAULT 0 CHECK(standard_cost_cents >= 0),
                stock_on_hand INTEGER NOT NULL CHECK(stock_on_hand >= 0),
                stock_reserved INTEGER NOT NULL DEFAULT 0 CHECK(stock_reserved >= 0),
                low_stock_threshold INTEGER NOT NULL CHECK(low_stock_threshold >= 0),
                active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
                revision INTEGER NOT NULL CHECK(revision >= 0),
                updated_at INTEGER NOT NULL,
                UNIQUE(branch_id,sku)
            )"#,
            "id,branch_id,sku,name,category,price_cents,standard_cost_cents,stock_on_hand,stock_reserved,low_stock_threshold,active,revision,updated_at",
        )?;
    }

    tx.execute_batch(
        "UPDATE sale_items
         SET product_name=COALESCE(product_name,(SELECT name FROM products WHERE products.id=sale_items.product_id)),
             product_sku=COALESCE(product_sku,(SELECT sku FROM products WHERE products.id=sale_items.product_id));
         UPDATE sale_metadata
         SET customer_name=COALESCE(customer_name,(SELECT name FROM customers WHERE customers.id=sale_metadata.customer_id));
         CREATE TABLE IF NOT EXISTS user_branch_assignments (
             user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
             branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE CASCADE,
             PRIMARY KEY(user_id,branch_id)
         );
         CREATE TABLE IF NOT EXISTS stock_reservations (
             id TEXT PRIMARY KEY,
             product_id TEXT NOT NULL REFERENCES products(id),
             branch_id TEXT NOT NULL REFERENCES branches(id),
             quantity INTEGER NOT NULL CHECK(quantity > 0),
             consumed_quantity INTEGER NOT NULL DEFAULT 0 CHECK(
                 consumed_quantity >= 0 AND consumed_quantity <= quantity
             ),
             status TEXT NOT NULL CHECK(status IN ('active','consumed','released')),
             sale_id TEXT REFERENCES sales(id),
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS reservation_sale_consumptions (
             reservation_id TEXT NOT NULL REFERENCES stock_reservations(id) ON DELETE CASCADE,
             sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
             quantity INTEGER NOT NULL CHECK(quantity > 0),
             PRIMARY KEY(reservation_id,sale_id)
         );
         CREATE TABLE IF NOT EXISTS stock_transfers (
             id TEXT PRIMARY KEY,
             product_id TEXT NOT NULL REFERENCES products(id),
             from_branch_id TEXT NOT NULL REFERENCES branches(id),
             to_branch_id TEXT NOT NULL REFERENCES branches(id),
             quantity INTEGER NOT NULL CHECK(quantity > 0),
             status TEXT NOT NULL CHECK(status IN ('pending','completed')),
             created_at INTEGER NOT NULL,
             completed_at INTEGER,
             CHECK(from_branch_id <> to_branch_id)
         );
         CREATE TABLE IF NOT EXISTS backup_history (
             id TEXT PRIMARY KEY,
             created_at INTEGER NOT NULL,
             body TEXT NOT NULL
         );
         INSERT OR IGNORE INTO user_branch_assignments(user_id,branch_id)
         SELECT u.id,'main' FROM users u
         WHERE NOT EXISTS (
             SELECT 1 FROM user_branch_assignments a WHERE a.user_id=u.id
         );
         -- Las tablas de compras/supervisores son datos heredados, no residuos:
         -- se conservan aunque el dominio actual no las exponga por API.
         CREATE INDEX IF NOT EXISTS idx_products_active ON products(active);
         CREATE INDEX IF NOT EXISTS idx_products_branch ON products(branch_id);
         CREATE INDEX IF NOT EXISTS idx_products_branch_sku ON products(branch_id,sku);
         CREATE INDEX IF NOT EXISTS idx_sales_created ON sales(created_at);
         CREATE INDEX IF NOT EXISTS idx_sales_branch ON sales(branch_id);
         CREATE INDEX IF NOT EXISTS idx_movements_product ON stock_movements(product_id);
         CREATE INDEX IF NOT EXISTS idx_movements_branch ON stock_movements(branch_id);
         CREATE INDEX IF NOT EXISTS idx_customers_active ON customers(active);
         CREATE INDEX IF NOT EXISTS idx_customers_branch ON customers(branch_id);
         CREATE INDEX IF NOT EXISTS idx_sale_metadata_status ON sale_metadata(status);
         CREATE INDEX IF NOT EXISTS idx_audit_created ON audit_events(created_at);
         CREATE INDEX IF NOT EXISTS idx_reservations_product ON stock_reservations(product_id);
         CREATE INDEX IF NOT EXISTS idx_reservations_branch ON stock_reservations(branch_id);
         CREATE INDEX IF NOT EXISTS idx_transfers_product ON stock_transfers(product_id);
         CREATE INDEX IF NOT EXISTS idx_reservation_consumptions_sale ON reservation_sale_consumptions(sale_id);",
    )?;
    ensure_column(
        &tx,
        "stock_reservations",
        "consumed_quantity",
        "INTEGER NOT NULL DEFAULT 0 CHECK(consumed_quantity >= 0 AND consumed_quantity <= quantity)",
    )?;
    ensure_integrity(&tx)?;
    if declared_version < 4 {
        tx.execute_batch("PRAGMA user_version=4;")?;
    }
    tx.commit()?;
    Ok(())
}

fn ensure_schema_metadata(tx: &Transaction) -> AppResult<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_metadata (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         ) STRICT;",
    )?;
    Ok(())
}

fn table_exists(conn: &Connection, table: &str) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        params![table],
        |row| row.get(0),
    )?)
}

/// Una base MIPVentaX/VXP-M ya usa otro dominio y escala. No la mezclemos con
/// el esquema del servidor ni la convirtamos por similitud de nombres.
fn ensure_not_mixed_legacy_schema(conn: &Connection) -> AppResult<()> {
    for table in ["producto", "venta", "detalle_venta"] {
        if table_exists(conn, table)? {
            return Err(AppError::Internal(format!(
                "La base contiene la tabla legacy {table}; Use el importador explícito de MIPVentaX/VXP-M y no la abra como base del servidor"
            )));
        }
    }
    Ok(())
}

fn declared_quantity_scale(tx: &Transaction) -> AppResult<Option<String>> {
    ensure_schema_metadata(tx)?;
    Ok(tx
        .query_row(
            "SELECT value FROM schema_metadata WHERE key=?1",
            params![QUANTITY_SCALE_KEY],
            |row| row.get(0),
        )
        .optional()?)
}

fn convertir_columna_a_milesimas(tx: &Transaction, table: &str, column: &str) -> AppResult<()> {
    let mut statement = tx.prepare(&format!("SELECT rowid,{column} FROM {table}"))?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (rowid, unidades) in rows {
        let milesimas = unidades
            .checked_mul(i64::from(vxp_contracts::FACTOR_CANTIDAD))
            .ok_or_else(|| {
                AppError::Internal(format!(
                    "La cantidad de {table}.{column} en rowid {rowid} desborda la escala 3"
                ))
            })?;
        tx.execute(
            &format!("UPDATE {table} SET {column}=?1 WHERE rowid=?2"),
            params![milesimas, rowid],
        )?;
    }
    Ok(())
}

fn validar_lineas_venta(tx: &Transaction, quantities_are_milesimas: bool) -> AppResult<()> {
    let mut statement =
        tx.prepare("SELECT id,quantity,unit_price_cents,line_total_cents FROM sale_items")?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, quantity, unit_price, stored_total) in rows {
        let expected = if quantities_are_milesimas {
            vxp_web_core::model::subtotal_centavos(unit_price, quantity)
                .map_err(|_| AppError::Internal(format!("Subtotal inválido en sale_items {id}")))?
        } else {
            quantity.checked_mul(unit_price).ok_or_else(|| {
                AppError::Internal(format!("Subtotal legacy desbordado en sale_items {id}"))
            })?
        };
        if expected != stored_total {
            return Err(AppError::Internal(format!(
                "El subtotal de sale_items {id} no coincide con cantidad y precio; no se migrará"
            )));
        }
    }
    Ok(())
}

fn migrate_v6_inner(conn: &mut Connection) -> AppResult<()> {
    let version = conn.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
    if version >= 6 {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_schema_metadata(&tx)?;
    if let Some(scale) = declared_quantity_scale(&tx)? {
        return Err(AppError::Internal(format!(
            "La base declara escala de cantidades {scale} con user_version {version}; no se convertirá dos veces"
        )));
    }

    // Validar antes de tocar cualquier fila. Las columnas físicas conservan
    // sus nombres, pero desde v6 todas estas cantidades son milésimas.
    validar_lineas_venta(&tx, false)?;
    for (table, column) in [
        ("products", "stock_on_hand"),
        ("products", "stock_reserved"),
        ("products", "low_stock_threshold"),
        ("stock_movements", "quantity_delta"),
        ("stock_reservations", "quantity"),
        ("stock_reservations", "consumed_quantity"),
        ("reservation_sale_consumptions", "quantity"),
        ("stock_transfers", "quantity"),
    ] {
        convertir_columna_a_milesimas(&tx, table, column)?;
    }

    // La antigua CHECK de sale_items impide actualizar quantity sin cambiar
    // line_total_cents. Se quita solo dentro de esta transacción y se restaura
    // con la fórmula exacta de milésimas después de validar cada fila.
    rebuild_table_checked(
        &tx,
        "sale_items",
        r#"(
            id TEXT PRIMARY KEY,
            sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
            product_id TEXT NOT NULL REFERENCES products(id),
            quantity INTEGER NOT NULL CHECK(quantity > 0),
            unit_price_cents INTEGER NOT NULL CHECK(unit_price_cents >= 0),
            line_total_cents INTEGER NOT NULL,
            product_name TEXT,
            product_sku TEXT
        )"#,
        "id,sale_id,product_id,quantity,unit_price_cents,line_total_cents,product_name,product_sku",
    )?;
    convertir_columna_a_milesimas(&tx, "sale_items", "quantity")?;
    validar_lineas_venta(&tx, true)?;
    rebuild_table_checked(
        &tx,
        "sale_items",
        r#"(
            id TEXT PRIMARY KEY,
            sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
            product_id TEXT NOT NULL REFERENCES products(id),
            quantity INTEGER NOT NULL CHECK(quantity > 0),
            unit_price_cents INTEGER NOT NULL CHECK(unit_price_cents >= 0),
            line_total_cents INTEGER NOT NULL CHECK(
                line_total_cents >= 0 AND line_total_cents =
                (quantity * unit_price_cents + 500) / 1000
            ),
            product_name TEXT,
            product_sku TEXT
        )"#,
        "id,sale_id,product_id,quantity,unit_price_cents,line_total_cents,product_name,product_sku",
    )?;

    tx.execute(
        "INSERT INTO schema_metadata(key,value) VALUES(?1,?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![QUANTITY_SCALE_KEY, QUANTITY_SCALE_MILESIMAS],
    )?;
    ensure_integrity(&tx)?;
    tx.execute_batch("PRAGMA user_version=6;")?;
    tx.commit()?;
    Ok(())
}

fn migrate_v7_inner(conn: &mut Connection) -> AppResult<()> {
    let version = conn.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
    if version >= 7 {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_schema_metadata(&tx)?;
    if declared_quantity_scale(&tx)?.as_deref() != Some(QUANTITY_SCALE_MILESIMAS) {
        return Err(AppError::Internal(
            "No se puede añadir identificadores sin confirmar la escala 3 de las cantidades".into(),
        ));
    }
    // NULL significa "no consta". En particular, no copiamos sku a
    // codigo_barras ni viceversa: la correspondencia debe ser explícita.
    ensure_column(&tx, "products", "codigo_barras", "TEXT")?;
    ensure_column(&tx, "sale_items", "product_codigo_barras", "TEXT")?;
    tx.execute_batch("PRAGMA user_version=7;")?;
    tx.commit()?;
    Ok(())
}

fn migrate_v8_inner(conn: &mut Connection) -> AppResult<()> {
    let version = conn.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_column(
        &tx,
        "stock_movements",
        "deleted_at",
        "INTEGER",
    )?;
    let user_sql: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type='table' AND name='users'",
        [],
        |row| row.get(0),
    )?;
    // Las bases interim pueden declarar v8 con el CHECK legacy. Reconstruimos
    // sólo cuando hace falta, sin perder sesiones, overrides ni asignaciones.
    let canonical_roles = [
        "admin", "jefe", "supervisor", "economico", "contador", "auditor", "almacenero",
        "vendedor",
    ];
    let has_all_canonical_roles = canonical_roles
        .iter()
        .all(|role| user_sql.contains(&format!("'{role}'")));
    if version < 8 || !has_all_canonical_roles {
        rebuild_table(
            &tx,
            "users",
            r#"(
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL,
                role TEXT NOT NULL CHECK(role IN ('admin','jefe','supervisor','economico','contador','auditor','almacenero','vendedor','manager','operator','reader')),
                created_at INTEGER NOT NULL,
                active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
                permission_overrides TEXT
            )"#,
            "id,username,password_hash,role,created_at,active,permission_overrides",
        )?;
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS business_records (
             module TEXT NOT NULL,
             id TEXT NOT NULL,
             branch_id TEXT NOT NULL REFERENCES branches(id),
             data TEXT NOT NULL,
             revision INTEGER NOT NULL CHECK(revision >= 0),
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL,
             deleted_at INTEGER,
             PRIMARY KEY(module,id)
         );
         CREATE INDEX IF NOT EXISTS idx_business_branch ON business_records(branch_id,module);
         CREATE INDEX IF NOT EXISTS idx_business_deleted ON business_records(deleted_at);",
    )?;
    ensure_integrity(&tx)?;
    tx.execute_batch("PRAGMA user_version=8;")?;
    tx.commit()?;
    Ok(())
}

fn migrate_v5_inner(conn: &mut Connection) -> AppResult<()> {
    let declared_version = conn.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_user_permission_overrides_column(&tx)?;
    if declared_version < 5 {
        tx.execute_batch("PRAGMA user_version=5;")?;
    }
    tx.commit()?;
    Ok(())
}

pub(crate) fn migrate(conn: &mut Connection) -> AppResult<()> {
    let version = conn.query_row("PRAGMA user_version", [], |row| row.get::<_, u32>(0))?;
    if version > SCHEMA_VERSION {
        return Err(AppError::Internal(format!(
            "La versión de esquema {version} es posterior a la soportada"
        )));
    }
    ensure_not_mixed_legacy_schema(conn)?;
    // SQLite no permite cambiar foreign_keys dentro de una transacción.
    conn.execute_batch("PRAGMA foreign_keys=OFF;")?;
    let result = (|| -> AppResult<()> {
        if version < 3 {
            migrate_v3_inner(conn)?;
        }
        // Los pases aditivos se ejecutan siempre: una base puede llevar la
        // versión marcada aunque le falte una columna o tabla de una versión
        // interim. v4/v5 no downgradean una versión declarada posterior; v6
        // convierte cantidades a escala 3 una sola vez y fija la versión final.
        migrate_v4_inner(conn)?;
        migrate_v5_inner(conn)?;
        migrate_v6_inner(conn)?;
        migrate_v7_inner(conn)?;
        migrate_v8_inner(conn)?;
        Ok(())
    })();
    let restore = conn.execute_batch("PRAGMA foreign_keys=ON;");
    match (result, restore) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), _) => Err(error),
        (Ok(()), Err(error)) => Err(error.into()),
    }
}
