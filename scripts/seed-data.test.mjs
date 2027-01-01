import test from 'node:test';
import assert from 'node:assert/strict';
import { buildSeedBackup, DEMO_PASSWORD, makeSecondaryUsers } from './seed-data.mjs';

const reference = new Date('2026-12-18T12:00:00.000Z');

function generate(options = {}) {
  return buildSeedBackup({ now: reference, days: 730, secondaryCount: 5, ...options });
}

function expectedSubtotal(unitPriceCents, quantityMilesimas) {
  return Number((BigInt(unitPriceCents) * BigInt(quantityMilesimas) + 500n) / 1000n);
}

test('genera dos años de historial con cinco secundarias', () => {
  const { backup, stats, secondaryUsers } = generate();
  assert.equal(stats.days, 730);
  assert.equal(stats.secondaryInstances, 5);
  assert.equal(stats.secondaryUsers, 5);
  assert.equal(secondaryUsers.length, 5);
  assert.equal(DEMO_PASSWORD, '1234');
  assert.ok(secondaryUsers.every((user) => user.password === DEMO_PASSWORD));
  assert.deepEqual(secondaryUsers.map((user) => user.username), [
    'secundaria-01', 'secundaria-02', 'secundaria-03', 'secundaria-04', 'secundaria-05'
  ]);
  assert.ok(secondaryUsers.every((user) => user.role === 'vendedor'));
  assert.ok(secondaryUsers.every((user) =>
    JSON.stringify(user.capabilities) === JSON.stringify([
      'panel_read', 'inventory_read', 'movements_read', 'sales_write', 'reports_read', 'customers_read'
    ])
  ));
  assert.ok(stats.sales > 1000, `se generaron solo ${stats.sales} ventas`);
  assert.equal(stats.skippedSales, 0);
  assert.ok(stats.cancelledSales > 0);
  assert.equal(backup.format_version, 3);
  assert.equal(backup.sales.length, stats.sales);
  assert.equal(backup.branches.length, 2);
  assert.equal(backup.reservations.length, 0);
  assert.equal(backup.transfers.length, 0);
});

test('todas las fechas quedan dentro del rango y hay actividad reciente', () => {
  const { backup, stats } = generate();
  const from = Date.parse(stats.from);
  const to = Date.parse(stats.to);
  const dates = backup.sales.map((detail) => Date.parse(detail.sale.created_at));
  assert.ok(dates.every((date) => date >= from && date <= to));
  assert.ok(dates.some((date) => date >= to - 7 * 86_400_000));
  for (const detail of backup.sales) {
    const metadata = detail.metadata;
    if (metadata.status === 'cancelled') {
      assert.ok(metadata.cancelled_at);
      assert.ok(metadata.cancellation_reason);
      assert.ok(Date.parse(metadata.cancelled_at) >= Date.parse(detail.sale.created_at));
      assert.ok(Date.parse(metadata.cancelled_at) <= to);
    } else {
      assert.equal(metadata.status, 'completed');
      assert.equal(metadata.cancelled_at, null);
    }
  }
});

test('mantiene referencias, totales y existencias válidas', () => {
  const { backup } = generate();
  const productIds = new Set(backup.products.map((product) => product.id));
  const customerIds = new Set(backup.customers.map((contact) => contact.id));
  const branchIds = new Set(backup.branches.map((branch) => branch.id));
  assert.ok(backup.products.every((product) => product.stock_on_hand_milesimas >= 0));
  assert.ok(backup.products.every((product) => product.codigo_barras === null || typeof product.codigo_barras === 'string'));
  assert.ok(backup.products.every((product) => branchIds.has(product.branch_id)));
  assert.ok(backup.customers.every((customer) => branchIds.has(customer.branch_id)));
  assert.ok(backup.sales.every((detail) => branchIds.has(detail.sale.branch_id)));
  for (const detail of backup.sales) {
    const { sale, metadata } = detail;
    assert.ok(sale.lines.length > 0);
    const subtotal = sale.lines.reduce((sum, line) => {
      assert.ok(productIds.has(line.product_id));
      assert.ok(line.quantity_milesimas > 0);
      assert.equal(line.line_total_cents, expectedSubtotal(line.unit_price_cents, line.quantity_milesimas));
      assert.equal(line.product_codigo_barras, backup.products.find((product) => product.id === line.product_id).codigo_barras);
      return sum + line.line_total_cents;
    }, 0);
    assert.equal(sale.total_cents, Math.max(0, subtotal + metadata.tax_cents - metadata.discount_cents));
    if (metadata.customer_id) assert.ok(customerIds.has(metadata.customer_id));
  }

});

test('usa el contrato de milésimas y conserva fracciones en el historial', () => {
  const { backup } = generate();
  const lines = backup.sales.flatMap((detail) => detail.sale.lines);
  assert.ok(lines.some((line) => line.quantity_milesimas % 1000 !== 0));
  assert.ok(backup.products.every((product) =>
    Number.isSafeInteger(product.stock_on_hand_milesimas) &&
    Number.isSafeInteger(product.stock_reserved_milesimas) &&
    Number.isSafeInteger(product.low_stock_threshold_milesimas)
  ));
  assert.ok(lines.every((line) => !('quantity' in line)));
});

test('la generación es determinista para una fecha y semilla iguales', () => {
  const first = generate();
  const second = generate();
  assert.deepEqual(first.backup, second.backup);
  assert.deepEqual(first.stats, second.stats);
});

test('admite rangos cortos y cero secundarias sin fechas inválidas', () => {
  const { backup, stats } = generate({ days: 1, secondaryCount: 0, now: new Date('2026-12-18T00:00:00.000Z') });
  assert.equal(stats.secondaryUsers, 0);
  assert.ok(backup.sales.every((detail) => {
    const date = Date.parse(detail.sale.created_at);
    return date >= Date.parse(stats.from) && date <= Date.parse(stats.to);
  }));
  assert.ok(backup.products.every((product) => product.stock_on_hand_milesimas >= 0));
  assert.throws(() => makeSecondaryUsers(-1), /mayor o igual/);
});
