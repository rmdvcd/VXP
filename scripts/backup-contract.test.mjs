import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';

import { normalizeBackup } from './backup-contract.mjs';
import { buildSeedBackup } from './seed-data.mjs';
import { createSqliteSeed } from './seed-sqlite.mjs';

function legacyBackup() {
  return {
    format_version: 2,
    created_at: '2026-12-18T12:00:00.000Z',
    products: [{
      id: 'p1', branch_id: 'main', sku: 'A-1', name: 'Producto', category: null,
      price_cents: 100, standard_cost_cents: 50, stock_on_hand: 4,
      stock_reserved: 1, low_stock_threshold: 2, active: true, revision: 1,
      updated_at: '2026-12-18T12:00:00.000Z'
    }],
    sales: [{
      sale: {
        id: 's1', branch_id: 'main', total_cents: 300, revision: 1,
        created_at: '2026-12-18T12:00:00.000Z',
        lines: [{
          id: 'l1', product_id: 'p1', product_name: 'Producto', product_sku: 'A-1',
          quantity: 3, unit_price_cents: 100, line_total_cents: 300
        }]
      },
      metadata: {
        sale_id: 's1', status: 'completed', customer_id: null, customer_name: null,
        payment_method: null, notes: null, discount_cents: 0, tax_cents: 0,
        revision: 1, updated_at: '2026-12-18T12:00:00.000Z', cancelled_at: null,
        cancellation_reason: null
      }
    }],
    customers: [],
    settings: { currency: 'USD', locale: 'es-ES', time_zone: 'UTC', utc_offset_minutes: 0 },
    branches: [
      { id: 'main', name: 'Principal', active: true, created_at: '2026-12-18T12:00:00.000Z' },
      { id: 'branch-2', name: 'Secundaria', active: true, created_at: '2026-12-18T12:00:00.000Z' }
    ],
    stock_movements: [{
      id: 'm1', product_id: 'p1', branch_id: 'main', quantity_delta: -2,
      reason: 'venta', created_at: '2026-12-18T12:00:00.000Z'
    }],
    reservations: [{
      id: 'r1', product_id: 'p1', branch_id: 'main', quantity: 2,
      consumed_quantity: 1, status: 'active', sale_id: 's1',
      created_at: '2026-12-18T12:00:00.000Z', updated_at: '2026-12-18T12:00:00.000Z'
    }],
    reservation_consumptions: [{ reservation_id: 'r1', sale_id: 's1', quantity: 1 }],
    transfers: [{
      id: 't1', product_id: 'p1', from_branch_id: 'main', to_branch_id: 'branch-2',
      quantity: 1, status: 'pending', created_at: '2026-12-18T12:00:00.000Z', completed_at: null
    }]
  };
}

test('v3 se normaliza sin cambiar el documento generado', () => {
  const { backup } = buildSeedBackup({
    now: new Date('2026-12-18T12:00:00.000Z'), days: 1, secondaryCount: 0
  });
  assert.deepEqual(normalizeBackup(backup), backup);
});

test('v1/v2 convierten todas las cantidades y conservan el importe legacy', () => {
  const original = legacyBackup();
  const normalized = normalizeBackup(original);
  assert.equal(normalized.format_version, 3);
  assert.equal(normalized.products[0].stock_on_hand_milesimas, 4_000);
  assert.equal(normalized.products[0].stock_reserved_milesimas, 1_000);
  assert.equal(normalized.products[0].low_stock_threshold_milesimas, 2_000);
  assert.equal(normalized.sales[0].sale.lines[0].quantity_milesimas, 3_000);
  assert.equal(normalized.sales[0].sale.lines[0].line_total_cents, 300);
  assert.equal(normalized.stock_movements[0].quantity_delta_milesimas, -2_000);
  assert.equal(normalized.reservations[0].quantity_milesimas, 2_000);
  assert.equal(normalized.reservations[0].consumed_quantity_milesimas, 1_000);
  assert.equal(normalized.reservation_consumptions[0].quantity_milesimas, 1_000);
  assert.equal(normalized.transfers[0].quantity_milesimas, 1_000);
  assert.equal(original.products[0].stock_on_hand, 4, 'no muta el respaldo recibido');

  const withoutAdjustments = legacyBackup();
  delete withoutAdjustments.sales[0].metadata.discount_cents;
  delete withoutAdjustments.sales[0].metadata.tax_cents;
  const withDefaults = normalizeBackup(withoutAdjustments);
  assert.equal(withDefaults.sales[0].metadata.discount_cents, 0);
  assert.equal(withDefaults.sales[0].metadata.tax_cents, 0);
});

