#!/usr/bin/env node
// Importador opcional de un Backup VXP a SQLite para demostración.
// Requiere Node 22 con node:sqlite. No sustituye las pruebas del servidor Rust.

import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { DatabaseSync } from 'node:sqlite';
import {
  DEFAULT_SECONDARY_COUNT,
  DEFAULT_SEED_DAYS,
  DEMO_PASSWORD,
  buildSeedBackup,
  makeSecondaryUsers
} from './seed-data.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
// Hash Argon2id de la contraseña demo pública; no es una credencial de producción.
const DEMO_ARGON2_HASH = '$argon2id$v=19$m=4096,t=3,p=1$CHUGgfma4hKetDXWWoa4Rw$YsHbssc5P/a4oD6BN/24xZR5kUDsUbAvWEtS1ruTHGc';

// Se deja user_version en 0: al abrir la demo, el servidor aplica la
// migración versionada y convierte estas tablas al esquema STRICT actual.
const schema = `
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
CREATE TABLE users (
  id TEXT PRIMARY KEY,
  username TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1))
);
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
);
CREATE TABLE products (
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
CREATE TABLE stock_movements (
  id TEXT PRIMARY KEY,
  product_id TEXT NOT NULL REFERENCES products(id),
  quantity_delta INTEGER NOT NULL,
  reason TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE sales (
  id TEXT PRIMARY KEY,
  total_cents INTEGER NOT NULL,
  revision INTEGER NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE sale_items (
  id TEXT PRIMARY KEY,
  sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
  product_id TEXT NOT NULL REFERENCES products(id),
  quantity INTEGER NOT NULL,
  unit_price_cents INTEGER NOT NULL,
  line_total_cents INTEGER NOT NULL
);
CREATE TABLE operation_receipts (
  operation_key TEXT PRIMARY KEY,
  request_body TEXT,
  response_body TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX idx_products_active ON products(active);
CREATE INDEX idx_sales_created ON sales(created_at);
CREATE INDEX idx_movements_product ON stock_movements(product_id);
CREATE TABLE customers (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  email TEXT,
  phone TEXT,
  active INTEGER NOT NULL DEFAULT 1,
  revision INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE suppliers (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  email TEXT,
  phone TEXT,
  active INTEGER NOT NULL DEFAULT 1,
  revision INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE purchase_orders (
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
CREATE TABLE purchase_order_items (
  id TEXT PRIMARY KEY,
  order_id TEXT NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
  product_id TEXT NOT NULL REFERENCES products(id),
  quantity INTEGER NOT NULL,
  unit_price_cents INTEGER NOT NULL,
  received_quantity INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE sale_metadata (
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
CREATE TABLE settings (
  id INTEGER PRIMARY KEY CHECK(id=1),
  currency TEXT NOT NULL,
  locale TEXT NOT NULL,
  time_zone TEXT NOT NULL,
  utc_offset_minutes INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE audit_events (
  id TEXT PRIMARY KEY,
  actor_id TEXT NOT NULL,
  action TEXT NOT NULL,
  entity_type TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX idx_customers_active ON customers(active);
CREATE INDEX idx_suppliers_active ON suppliers(active);
CREATE INDEX idx_purchase_orders_created ON purchase_orders(created_at);
CREATE INDEX idx_sale_metadata_status ON sale_metadata(status);
CREATE INDEX idx_audit_created ON audit_events(created_at);
`;

function milliseconds(value) {
  const parsed = Date.parse(value);
  if (!Number.isFinite(parsed)) throw new Error(`Fecha SQLite no válida: ${value}`);
  return parsed;
}

function nullableDate(value) {
  return value === null || value === undefined ? null : milliseconds(value);
}

function boolean(value) {
  return value ? 1 : 0;
}

function insertUsers(db, backup, secondaryCount, passwordHash) {
  const users = [
    { id: 'user-seed-admin', username: 'admin', role: 'admin' },
    { id: 'user-seed-gerente', username: 'gerente', role: 'manager' },
    { id: 'user-seed-operador', username: 'operador', role: 'operator' },
    { id: 'user-seed-lector', username: 'lector', role: 'reader' },
    ...makeSecondaryUsers(secondaryCount, DEMO_PASSWORD).map((user, index) => ({
      id: `user-seed-secundaria-${String(index + 1).padStart(2, '0')}`,
      username: user.username,
      role: user.role
    }))
  ];
  const statement = db.prepare('INSERT INTO users(id,username,password_hash,role,created_at,active) VALUES(?,?,?,?,?,1)');
  for (const user of users) {
    statement.run(user.id, user.username, passwordHash, user.role, milliseconds(backup.created_at));
  }
  return users;
}

