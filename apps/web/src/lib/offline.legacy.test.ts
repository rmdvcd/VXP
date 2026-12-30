import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import {
  cachedGet,
  cachedPage,
  clearOfflineData,
  enqueueMutation,
  enqueueOperation,
  operationForSync,
  pendingOperations,
  setActiveBranch
} from './offline';
import { normalizeOfflineCache } from './legacy';
import type { Product, Sale, StockReservation, StockTransfer } from './types';

const timestamp = '2026-12-18T12:00:00.000Z';

function legacyProduct(id = 'p1', branch_id = 'main', stock = 4): Record<string, unknown> {
  return {
    id, branch_id, sku: `SKU-${id}`, name: `Producto ${id}`, category: null,
    price_cents: 100, standard_cost_cents: 50, stock_on_hand: stock,
    stock_reserved: 1, low_stock_threshold: 2, active: true, revision: 1,
    updated_at: timestamp
  };
}

function legacySale(productId = 'p1'): Record<string, unknown> {
  return {
    id: 's1', branch_id: 'main', total_cents: 300, revision: 1, created_at: timestamp,
    lines: [{
      id: 'l1', product_id: productId, product_name: 'Producto', product_sku: 'SKU-p1',
      quantity: 3, unit_price_cents: 100, line_total_cents: 300
    }]
  };
}

function legacyReservation(): Record<string, unknown> {
  return {
    id: 'r1', product_id: 'p1', branch_id: 'main', quantity: 2,
    consumed_quantity: 1, status: 'active', sale_id: 's1', created_at: timestamp,
    updated_at: timestamp
  };
}

function legacyTransfer(): Record<string, unknown> {
  return {
    id: 't1', product_id: 'p1', from_branch_id: 'main', to_branch_id: 'branch-b',
    quantity: 1, status: 'pending', created_at: timestamp, completed_at: null
  };
}

function writeCache(key: string, product: Record<string, unknown>): void {
  localStorage.setItem(key, JSON.stringify({
    products: [product], sales: [legacySale(String(product.id))], saleDetails: null,
    reservations: [legacyReservation()], transfers: [legacyTransfer()],
    reservationConsumptions: [{ reservation_id: 'r1', sale_id: 's1', quantity: 1 }],
    lowStock: null, pages: {
      '/api/products?limit=50&offset=0': { items: [product], total: 1 }
    }
  }));
}

