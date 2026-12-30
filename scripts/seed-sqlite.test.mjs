import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { buildSeedBackup } from './seed-data.mjs';
import { createSqliteSeed } from './seed-sqlite.mjs';

async function temporaryDirectory() {
  return fs.mkdtemp(path.join(os.tmpdir(), 'vxp-sqlite-seed-'));
}

test('importa un Backup a SQLite y conserva historial y secundarias', async () => {
  const directory = await temporaryDirectory();
  const output = path.join(directory, 'demo.db');
  const { backup } = buildSeedBackup({
    now: new Date('2026-12-18T12:00:00.000Z'), days: 30, secondaryCount: 2
  });
  let db;
  try {
    const result = await createSqliteSeed({ backup, output, secondaryCount: 2 });
    assert.equal(result.totals.sales, backup.sales.length);
    assert.equal(result.totals.users, 6);
    assert.equal(result.secondaryUsers, 2);
    db = new DatabaseSync(output);
    assert.deepEqual(db.prepare('PRAGMA foreign_key_check').all(), []);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM sale_metadata').get().count, backup.sales.length);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM users WHERE username LIKE \'secundaria-%\'').get().count, 2);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM users WHERE active = 1').get().count, 6);
    assert.ok(db.prepare('PRAGMA table_info(users)').all().some((column) => column.name === 'active'));
    assert.equal(db.prepare('PRAGMA user_version').get().user_version, 7);
    assert.equal(db.prepare("SELECT value FROM schema_metadata WHERE key = 'quantity_scale'").get().value, '3');
    assert.equal(db.prepare('SELECT stock_on_hand FROM products WHERE id = ?').get(backup.products[0].id).stock_on_hand, backup.products[0].stock_on_hand_milesimas);
    assert.equal(db.prepare('SELECT codigo_barras FROM products WHERE id = ?').get(backup.products[0].id).codigo_barras, backup.products[0].codigo_barras);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM branches').get().count, 2);
    assert.equal(db.prepare('SELECT COUNT(*) AS count FROM user_branch_assignments').get().count, 6);
    assert.ok(db.prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name='stock_reservations'").get());
    assert.ok(db.prepare('SELECT password_hash FROM users WHERE username = \'admin\'').get().password_hash.startsWith('$argon2id$'));
    const dates = db.prepare('SELECT created_at FROM sales').all().map((row) => row.created_at);
    assert.ok(dates.every((date) => date >= Date.parse('2026-11-18T00:00:00.000Z') && date <= Date.parse('2026-12-18T12:00:00.000Z')));
    assert.equal(db.prepare('SELECT currency FROM settings WHERE id = 1').get().currency, 'PEN');
    const settingsSql = db.prepare("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'settings'").get().sql;
    assert.match(settingsSql, /CHECK\(length\(trim\(currency\)\) > 0\)/);
    assert.match(settingsSql, /utc_offset_minutes BETWEEN -840 AND 840/);
    assert.throws(() => db.prepare('UPDATE settings SET utc_offset_minutes = 841 WHERE id = 1').run());
  } finally {
    db?.close();
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('no duplica el fallback legacy cuando ya hay consumos detallados', async () => {
  const directory = await temporaryDirectory();
  const output = path.join(directory, 'demo.db');
  const { backup } = buildSeedBackup({ now: new Date('2026-12-18T12:00:00.000Z'), days: 2, secondaryCount: 0 });
  const product = backup.products[0];
  const sales = backup.sales.filter((detail) => detail.sale.branch_id === product.branch_id);
  assert.ok(sales.length >= 2);
  const [legacySale, detailedSale] = sales;
  const reservation = {
    id: 'reservation-mixed', product_id: product.id, branch_id: product.branch_id,
    quantity_milesimas: 5000, consumed_quantity_milesimas: 2000, status: 'active', sale_id: legacySale.sale.id,
    created_at: backup.created_at, updated_at: backup.created_at
  };
  backup.reservations = [reservation];
  backup.reservation_consumptions = [{
    reservation_id: reservation.id, sale_id: detailedSale.sale.id, quantity_milesimas: 2000
  }];
  let db;
  try {
    await createSqliteSeed({ backup, output, secondaryCount: 0 });
    db = new DatabaseSync(output);
    const rows = db.prepare('SELECT reservation_id,sale_id,quantity FROM reservation_sale_consumptions').all();
    assert.equal(rows.length, 1);
    assert.equal(rows[0].sale_id, detailedSale.sale.id);
    assert.equal(rows[0].quantity, 2000);
    assert.deepEqual(db.prepare('PRAGMA foreign_key_check').all(), []);
  } finally {
    db?.close();
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('importa el residuo legacy sin duplicar el detalle de otra venta', async () => {
  const directory = await temporaryDirectory();
  const output = path.join(directory, 'demo.db');
  const { backup } = buildSeedBackup({ now: new Date('2026-12-18T12:00:00.000Z'), days: 2, secondaryCount: 0 });
  const product = backup.products[0];
  const sales = backup.sales.filter((detail) => detail.sale.branch_id === product.branch_id);
  const [legacySale, detailedSale] = sales;
  const reservation = {
    id: 'reservation-mixed-residual', product_id: product.id, branch_id: product.branch_id,
    quantity_milesimas: 7000, consumed_quantity_milesimas: 5000, status: 'active', sale_id: legacySale.sale.id,
    created_at: backup.created_at, updated_at: backup.created_at
  };
  backup.reservations = [reservation];
  backup.reservation_consumptions = [{
    reservation_id: reservation.id, sale_id: detailedSale.sale.id, quantity_milesimas: 2000
  }];
  let db;
  try {
    await createSqliteSeed({ backup, output, secondaryCount: 0 });
    db = new DatabaseSync(output);
    const rows = db.prepare('SELECT reservation_id,sale_id,quantity FROM reservation_sale_consumptions ORDER BY sale_id').all();
    assert.equal(rows.length, 2);
    assert.deepEqual(rows.find((row) => row.sale_id === legacySale.sale.id).quantity, 3000);
    assert.deepEqual(rows.find((row) => row.sale_id === detailedSale.sale.id).quantity, 2000);
    assert.deepEqual(db.prepare('PRAGMA foreign_key_check').all(), []);
  } finally {
    db?.close();
    await fs.rm(directory, { recursive: true, force: true });
  }
});

test('no reemplaza una base existente sin la opción explícita', async () => {
  const directory = await temporaryDirectory();
  const output = path.join(directory, 'demo.db');
  const { backup } = buildSeedBackup({ now: new Date('2026-12-18T12:00:00.000Z'), days: 1, secondaryCount: 0 });
  try {
    await createSqliteSeed({ backup, output, secondaryCount: 0 });
    await assert.rejects(
      createSqliteSeed({ backup, output, secondaryCount: 0 }),
      /ya existe/
    );
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});
