import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  applySyncChanges,
  cacheGet,
  cachedGet,
  clearOfflineData,
  isSaleCancelled,
  rememberSaleId
} from './offline';
import type { Contact, Product, Sale, SaleDetail, SyncChanges } from './types';

const product: Product = {
  id: 'product-1', sku: 'A-1', name: 'Producto', category: null,
  price_cents: 1000, stock_on_hand_milesimas: 5000, stock_reserved_milesimas: 0,
  low_stock_threshold_milesimas: 2000, active: true, revision: 1,
  updated_at: '2026-12-18T12:00:00Z'
};

const sale: Sale = {
  id: 'sale-1', lines: [{
    id: 'line-1', product_id: product.id, quantity_milesimas: 1000,
    unit_price_cents: 1000, line_total_cents: 1000
  }], total_cents: 1000, revision: 1, created_at: new Date().toISOString()
};

function detail(status: 'completed' | 'cancelled'): SaleDetail {
  return {
    sale,
    metadata: {
      sale_id: sale.id, status, customer_id: null, payment_method: null,
      notes: null, discount_cents: 0, tax_cents: 0, revision: 1,
      updated_at: sale.created_at, cancelled_at: status === 'cancelled' ? sale.created_at : null,
      cancellation_reason: status === 'cancelled' ? 'Prueba' : null
    }
  };
}

function changes(overrides: Partial<SyncChanges> = {}): SyncChanges {
  return { products: [product], sales: [sale], server_time_ms: Date.now(), ...overrides };
}

describe('extended offline synchronization', () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => clearOfflineData());

  it('excludes cancelled sales from the derived summary and exposes their detail', () => {
    applySyncChanges(changes({ sale_details: [detail('cancelled')] }), 'test', true);
    expect(isSaleCancelled(sale.id)).toBe(true);
    expect(cachedGet(`/api/sales/${sale.id}`, 'test')).toEqual(detail('cancelled'));
    expect(cachedGet('/api/reports/summary', 'test')).toMatchObject({
      sales_today: 0,
      revenue_today_cents: 0
    });
  });

  it('merges an incremental response without discarding the existing history', () => {
    applySyncChanges(changes({ sale_details: [detail('completed')] }), 'test', true);
    const otherProduct = { ...product, id: 'product-2', sku: 'A-2' };
    applySyncChanges(changes({ products: [otherProduct], sales: [] }), 'test');
    expect(cachedGet('/api/products', 'test')).toHaveLength(2);
    expect(cachedGet('/api/sales', 'test')).toHaveLength(1);
    expect(isSaleCancelled(sale.id)).toBe(false);
  });

  it('deduplicates a confirmed sale without marking a partial history complete', () => {
    const localSale = { ...sale, id: 'local-sale' };
    const serverSale = { ...sale, id: 'server-sale' };
    cacheGet('/api/products', [product], 'test');
    applySyncChanges(changes({ sales: [localSale] }), 'test');
    rememberSaleId(localSale.id, serverSale);
    expect(cachedGet('/api/sales', 'test')).toEqual([serverSale]);
    expect(cachedGet('/api/reports/summary', 'test')).toBeUndefined();
  });

  it('does not present an active-only contact list as including archived contacts', () => {
    const contact: Contact = {
      id: 'customer-1', name: 'Cliente', email: null, phone: null,
      active: true, revision: 1, updated_at: sale.created_at
    };
    applySyncChanges(changes({ customers: [contact] }), 'test', true);
    cacheGet('/api/customers', [contact], 'test');
    expect(cachedGet('/api/customers', 'test')).toEqual([contact]);
    expect(cachedGet('/api/customers?include_inactive=true', 'test')).toBeUndefined();
  });
});