describe('compatibilidad offline legacy por sucursal', () => {
  beforeEach(() => {
    localStorage.clear();
    setActiveBranch('main');
  });
  afterEach(() => clearOfflineData());

  it('convierte caché, páginas, ventas y reservas sin doble escala', () => {
    writeCache('vxp.offline.cache', legacyProduct());
    const products = cachedGet('/api/products', 'test') as Product[];
    expect(products[0]).toMatchObject({
      stock_on_hand_milesimas: 4_000,
      stock_reserved_milesimas: 1_000,
      low_stock_threshold_milesimas: 2_000
    });
    expect('stock_on_hand' in products[0]).toBe(false);
    // Una segunda lectura no vuelve a multiplicar los valores ya migrados.
    expect((cachedGet('/api/products', 'test') as Product[])[0].stock_on_hand_milesimas).toBe(4_000);

    const sales = cachedGet('/api/sales', 'test') as Sale[];
    expect(sales[0].lines[0]).toMatchObject({ quantity_milesimas: 3_000, line_total_cents: 300 });
    const reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations[0]).toMatchObject({ quantity_milesimas: 2_000, consumed_quantity_milesimas: 1_000 });
    const transfers = cachedGet('/api/stock/transfers', 'test') as StockTransfer[];
    expect(transfers[0].quantity_milesimas).toBe(1_000);
    expect(cachedPage('/api/products?limit=50&offset=0', 'test')?.items[0]).toMatchObject({
      stock_on_hand_milesimas: 4_000
    });
    const stored = JSON.parse(localStorage.getItem('vxp.offline.cache') || '{}');
    expect(stored.products[0].stock_on_hand).toBeUndefined();
    expect(stored.products[0].stock_on_hand_milesimas).toBe(4_000);
  });

  it('no comparte una caché legacy entre main y otra sucursal', () => {
    writeCache('vxp.offline.cache', legacyProduct('main-product', 'main', 4));
    writeCache('vxp.offline.cache.branch-b', legacyProduct('other-product', 'branch-b', 7));
    expect((cachedGet('/api/products', 'test') as Product[])[0].id).toBe('main-product');
    setActiveBranch('branch-b');
    const other = cachedGet('/api/products', 'test') as Product[];
    expect(other).toHaveLength(1);
    expect(other[0]).toMatchObject({ id: 'other-product', stock_on_hand_milesimas: 7_000 });
    setActiveBranch('main');
    expect((cachedGet('/api/products', 'test') as Product[])[0].id).toBe('main-product');
  });

  it('valida el total offline y completa ajustes legacy ausentes', () => {
    const detail = {
      sale: legacySale(),
      metadata: { sale_id: 's1', status: 'completed' }
    };
    const normalized = normalizeOfflineCache({ saleDetails: [detail] });
    const details = normalized.value.saleDetails as Array<Record<string, unknown>>;
    expect(details[0]).toMatchObject({
      metadata: { discount_cents: 0, tax_cents: 0 }
    });

    const inconsistent = structuredClone(detail);
    inconsistent.sale.total_cents = 301;
    expect(() => normalizeOfflineCache({ saleDetails: [inconsistent] })).toThrow(/total_cents/);
  });

  it('conserva la sucursal explícita al encolar y aplicar una mutación', () => {
    const operation = enqueueOperation('POST', '/api/products', {
      sku: 'B-1', name: 'Producto B', price_cents: 100,
      stock_on_hand_milesimas: 7_000, low_stock_threshold_milesimas: 2_000,
      codigo_barras: '750000000000001'
    }, 'other-operation', 'branch-b');

    expect(pendingOperations('main')).toHaveLength(0);
    expect(pendingOperations('branch-b')).toEqual([operation]);
    enqueueMutation(operation, 'branch-b');
    expect((cachedGet('/api/products', 'test', 'branch-b') as Product[])[0]).toMatchObject({
      id: 'other-operation', branch_id: 'branch-b', stock_on_hand_milesimas: 7_000
    });
    expect(cachedGet('/api/products', 'test', 'main')).toBeUndefined();
  });

  it('normaliza operaciones legacy y conserva la sucursal de cada cola', () => {
    localStorage.setItem('vxp.offline.queue', JSON.stringify([
      {
        id: 'product-op', method: 'POST', path: '/api/products', createdAt: timestamp,
        body: { sku: 'A-1', name: 'Producto', price_cents: 100, stock_on_hand: 4, low_stock_threshold: 2 }
      },
      {
        id: 'stock-op', method: 'POST', path: '/api/products/p1/stock', createdAt: timestamp,
        body: { delta: -2, reason: 'Ajuste', expected_revision: 1 }
      },
      {
        id: 'sale-op', method: 'POST', path: '/api/sales', createdAt: timestamp,
        body: { lines: [{ product_id: 'p1', quantity: 3, unit_price_cents: 100 }] }
      }
    ]));
    const operations = pendingOperations('main');
    expect(operations[0]).toMatchObject({
      branchId: 'main',
      body: { stock_on_hand_milesimas: 4_000, low_stock_threshold_milesimas: 2_000 }
    });
    expect(operationForSync(operations[1]).body).toMatchObject({ delta_milesimas: -2_000 });
    const saleBody = operationForSync(operations[2]).body as { lines: Array<Record<string, unknown>> };
    expect(saleBody.lines[0]).toMatchObject({ quantity_milesimas: 3_000 });

    setActiveBranch('branch-b');
    localStorage.setItem('vxp.offline.queue.branch-b', JSON.stringify([{
      id: 'other-op', method: 'POST', path: '/api/products', createdAt: timestamp,
      body: { sku: 'B-1', name: 'Otro', price_cents: 100, stock_on_hand: 7, low_stock_threshold: 2 }
    }]));
    const other = pendingOperations('branch-b')[0];
    expect(other.branchId).toBe('branch-b');
    expect(operationForSync(other).body).toMatchObject({ stock_on_hand_milesimas: 7_000 });
  });
});
