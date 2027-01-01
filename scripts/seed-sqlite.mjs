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
  LEGACY_ROLE_CAPABILITIES,
  buildSeedBackup,
  makeSecondaryUsers
} from './seed-data.mjs';
import { normalizeBackup } from './backup-contract.mjs';
import { ROLE_CAPABILITIES, effectiveCapabilities } from './demo-authorization.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
// Hash Argon2id del PIN demo comercial 1234; no es una credencial de producción.
const DEMO_ARGON2_HASH = '$argon2id$v=19$m=19456,t=2,p=1$ZGVtby1waW4tc2FsdCE$E9z7/QdjumiEsSVODlDqfzdPQO0y7NJykg6/lU1J5zo';
// Hash Argon2id (m=19456,t=2,p=1) de admin/910409 para la demo.
const DEFAULT_ADMIN_ARGON2_HASH = '$argon2id$v=19$m=19456,t=2,p=1$dnhwLWRlbW8tc2FsdCE$YIBK1iGqU1FQ5rOtwtSY5m/5XcZdfFsPybOKRePsHCA';
// Hash Argon2id de 123456 para la cuenta Jefe demo, independiente de Admin.
const DEFAULT_JEFE_ARGON2_HASH = '$argon2id$v=19$m=19456,t=2,p=1$ZGVtby1qZWZlLXNhbHQhIQ$n0vI0A4slb0kZltBxxBJCXRSSzUPF7rwsZaow4BfQpE';