function importBackup(db, backup) {
  const productStatement = db.prepare(`INSERT INTO products
    (id,sku,name,category,price_cents,stock_on_hand,stock_reserved,low_stock_threshold,active,revision,updated_at)
    VALUES(?,?,?,?,?,?,?,?,?,?,?)`);
  for (const product of backup.products) {
    productStatement.run(
      product.id, product.sku, product.name, product.category ?? null, product.price_cents,
      product.stock_on_hand, product.stock_reserved, product.low_stock_threshold,
      boolean(product.active), product.revision, milliseconds(product.updated_at)
    );
  }

  const contactStatement = (table) => db.prepare(`INSERT INTO ${table}
    (id,name,email,phone,active,revision,updated_at) VALUES(?,?,?,?,?,?,?)`);
  for (const [table, contacts] of [['customers', backup.customers], ['suppliers', backup.suppliers]]) {
    const statement = contactStatement(table);
    for (const contact of contacts) {
      statement.run(contact.id, contact.name, contact.email ?? null, contact.phone ?? null,
        boolean(contact.active), contact.revision, milliseconds(contact.updated_at));
    }
  }

  const saleStatement = db.prepare('INSERT INTO sales(id,total_cents,revision,created_at) VALUES(?,?,?,?)');
  const saleItemStatement = db.prepare(`INSERT INTO sale_items
    (id,sale_id,product_id,quantity,unit_price_cents,line_total_cents) VALUES(?,?,?,?,?,?)`);
  const metadataStatement = db.prepare(`INSERT INTO sale_metadata
    (sale_id,status,customer_id,payment_method,notes,discount_cents,tax_cents,revision,updated_at,cancelled_at,cancellation_reason)
    VALUES(?,?,?,?,?,?,?,?,?,?,?)`);
  for (const { sale, metadata } of backup.sales) {
    saleStatement.run(sale.id, sale.total_cents, sale.revision, milliseconds(sale.created_at));
    for (const line of sale.lines) {
      saleItemStatement.run(line.id, sale.id, line.product_id, line.quantity, line.unit_price_cents, line.line_total_cents);
    }
    metadataStatement.run(
      sale.id, metadata.status, metadata.customer_id ?? null, metadata.payment_method ?? null,
      metadata.notes ?? null, metadata.discount_cents, metadata.tax_cents, metadata.revision,
      milliseconds(metadata.updated_at), nullableDate(metadata.cancelled_at), metadata.cancellation_reason ?? null
    );
  }

  const orderStatement = db.prepare(`INSERT INTO purchase_orders
    (id,supplier_id,status,notes,total_cents,revision,created_at,updated_at,received_at)
    VALUES(?,?,?,?,?,?,?,?,?)`);
  const orderItemStatement = db.prepare(`INSERT INTO purchase_order_items
    (id,order_id,product_id,quantity,unit_price_cents,received_quantity) VALUES(?,?,?,?,?,?)`);
  for (const order of backup.purchase_orders) {
    orderStatement.run(order.id, order.supplier_id, order.status, order.notes ?? null,
      order.total_cents, order.revision, milliseconds(order.created_at), milliseconds(order.updated_at),
      nullableDate(order.received_at));
    for (const line of order.lines) {
      orderItemStatement.run(line.id, order.id, line.product_id, line.quantity, line.unit_price_cents, line.received_quantity);
    }
  }

  db.prepare(`INSERT OR REPLACE INTO settings(id,currency,locale,time_zone,utc_offset_minutes)
    VALUES(1,?,?,?,?)`).run(backup.settings.currency, backup.settings.locale,
  backup.settings.time_zone, backup.settings.utc_offset_minutes);
}

function count(db, table) {
  return db.prepare(`SELECT COUNT(*) AS count FROM ${table}`).get().count;
}

