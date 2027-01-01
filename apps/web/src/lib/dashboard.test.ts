import { describe, expect, it } from 'vitest';
import { buildDashboardModel, type DashboardSale } from './dashboard';
import type { Product, Sale, SaleMetadata } from './types';

const now = Date.parse('2026-12-18T12:00:00Z');

function product(id: string, overrides: Partial<Product> = {}): Product {
  return {
    id, sku: id.toUpperCase(), name: `Producto ${id}`, category: 'Bebidas', price_cents: 1250,
    standard_cost_cents: 50, stock_on_hand_milesimas: 10_000, stock_reserved_milesimas: 2_000,
    low_stock_threshold_milesimas: 1_000, active: true, revision: 1, updated_at: '2026-12-18T00:00:00Z', ...overrides
  };
}

function metadata(sale: Sale, overrides: Partial<SaleMetadata> = {}): SaleMetadata {
  return {
    sale_id: sale.id, status: 'completed', customer_id: null, customer_name: null,
    payment_method: 'efectivo', notes: null, discount_cents: 0, tax_cents: 0,
    revision: sale.revision, updated_at: sale.created_at, cancelled_at: null, cancellation_reason: null, ...overrides
  };
}

function sale(id: string, total: number, quantity: number, created_at: string): Sale {
  return {
    id, total_cents: total, revision: 1, created_at,
    lines: [{ id: `${id}-line`, product_id: 'a', product_name: 'Café', quantity_milesimas: quantity, unit_price_cents: 1250, line_total_cents: total }]
  };
}

function detail(id: string, total: number, quantity: number, created_at: string, overrides: Partial<SaleMetadata> = {}): DashboardSale {
  const value = sale(id, total, quantity, created_at);
  return { sale: value, metadata: metadata(value, overrides), seller_name: 'Ana' };
}