// El archivo de demostración usa el esquema v8 y escala 3. Las columnas
// SQL conservan sus nombres legacy, pero schema_metadata evita una segunda
// conversión al abrirlo con el servidor.
const schema = `
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA user_version = 8;
CREATE TABLE schema_metadata (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;
INSERT INTO schema_metadata(key,value) VALUES('quantity_scale','3');
CREATE TABLE branches (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
  created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE users (
  id TEXT PRIMARY KEY,
  username TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,
  role TEXT NOT NULL CHECK(role IN ('admin','jefe','supervisor','economico','contador','auditor','almacenero','vendedor','manager','operator','reader')),
  created_at INTEGER NOT NULL,
  active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
  permission_overrides TEXT
) STRICT;
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at INTEGER NOT NULL
) STRICT;
CREATE TABLE user_branch_assignments (
  user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  branch_id TEXT NOT NULL REFERENCES branches(id) ON DELETE CASCADE,
  PRIMARY KEY(user_id,branch_id)
) STRICT;
CREATE TABLE products (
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
  codigo_barras TEXT,
  UNIQUE(branch_id,sku)
) STRICT;
CREATE TABLE stock_movements (
  id TEXT PRIMARY KEY,
  product_id TEXT NOT NULL REFERENCES products(id),
  branch_id TEXT NOT NULL DEFAULT 'main' REFERENCES branches(id),
  quantity_delta INTEGER NOT NULL,
  reason TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  deleted_at INTEGER
) STRICT;
CREATE TABLE business_records (
  module TEXT NOT NULL,
  id TEXT NOT NULL,
  branch_id TEXT NOT NULL REFERENCES branches(id),
  data TEXT NOT NULL,
  revision INTEGER NOT NULL CHECK(revision >= 0),
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  deleted_at INTEGER,
  PRIMARY KEY(module,id)
) STRICT;
CREATE INDEX idx_business_branch ON business_records(branch_id,module);
CREATE INDEX idx_business_deleted ON business_records(deleted_at);
CREATE TABLE sales (
  id TEXT PRIMARY KEY,
  branch_id TEXT NOT NULL DEFAULT 'main' REFERENCES branches(id),
  total_cents INTEGER NOT NULL CHECK(total_cents >= 0),
  revision INTEGER NOT NULL CHECK(revision >= 0),
  created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE sale_items (
  id TEXT PRIMARY KEY,
  sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
  product_id TEXT NOT NULL REFERENCES products(id),
  product_name TEXT,
  product_sku TEXT,
  product_codigo_barras TEXT,
  quantity INTEGER NOT NULL CHECK(quantity > 0),
  unit_price_cents INTEGER NOT NULL CHECK(unit_price_cents >= 0),
  line_total_cents INTEGER NOT NULL CHECK(
    line_total_cents >= 0 AND line_total_cents =
    (quantity * unit_price_cents + 500) / 1000
  )
) STRICT;
CREATE TABLE customers (
  id TEXT PRIMARY KEY,
  branch_id TEXT NOT NULL DEFAULT 'main' REFERENCES branches(id),
  name TEXT NOT NULL,
  email TEXT,
  phone TEXT,
  active INTEGER NOT NULL DEFAULT 1 CHECK(active IN (0,1)),
  revision INTEGER NOT NULL CHECK(revision >= 0),
  updated_at INTEGER NOT NULL
) STRICT;
CREATE TABLE sale_metadata (
  sale_id TEXT PRIMARY KEY REFERENCES sales(id) ON DELETE CASCADE,
  status TEXT NOT NULL DEFAULT 'completed' CHECK(status IN ('completed','cancelled')),
  customer_id TEXT,
  customer_name TEXT,
  payment_method TEXT,
  notes TEXT,
  discount_cents INTEGER NOT NULL DEFAULT 0 CHECK(discount_cents >= 0),
  tax_cents INTEGER NOT NULL DEFAULT 0 CHECK(tax_cents >= 0),
  revision INTEGER NOT NULL DEFAULT 1 CHECK(revision >= 0),
  updated_at INTEGER NOT NULL,
  cancelled_at INTEGER,
  cancellation_reason TEXT
) STRICT;
CREATE TABLE stock_reservations (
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
) STRICT;
CREATE TABLE reservation_sale_consumptions (
  reservation_id TEXT NOT NULL REFERENCES stock_reservations(id) ON DELETE CASCADE,
  sale_id TEXT NOT NULL REFERENCES sales(id) ON DELETE CASCADE,
  quantity INTEGER NOT NULL CHECK(quantity > 0),
  PRIMARY KEY(reservation_id,sale_id)
) STRICT;
CREATE TABLE stock_transfers (
  id TEXT PRIMARY KEY,
  product_id TEXT NOT NULL REFERENCES products(id),
  from_branch_id TEXT NOT NULL REFERENCES branches(id),
  to_branch_id TEXT NOT NULL REFERENCES branches(id),
  quantity INTEGER NOT NULL CHECK(quantity > 0),
  status TEXT NOT NULL CHECK(status IN ('pending','completed')),
  created_at INTEGER NOT NULL,
  completed_at INTEGER,
  CHECK(from_branch_id <> to_branch_id)
) STRICT;
CREATE TABLE backup_history (
  id TEXT PRIMARY KEY,
  created_at INTEGER NOT NULL,
  body TEXT NOT NULL
) STRICT;
CREATE TABLE operation_receipts (
  operation_key TEXT PRIMARY KEY,
  request_body TEXT,
  response_body TEXT,
  created_at INTEGER NOT NULL
) STRICT;
CREATE TABLE settings (
  id INTEGER PRIMARY KEY CHECK(id=1),
  currency TEXT NOT NULL CHECK(length(trim(currency)) > 0),
  locale TEXT NOT NULL CHECK(length(trim(locale)) > 0),
  time_zone TEXT NOT NULL CHECK(length(trim(time_zone)) > 0),
  utc_offset_minutes INTEGER NOT NULL DEFAULT 0 CHECK(
    utc_offset_minutes BETWEEN -840 AND 840
  )
) STRICT;
CREATE TABLE audit_events (
  id TEXT PRIMARY KEY,
  actor_id TEXT NOT NULL,
  action TEXT NOT NULL,
  entity_type TEXT NOT NULL,
  entity_id TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX idx_products_active ON products(active);
CREATE INDEX idx_products_branch ON products(branch_id);
CREATE INDEX idx_products_branch_sku ON products(branch_id,sku);
CREATE INDEX idx_sales_created ON sales(created_at);
CREATE INDEX idx_sales_branch ON sales(branch_id);
CREATE INDEX idx_movements_product ON stock_movements(product_id);
CREATE INDEX idx_movements_branch ON stock_movements(branch_id);
CREATE INDEX idx_customers_active ON customers(active);
CREATE INDEX idx_customers_branch ON customers(branch_id);
CREATE INDEX idx_sale_metadata_status ON sale_metadata(status);
CREATE INDEX idx_audit_created ON audit_events(created_at);
CREATE INDEX idx_reservations_product ON stock_reservations(product_id);
CREATE INDEX idx_reservations_branch ON stock_reservations(branch_id);
CREATE INDEX idx_transfers_product ON stock_transfers(product_id);
CREATE INDEX idx_reservation_consumptions_sale ON reservation_sale_consumptions(sale_id);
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
  return value === false || value === 0 ? 0 : 1;
}

function branchId(value) {
  return typeof value === 'string' && value.trim() ? value : 'main';
}

function insertUsers(db, backup, secondaryCount, passwordHash) {
  const statement = db.prepare('INSERT INTO users(id,username,password_hash,role,created_at,active,permission_overrides) VALUES(?,?,?,?,?,?,?)');
  const insert = (user) => statement.run(
    user.id, user.username, user.passwordHash, user.role,
    milliseconds(user.createdAt || backup.created_at), boolean(user.active),
    user.permissionOverrides ?? null
  );

  // Un respaldo con cuentas es autoritativo: no se añaden cuentas demo ni se
  // sustituyen sus hashes por los del fallback. Esto también conserva la
  // credencial cuando el nombre coincide con uno de los usuarios demo.
  if (Array.isArray(backup.users) && backup.users.length) {
    const users = backup.users.map((user) => {
      if (!user || typeof user.id !== 'string' || !user.id
          || typeof user.username !== 'string' || !user.username
          || typeof user.password_hash !== 'string' || typeof user.role !== 'string'
          || (user.active !== undefined && typeof user.active !== 'boolean')
          || (user.branch_ids !== undefined && !Array.isArray(user.branch_ids))) {
        throw new Error('El respaldo contiene un usuario no válido');
      }
      return {
        id: user.id,
        username: user.username,
        passwordHash: user.password_hash,
        role: user.role,
        createdAt: user.created_at || backup.created_at,
        active: user.active !== false,
        branchIds: user.branch_ids?.length ? [...user.branch_ids] : ['main'],
        permissionOverrides: user.permission_overrides ?? null
      };
    });
    const ids = new Set(users.map((user) => user.id));
    const usernames = new Set(users.map((user) => user.username));
    if (ids.size !== users.length || usernames.size !== users.length) {
      throw new Error('El respaldo contiene IDs o nombres de usuario duplicados');
    }
    for (const user of users) {
      if (!Object.hasOwn(ROLE_CAPABILITIES, user.role)) {
        throw new Error(`Rol no válido en el respaldo: ${user.role}`);
      }
      try {
        effectiveCapabilities(user);
      } catch {
        throw new Error(`Permisos no válidos en el respaldo para ${user.username}`);
      }
    }
    // La existencia del rol por sí sola no basta: un Admin con overrides vacíos
    // o inactivo no puede conservar la gestión técnica de cuentas.
    if (!users.some((user) => user.active && user.role === 'admin'
        && effectiveCapabilities(user).includes('users_manage'))) {
      throw new Error('El respaldo debe conservar al menos un Admin activo con users_manage');
    }
    for (const user of users) insert(user);
    return users;
  }

  // Fallback exclusivamente para un Backup comercial con users vacío. Los
  // overrides legacy conservan los permisos efectivos de los roles demo
  // anteriores mientras las cuentas usan los ocho roles canónicos.
  const users = [
    { id: 'user-seed-admin', username: 'admin', role: 'admin', branchIds: ['main'], active: true, permissionOverrides: null },
    { id: 'user-seed-jefe', username: 'jefe-demo', role: 'jefe', branchIds: ['main'], active: true, permissionOverrides: null },
    { id: 'user-seed-gerente', username: 'gerente', role: 'supervisor', branchIds: ['main'], active: true, permissionOverrides: JSON.stringify(LEGACY_ROLE_CAPABILITIES.manager) },
    { id: 'user-seed-operador', username: 'operador', role: 'vendedor', branchIds: ['main'], active: true, permissionOverrides: JSON.stringify(LEGACY_ROLE_CAPABILITIES.operator) },
    { id: 'user-seed-lector', username: 'lector', role: 'auditor', branchIds: ['main'], active: true, permissionOverrides: JSON.stringify(LEGACY_ROLE_CAPABILITIES.reader) },
    ...makeSecondaryUsers(secondaryCount, DEMO_PASSWORD).map((user, index) => ({
      id: `user-seed-secundaria-${String(index + 1).padStart(2, '0')}`,
      username: user.username,
      role: user.role,
      branchIds: ['main'],
      active: true,
      permissionOverrides: JSON.stringify(user.capabilities)
    }))
  ];
  for (const user of users) {
    user.passwordHash = user.username === 'admin'
      ? DEFAULT_ADMIN_ARGON2_HASH
      : user.username === 'jefe-demo' ? DEFAULT_JEFE_ARGON2_HASH : passwordHash;
    insert(user);
  }
  return users;
}

function importBackup(db, backup, users) {
  const branches = backup.branches?.length
    ? backup.branches
    : [{ id: 'main', name: 'Sucursal principal', active: true, created_at: backup.created_at }];
  if (!branches.some((branch) => branch.id === 'main')) {
    branches.unshift({ id: 'main', name: 'Sucursal principal', active: true, created_at: backup.created_at });
  }
  const branchIds = new Set(branches.map((branch) => branch.id));
  const branchStatement = db.prepare('INSERT INTO branches(id,name,active,created_at) VALUES(?,?,?,?)');
  for (const branch of branches) {
    branchStatement.run(branch.id, branch.name, boolean(branch.active), milliseconds(branch.created_at));
  }

  const assignmentStatement = db.prepare('INSERT INTO user_branch_assignments(user_id,branch_id) VALUES(?,?)');
  for (const user of users) {
    const assigned = user.branchIds?.length ? user.branchIds : ['main'];
    for (const id of assigned) {
      if (!branchIds.has(id)) throw new Error(`Sucursal no válida para ${user.username}: ${id}`);
      assignmentStatement.run(user.id, id);
    }
  }

  const requireBranch = (value, label) => {
    const id = branchId(value);
    if (!branchIds.has(id)) throw new Error(`Sucursal no válida en ${label}: ${id}`);
    return id;
  };
  const businessRecordStatement = db.prepare(`INSERT INTO business_records
    (module,id,branch_id,data,revision,created_at,updated_at,deleted_at) VALUES(?,?,?,?,?,?,?,?)`);
  for (const record of backup.business_records || []) {
    businessRecordStatement.run(
      record.module, record.id, requireBranch(record.branch_id, `registro operativo ${record.id}`),
      JSON.stringify(record.data), record.revision, milliseconds(record.created_at),
      milliseconds(record.updated_at), nullableDate(record.deleted_at)
    );
  }

  const productIds = new Set(backup.products.map((product) => product.id));
  const productStatement = db.prepare(`INSERT INTO products
    (id,branch_id,sku,codigo_barras,name,category,price_cents,standard_cost_cents,stock_on_hand,stock_reserved,low_stock_threshold,active,revision,updated_at)
    VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)`);
  for (const product of backup.products) {
    productStatement.run(
      product.id, requireBranch(product.branch_id, `producto ${product.id}`), product.sku, product.codigo_barras ?? null, product.name,
      product.category ?? null, product.price_cents, product.standard_cost_cents ?? 0,
      product.stock_on_hand_milesimas, product.stock_reserved_milesimas ?? 0, product.low_stock_threshold_milesimas,
      boolean(product.active), product.revision, milliseconds(product.updated_at)
    );
  }

  const customerStatement = db.prepare(`INSERT INTO customers
    (id,branch_id,name,email,phone,active,revision,updated_at) VALUES(?,?,?,?,?,?,?,?)`);
  for (const customer of backup.customers || []) {
    customerStatement.run(
      customer.id, requireBranch(customer.branch_id, `cliente ${customer.id}`), customer.name,
      customer.email ?? null, customer.phone ?? null, boolean(customer.active), customer.revision,
      milliseconds(customer.updated_at)
    );
  }

  const saleStatement = db.prepare('INSERT INTO sales(id,branch_id,total_cents,revision,created_at) VALUES(?,?,?,?,?)');
  const saleItemStatement = db.prepare(`INSERT INTO sale_items
    (id,sale_id,product_id,product_name,product_sku,product_codigo_barras,quantity,unit_price_cents,line_total_cents)
    VALUES(?,?,?,?,?,?,?,?,?)`);
  const metadataStatement = db.prepare(`INSERT INTO sale_metadata
    (sale_id,status,customer_id,customer_name,payment_method,notes,discount_cents,tax_cents,revision,updated_at,cancelled_at,cancellation_reason)
    VALUES(?,?,?,?,?,?,?,?,?,?,?,?)`);
  for (const { sale, metadata } of backup.sales) {
    saleStatement.run(sale.id, requireBranch(sale.branch_id, `venta ${sale.id}`), sale.total_cents,
      sale.revision, milliseconds(sale.created_at));
    for (const line of sale.lines) {
      if (!productIds.has(line.product_id)) throw new Error(`Línea huérfana en venta ${sale.id}`);
      saleItemStatement.run(line.id, sale.id, line.product_id, line.product_name ?? null,
        line.product_sku ?? null, line.product_codigo_barras ?? null, line.quantity_milesimas, line.unit_price_cents, line.line_total_cents);
    }
    metadataStatement.run(
      sale.id, metadata.status, metadata.customer_id ?? null, metadata.customer_name ?? null,
      metadata.payment_method ?? null, metadata.notes ?? null, metadata.discount_cents ?? 0,
      metadata.tax_cents ?? 0, metadata.revision, milliseconds(metadata.updated_at),
      nullableDate(metadata.cancelled_at), metadata.cancellation_reason ?? null
    );
  }

  const movementStatement = db.prepare(`INSERT INTO stock_movements
    (id,product_id,branch_id,quantity_delta,reason,created_at,deleted_at) VALUES(?,?,?,?,?,?,?)`);
  for (const movement of backup.stock_movements || []) {
    movementStatement.run(movement.id, movement.product_id,
      requireBranch(movement.branch_id, `movimiento ${movement.id}`), movement.quantity_delta_milesimas,
      movement.reason, milliseconds(movement.created_at), nullableDate(movement.deleted_at));
  }

  const reservationStatement = db.prepare(`INSERT INTO stock_reservations
    (id,product_id,branch_id,quantity,consumed_quantity,status,sale_id,created_at,updated_at)
    VALUES(?,?,?,?,?,?,?,?,?)`);
  for (const reservation of backup.reservations || []) {
    reservationStatement.run(reservation.id, reservation.product_id,
      requireBranch(reservation.branch_id, `reserva ${reservation.id}`), reservation.quantity_milesimas,
      reservation.consumed_quantity_milesimas ?? 0, reservation.status, reservation.sale_id ?? null,
      milliseconds(reservation.created_at), milliseconds(reservation.updated_at));
  }
  const consumptionStatement = db.prepare(`INSERT OR IGNORE INTO reservation_sale_consumptions
    (reservation_id,sale_id,quantity) VALUES(?,?,?)`);
  for (const consumption of backup.reservation_consumptions || []) {
    consumptionStatement.run(consumption.reservation_id, consumption.sale_id, consumption.quantity_milesimas);
  }
  // Los respaldos anteriores solo guardaban el último sale_id y el total
  // agregado. El detalle por venta es autoritativo; si queda un residuo y
  // sale_id identifica su venta, lo convertimos en una fila legacy sin
  // duplicar las cantidades detalladas de otras ventas.
  const consumptionTotalStatement = db.prepare(
    'SELECT COALESCE(SUM(quantity),0) AS total FROM reservation_sale_consumptions WHERE reservation_id=?'
  );
  const legacyConsumptionStatement = db.prepare(`INSERT INTO reservation_sale_consumptions
    (reservation_id,sale_id,quantity) VALUES(?,?,?)
    ON CONFLICT(reservation_id,sale_id) DO UPDATE SET
      quantity=reservation_sale_consumptions.quantity+excluded.quantity`);
  for (const reservation of backup.reservations || []) {
    const consumed = reservation.consumed_quantity_milesimas ?? 0;
    const detailedTotal = consumptionTotalStatement.get(reservation.id).total;
    const legacyQuantity = consumed - detailedTotal;
    if (!Number.isSafeInteger(consumed) || !Number.isSafeInteger(detailedTotal) ||
        !Number.isSafeInteger(legacyQuantity) || legacyQuantity < 0) {
      throw new Error(`Consumo de reserva inconsistente en ${reservation.id}`);
    }
    if (legacyQuantity > 0 && reservation.sale_id) {
      legacyConsumptionStatement.run(reservation.id, reservation.sale_id, legacyQuantity);
    }
    // Sin sale_id no existe una atribución legacy segura; no inventamos una
    // fila ni duplicamos el total cuando el detalle ya lo explica por completo.
  }

  const transferStatement = db.prepare(`INSERT INTO stock_transfers
    (id,product_id,from_branch_id,to_branch_id,quantity,status,created_at,completed_at)
    VALUES(?,?,?,?,?,?,?,?)`);
  for (const transfer of backup.transfers || []) {
    transferStatement.run(transfer.id, transfer.product_id,
      requireBranch(transfer.from_branch_id, `transferencia ${transfer.id}`),
      requireBranch(transfer.to_branch_id, `transferencia ${transfer.id}`), transfer.quantity_milesimas,
      transfer.status, milliseconds(transfer.created_at), nullableDate(transfer.completed_at));
  }

  const eventStatement = db.prepare(`INSERT OR IGNORE INTO audit_events
    (id,actor_id,action,entity_type,entity_id,created_at) VALUES(?,?,?,?,?,?)`);
  for (const event of backup.audit_events || []) {
    eventStatement.run(event.id, event.actor_id, event.action, event.entity_type,
      event.entity_id, milliseconds(event.created_at));
  }
  const receiptStatement = db.prepare(`INSERT OR IGNORE INTO operation_receipts
    (operation_key,request_body,response_body,created_at) VALUES(?,?,?,?)`);
  for (const receipt of backup.operation_receipts || []) {
    receiptStatement.run(receipt.operation_key, receipt.request_body ?? null,
      receipt.response_body ?? null, milliseconds(receipt.created_at));
  }

  db.prepare(`INSERT OR REPLACE INTO settings(id,currency,locale,time_zone,utc_offset_minutes)
    VALUES(1,?,?,?,?)`).run(backup.settings.currency, backup.settings.locale,
  backup.settings.time_zone, backup.settings.utc_offset_minutes);
}

function count(db, table) {
  return db.prepare(`SELECT COUNT(*) AS count FROM ${table}`).get().count;
}

export async function createSqliteSeed({ backup, output, secondaryCount = DEFAULT_SECONDARY_COUNT, passwordHash = DEMO_ARGON2_HASH, replace = false }) {
  if (!backup || !Array.isArray(backup.products) || !Array.isArray(backup.sales)) {
    throw new Error('Se necesita un Backup VXP versión 1, 2 o 3 válido');
  }
  // v1/v2 guardaban unidades y nombres legacy. La normalización es explícita:
  // multiplica por 1000 con comprobación y rechaza cualquier mezcla ambigua.
  backup = normalizeBackup(backup);
  if (!backup.settings || !Array.isArray(backup.customers || [])) {
    throw new Error('El respaldo no contiene clientes o configuración válidos');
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
      importBackup(db, backup, users);
      db.exec('COMMIT');
      const foreignKeys = db.prepare('PRAGMA foreign_key_check').all();
      if (foreignKeys.length) throw new Error(`Foreign keys SQLite no válidas: ${JSON.stringify(foreignKeys)}`);
      const integrity = db.prepare('PRAGMA integrity_check').get().integrity_check;
      if (integrity !== 'ok') throw new Error(`Integridad SQLite no válida: ${integrity}`);
      const secondaryUsers = users.filter((user) => user.username.startsWith('secundaria-')).length;
      const totals = {
        users: count(db, 'users'),
        branches: count(db, 'branches'),
        products: count(db, 'products'),
        sales: count(db, 'sales'),
        saleItems: count(db, 'sale_items'),
        customers: count(db, 'customers'),
        businessRecords: count(db, 'business_records'),
        reservations: count(db, 'stock_reservations'),
        transfers: count(db, 'stock_transfers')
      };
      if (totals.users !== users.length || totals.products !== backup.products.length ||
          totals.sales !== backup.sales.length || totals.customers !== (backup.customers || []).length ||
          totals.businessRecords !== (backup.business_records || []).length) {
        throw new Error('La verificación SQLite no coincide con el respaldo');
      }
      const saleTimes = backup.sales.map((detail) => milliseconds(detail.sale.created_at));
      const history = saleTimes.length ? {
        firstSale: new Date(Math.min(...saleTimes)).toISOString(),
        lastSale: new Date(Math.max(...saleTimes)).toISOString()
      } : null;
      return { database: destination, history, totals, secondaryUsers, integrity };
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
    `  --password-hash <hash>      Hash Argon2 demo para usuarios comerciales; Admin conserva 910409\n`;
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