export async function createSqliteSeed({ backup, output, secondaryCount = DEFAULT_SECONDARY_COUNT, passwordHash = DEMO_ARGON2_HASH, replace = false }) {
  if (!backup || backup.format_version !== 1 || !Array.isArray(backup.sales)) {
    throw new Error('Se necesita un Backup VXP versión 1 válido');
  }
  if (!Number.isSafeInteger(secondaryCount) || secondaryCount < 0 || secondaryCount > 50) {
    throw new Error('secondaryCount debe estar entre 0 y 50');
  }
  if (typeof passwordHash !== 'string' || !passwordHash.startsWith('$argon2')) {
    throw new Error('passwordHash debe ser un hash Argon2 válido');
  }
  const destination = path.resolve(output);
  try {
    await fs.access(destination);
    if (!replace) throw new Error(`El archivo ya existe: ${destination}. Usa --replace solo para una demo.`);
    await fs.rm(destination, { force: true });
    await fs.rm(`${destination}-wal`, { force: true });
    await fs.rm(`${destination}-shm`, { force: true });
  } catch (error) {
    if (error.code !== 'ENOENT') throw error;
  }
  await fs.mkdir(path.dirname(destination), { recursive: true });

  const db = new DatabaseSync(destination);
  try {
    db.exec(schema);
    db.exec('BEGIN IMMEDIATE');
    try {
      const users = insertUsers(db, backup, secondaryCount, passwordHash);
      importBackup(db, backup);
      db.exec('COMMIT');
      const foreignKeys = db.prepare('PRAGMA foreign_key_check').all();
      if (foreignKeys.length) throw new Error(`Foreign keys SQLite no válidas: ${JSON.stringify(foreignKeys)}`);
      const integrity = db.prepare('PRAGMA integrity_check').get().integrity_check;
      if (integrity !== 'ok') throw new Error(`Integridad SQLite no válida: ${integrity}`);
      const totals = {
        users: count(db, 'users'),
        products: count(db, 'products'),
        sales: count(db, 'sales'),
        saleItems: count(db, 'sale_items'),
        customers: count(db, 'customers'),
        suppliers: count(db, 'suppliers'),
        purchaseOrders: count(db, 'purchase_orders')
      };
      if (totals.users !== users.length || totals.products !== backup.products.length ||
          totals.sales !== backup.sales.length || totals.purchaseOrders !== backup.purchase_orders.length) {
        throw new Error('La verificación SQLite no coincide con el respaldo');
      }
      const saleTimes = backup.sales.map((detail) => milliseconds(detail.sale.created_at));
      const history = saleTimes.length ? {
        firstSale: new Date(Math.min(...saleTimes)).toISOString(),
        lastSale: new Date(Math.max(...saleTimes)).toISOString()
      } : null;
      return { database: destination, history, totals, secondaryUsers: secondaryCount, integrity };
    } catch (error) {
      try { db.exec('ROLLBACK'); } catch { /* la transacción ya pudo cerrarse */ }
      throw error;
    }
  } finally {
    db.close();
  }
}

function usage() {
  return `Uso: node scripts/seed-sqlite.mjs [opciones]\n\n` +
    `  --output <archivo.db>       Destino (predeterminado: artifacts/vxp-demo-2years.db)\n` +
    `  --input <backup.json>       Usa un respaldo existente en lugar de generarlo\n` +
    `  --days <n>                  Días si se genera el respaldo (${DEFAULT_SEED_DAYS})\n` +
    `  --secondary-count <n>       Usuarios secundarios demo (${DEFAULT_SECONDARY_COUNT})\n` +
    `  --now <ISO>                 Fecha de referencia\n` +
    `  --replace                   Reemplaza un archivo SQLite demo existente\n` +
    `  --password-hash <hash>      Hash Argon2 demo alternativo; no uses credenciales reales\n`;
}

async function main() {
  const arguments_ = process.argv.slice(2);
  if (arguments_.includes('--help') || arguments_.includes('-h')) {
    console.log(usage());
    return;
  }
  const options = {
    output: path.join(root, 'artifacts/vxp-demo-2years.db'),
    days: DEFAULT_SEED_DAYS,
    secondaryCount: DEFAULT_SECONDARY_COUNT,
    now: new Date(),
    replace: false,
    passwordHash: process.env.VXP_SEED_PASSWORD_HASH || DEMO_ARGON2_HASH
  };
  let input;
  for (let index = 0; index < arguments_.length; index += 1) {
    const argument = arguments_[index];
    if (argument === '--replace') { options.replace = true; continue; }
    const [name, inline] = argument.split('=', 2);
    const value = inline ?? arguments_[++index];
    if (value === undefined) throw new Error(`${name} necesita un valor`);
    if (name === '--output') options.output = path.resolve(value);
    else if (name === '--input') input = path.resolve(value);
    else if (name === '--days') options.days = Number(value);
    else if (name === '--secondary-count') options.secondaryCount = Number(value);
    else if (name === '--now') options.now = new Date(value);
    else if (name === '--password-hash') options.passwordHash = value;
    else throw new Error(`Opción no reconocida: ${name}`);
  }
  const generated = input
    ? { backup: JSON.parse(await fs.readFile(input, 'utf8')) }
    : buildSeedBackup({ now: options.now, days: options.days, secondaryCount: options.secondaryCount });
  const result = await createSqliteSeed({
    backup: generated.backup,
    output: options.output,
    secondaryCount: options.secondaryCount,
    passwordHash: options.passwordHash,
    replace: options.replace
  });
  console.log(JSON.stringify(result, null, 2));
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error instanceof Error ? error.message : error);
    process.exit(1);
  });
}