test('normaliza registros operativos sin exigir deleted_at en entradas legacy', () => {
  const original = legacyBackup();
  original.business_records = [{
    module: 'caja', id: 'cuadre-1', branch_id: 'main',
    data: { day: '2026-12-18', opening_cents: 0, expected_cents: 0, counted_cents: 0 },
    revision: 1, created_at: '2026-12-18T12:00:00.000Z', updated_at: '2026-12-18T12:00:00.000Z'
  }];
  const normalized = normalizeBackup(original);
  assert.equal(normalized.business_records[0].module, 'cuadre');
  assert.equal(Object.hasOwn(normalized.business_records[0], 'deleted_at'), false);
  assert.equal(original.business_records[0].module, 'caja', 'no muta el respaldo recibido');

  const invalid = legacyBackup();
  invalid.business_records = [{ ...normalized.business_records[0], deleted_at: 'no-es-fecha' }];
  assert.throws(() => normalizeBackup(invalid), /deleted_at/);
});

test('rechaza mezclas, camposlegacy en v3, subtotales incorrectos y overflow', () => {
  const mixed = legacyBackup();
  mixed.products[0].stock_on_hand_milesimas = 4_000;
  assert.throws(() => normalizeBackup(mixed), /mezcla/);

  const wrongVersion = legacyBackup();
  wrongVersion.format_version = 3;
  assert.throws(() => normalizeBackup(wrongVersion), /Backup v3/);

  const wrongTotal = legacyBackup();
  wrongTotal.sales[0].sale.lines[0].line_total_cents = 301;
  assert.throws(() => normalizeBackup(wrongTotal), /line_total_cents/);

  const wrongSaleTotal = legacyBackup();
  wrongSaleTotal.sales[0].sale.total_cents = 301;
  assert.throws(() => normalizeBackup(wrongSaleTotal), /total_cents/);

  const overflow = legacyBackup();
  overflow.products[0].stock_on_hand = Number.MAX_SAFE_INTEGER;
  assert.throws(() => normalizeBackup(overflow), /desborda/);
});

test('el importador SQLite persiste una copia v1 legacy en escala 3', async () => {
  const directory = await fs.mkdtemp(path.join(os.tmpdir(), 'vxp-backup-v1-'));
  const output = path.join(directory, 'legacy.db');
  try {
    const legacy = legacyBackup();
    legacy.format_version = 1;
    const result = await createSqliteSeed({ backup: legacy, output, secondaryCount: 0 });
    assert.equal(result.integrity, 'ok');
    const db = new DatabaseSync(output, { readOnly: true });
    try {
      assert.equal(db.prepare('PRAGMA user_version').get().user_version, 8);
      assert.equal(db.prepare('SELECT stock_on_hand FROM products WHERE id=?').get('p1').stock_on_hand, 4_000);
      assert.equal(db.prepare('SELECT quantity FROM sale_items WHERE id=?').get('l1').quantity, 3_000);
      assert.equal(db.prepare('SELECT line_total_cents FROM sale_items WHERE id=?').get('l1').line_total_cents, 300);
      assert.equal(db.prepare('SELECT quantity FROM stock_transfers WHERE id=?').get('t1').quantity, 1_000);
      assert.equal(db.prepare('PRAGMA integrity_check').get().integrity_check, 'ok');
      assert.deepEqual(db.prepare('PRAGMA foreign_key_check').all(), []);
    } finally {
      db.close();
    }
  } finally {
    await fs.rm(directory, { recursive: true, force: true });
  }
});
