import test from 'node:test';
import assert from 'node:assert/strict';
import { buildSeedBackup, makeSecondaryUsers } from './seed-data.mjs';

const reference = new Date('2026-12-18T12:00:00.000Z');

function generate(options = {}) {
  return buildSeedBackup({ now: reference, days: 730, secondaryCount: 5, ...options });
}

test('genera dos años de historial con cinco secundarias', () => {
  const { backup, stats, secondaryUsers } = generate();
  assert.equal(stats.days, 730);
  assert.equal(stats.secondaryInstances, 5);
  assert.equal(stats.secondaryUsers, 5);
  assert.equal(secondaryUsers.length, 5);
  assert.deepEqual(secondaryUsers.map((user) => user.username), [
    'secundaria-01', 'secundaria-02', 'secundaria-03', 'secundaria-04', 'secundaria-05'
  ]);
  assert.ok(secondaryUsers.every((user) => user.role === 'operator'));
  assert.ok(stats.sales > 1000, `se generaron solo ${stats.sales} ventas`);
  assert.equal(stats.skippedSales, 0);
  assert.ok(stats.cancelledSales > 0);
  assert.equal(backup.format_version, 1);
  assert.equal(backup.sales.length, stats.sales);
  assert.equal(backup.purchase_orders.length, stats.purchaseOrders);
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
  const supplierIds = new Set(backup.suppliers.map((contact) => contact.id));
  assert.ok(backup.products.every((product) => product.stock_on_hand >= 0));
  for (const detail of backup.sales) {
    const { sale, metadata } = detail;
    assert.ok(sale.lines.length > 0);
    const subtotal = sale.lines.reduce((sum, line) => {
      assert.ok(productIds.has(line.product_id));
      assert.ok(line.quantity > 0);
      assert.equal(line.line_total_cents, line.quantity * line.unit_price_cents);
      return sum + line.line_total_cents;
    }, 0);
    assert.equal(sale.total_cents, Math.max(0, subtotal + metadata.tax_cents - metadata.discount_cents));
    if (metadata.customer_id) assert.ok(customerIds.has(metadata.customer_id));
  }
  for (const order of backup.purchase_orders) {
    assert.ok(supplierIds.has(order.supplier_id));
    assert.equal(order.total_cents, order.lines.reduce((sum, line) => sum + line.line_total_cents, 0));
    for (const line of order.lines) {
      assert.ok(productIds.has(line.product_id));
      assert.equal(line.line_total_cents, line.quantity * line.unit_price_cents);
      assert.ok(line.received_quantity >= 0 && line.received_quantity <= line.quantity);
    }
  }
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
  assert.ok(backup.products.every((product) => product.stock_on_hand >= 0));
  assert.throws(() => makeSecondaryUsers(-1), /mayor o igual/);
});