describe('dashboard comercial', () => {
  it('agrega los cinco gráficos y las últimas operaciones sin contar canceladas', () => {
    const current = detail('sale-1', 2500, 2000, '2026-12-18T10:00:00Z', { customer_id: 'c1', customer_name: 'Cliente Uno' });
    const transfer = detail('sale-2', 1250, 1000, '2026-12-17T10:00:00Z', { payment_method: 'transferencia' });
    const cancelledValue = sale('sale-3', 9000, 1000, '2026-12-18T11:00:00Z');
    const cancelled = { sale: cancelledValue, metadata: metadata(cancelledValue, { status: 'cancelled', cancelled_at: createdAt(cancelledValue) }) };
    const model = buildDashboardModel([current, transfer, cancelled], [product('a')], 30, now);

    expect(model.salesCount).toBe(2);
    expect(model.revenue).toBe(3750);
    expect(model.profit).toBe(3600);
    expect(model.recent).toHaveLength(2);
    expect(model.payments.map((slice) => slice.label)).toEqual(['efectivo', 'transferencia']);
    expect(model.inventory).toHaveLength(1);
    expect(model.inventory[0].value).toBe(8);
    expect(model.mostSold[0].quantity).toBe(3);
    expect(model.customers[0].name).toBe('Cliente Uno');
    expect(model.employees[0].name).toBe('Ana');
  });

  it('ordena los días cronológicamente aunque el formato sea DD/MM', () => {
    const november = detail('sale-november', 1000, 1000, '2026-11-30T10:00:00Z');
    const december = detail('sale-december', 2000, 1000, '2026-12-01T10:00:00Z');
    const model = buildDashboardModel([december, november], [product('a')], 30, now);

    expect(model.salesByDay).toEqual([
      { label: '30/11', value: 1000 },
      { label: '01/12', value: 2000 }
    ]);
    expect(model.profitByDay.map((point) => point.label)).toEqual(['30/11', '01/12']);
  });

  it('respeta el período y no inventa ganancia cuando el reporte no expose coste', () => {
    const old = detail('old', 1000, 1000, '2026-11-01T10:00:00Z');
    const model = buildDashboardModel([old], [product('a')], 7, now);
    expect(model.salesCount).toBe(0);
    expect(model.recent).toEqual([]);

    const fallback = buildDashboardModel([], [], 30, now, {
      from_ms: 0, to_ms: now, sales_count: 4, total_cents: 4000, average_ticket_cents: 1000,
      days: [{ day: '2026-12-18', sales_count: 4, total_cents: 4000 }], top_products: []
    });
    expect(fallback.revenue).toBe(4000);
    expect(fallback.profitByDay).toEqual([]);
    expect(fallback.reportRanking).toBe(false);
    expect(fallback.leastSold).toEqual([]);
  });

  it('no convierte un costo ausente en ganancia cero ni inventa rankings complementarios', () => {
    const current = detail('sale-cost', 2500, 2000, '2026-12-18T10:00:00Z');
    const model = buildDashboardModel([current], [product('a', { standard_cost_cents: undefined })], 30, now, {
      from_ms: 0, to_ms: now, sales_count: 1, total_cents: 2500, average_ticket_cents: 2500,
      days: [{ day: '2026-12-18', sales_count: 1, total_cents: 2500 }],
      top_products: [{ product_id: 'a', product_name: 'Café', quantity_milesimas: 2000, total_cents: 2500 }]
    });
    expect(model.profitByDay).toEqual([]);
    expect(model.mostProfitable).toEqual([]);
    expect(model.leastProfitable).toEqual([]);
    expect(model.mostSold[0].profit).toBeNull();
    expect(model.profitEstimated).toBe(true);

    const aggregate = buildDashboardModel([], [], 30, now, {
      from_ms: 0, to_ms: now, sales_count: 1, total_cents: 2500, average_ticket_cents: 2500,
      days: [{ day: '2026-12-18', sales_count: 1, total_cents: 2500 }],
      top_products: [{ product_id: 'a', product_name: 'Café', quantity_milesimas: 2000, total_cents: 2500 }]
    });
    expect(aggregate.reportRanking).toBe(true);
    expect(aggregate.leastSold).toEqual([]);
    expect(aggregate.mostSold[0].profit).toBeNull();
  });

  it('usa el redondeo entero del servidor para costos y subtotales fraccionarios', () => {
    const current = detail('sale-rounding', 15, 580, '2026-12-18T10:00:00Z');
    current.sale.lines[0].unit_price_cents = 25;
    current.sale.lines[0].line_total_cents = 15;
    const model = buildDashboardModel([current], [product('a', {
      price_cents: 25, standard_cost_cents: 25
    })], 30, now);

    expect(model.profit).toBe(0);
    expect(model.mostSold[0].revenue).toBe(15);
    expect(model.mostSold[0].profit).toBe(0);

    current.sale.lines[0].line_total_cents = Number.NaN;
    const fallback = buildDashboardModel([current], [product('a', {
      price_cents: 25, standard_cost_cents: 25
    })], 30, now);
    expect(fallback.mostSold[0].revenue).toBe(15);
    expect(fallback.profit).toBe(0);
  });

  it('no presenta rentabilidad parcial como si tuviera costos de todas las ventas', () => {
    const known = detail('sale-known', 1000, 1000, '2026-12-17T10:00:00Z');
    known.sale.lines[0].product_id = 'b';
    known.sale.lines[0].product_name = 'Pan';
    const unknown = detail('sale-unknown', 2500, 2000, '2026-12-18T10:00:00Z');
    const model = buildDashboardModel([known, unknown], [
      product('a', { standard_cost_cents: undefined }), product('b')
    ], 30, now);
    expect(model.profitByDay).toHaveLength(1);
    expect(model.profitEstimated).toBe(true);
    expect(model.mostProfitable).toEqual([]);
    expect(model.leastProfitable).toEqual([]);
  });

  it('valoriza el inventario con el redondeo entero por producto', () => {
    const model = buildDashboardModel([], [product('a', {
      price_cents: 25,
      stock_on_hand_milesimas: 580,
      stock_reserved_milesimas: 0
    })], 30, now);

    expect(model.inventoryValue).toBe(15);
    expect(model.inventory[0].value).toBe(0.58);
  });

  it('omite categorías vacías y productos inactivos del anillo de inventario', () => {
    const model = buildDashboardModel([], [
      product('a', { category: null }),
      product('b', { active: false, category: 'Comida' }),
      product('c', { category: 'Comida', stock_on_hand_milesimas: 0 })
    ], 30, now);
    expect(model.inventory).toEqual([]);
    expect(model.inventoryValue).toBeGreaterThan(0);
  });
});

function createdAt(value: Sale): string { return value.created_at; }
