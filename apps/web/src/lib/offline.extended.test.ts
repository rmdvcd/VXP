import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  applySyncChanges,
  cacheGet,
  cachedGet,
  clearOfflineData,
  isSaleCancelled,
  rememberSaleId
} from './offline';
import type { BusinessRecord, Contact, Product, Sale, SaleDetail, StockMovement, SyncChanges } from './types';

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

  it('normalizes legacy movement quantities without requiring trash fields', () => {
    const legacyMovement = {
      id: 'movement-1', product_id: product.id, branch_id: 'main', quantity_delta: -2,
      reason: 'Ajuste', created_at: sale.created_at
    };
    applySyncChanges({
      products: [], sales: [], server_time_ms: Date.now(), stock_movements: [legacyMovement]
    } as unknown as SyncChanges, 'test', true);
    const stored = JSON.parse(localStorage.getItem('vxp.offline.cache') || '{}');
    expect(stored.stockMovements).toHaveLength(1);
    expect(stored.stockMovements[0]).toMatchObject({ quantity_delta_milesimas: -2000 });
    expect(stored.stockMovements[0].quantity_delta).toBeUndefined();
    expect(stored.stockMovements[0].deleted_at).toBeUndefined();
  });

  it('invalidates a tombstone before restoring only authorized trash details', () => {
    applySyncChanges(changes({ products: [product] }), 'test', true);
    const tombstone = { entity_type: 'product', entity_id: product.id };
    applySyncChanges({ products: [], sales: [], server_time_ms: Date.now(), tombstones: [tombstone] }, 'test');
    expect(JSON.parse(localStorage.getItem('vxp.offline.cache') || '{}').products).toEqual([]);

    const trashed = { ...product, active: false };
    applySyncChanges(changes({ products: [trashed], sales: [], tombstones: [tombstone] }), 'test', true);
    expect(JSON.parse(localStorage.getItem('vxp.offline.cache') || '{}').products).toEqual([trashed]);
    expect(cachedGet('/api/products', 'test')).toEqual([]);
  });

  it('merges business records by module and id without crossing branches', () => {
    const record = (module: BusinessRecord['module'], branch_id: string, total: number): BusinessRecord => ({
      module, id: 'shared-id', branch_id, data: { total }, revision: 1,
      created_at: sale.created_at, updated_at: sale.created_at, deleted_at: null
    });
    applySyncChanges(changes({
      business_records: [record('cuadre', 'main', 1), record('contabilidad', 'main', 2), record('cuadre', 'branch-b', 9)]
    }), 'test', true);
    applySyncChanges(changes({ business_records: [record('cuadre', 'main', 3)] }), 'test');
    const stored = JSON.parse(localStorage.getItem('vxp.offline.cache') || '{}');
    expect(stored.businessRecords).toHaveLength(2);
    expect(stored.businessRecords.find((item: BusinessRecord) => item.module === 'cuadre').data.total).toBe(3);
    expect(stored.businessRecords.find((item: BusinessRecord) => item.module === 'contabilidad').data.total).toBe(2);
  });

  it('reads active operational collections without presenting partial trash as complete', () => {
    const movement: StockMovement = {
      id: 'movement-active', product_id: product.id, branch_id: 'main', quantity_delta_milesimas: -1000,
      reason: 'Ajuste', created_at: sale.created_at, deleted_at: null
    };
    const record: BusinessRecord = {
      module: 'cuadre', id: 'record-active', branch_id: 'main', data: { total: 1 }, revision: 1,
      created_at: sale.created_at, updated_at: sale.created_at, deleted_at: null
    };
    applySyncChanges(changes({ stock_movements: [movement], business_records: [record] }), 'test', true);
    expect(cachedGet('/api/movements', 'test')).toEqual([movement]);
    expect(cachedGet('/api/movements?include_deleted=true', 'test')).toBeUndefined();
    expect(cachedGet('/api/business/cuadre', 'test')).toEqual([record]);
    expect(cachedGet('/api/business/cuadre?include_deleted=true', 'test')).toBeUndefined();

    const trashedMovement = { ...movement, id: 'movement-trashed', deleted_at: sale.created_at };
    const trashedRecord = { ...record, id: 'record-trashed', deleted_at: sale.created_at };
    cacheGet('/api/movements?include_deleted=true', [movement, trashedMovement], 'test');
    cacheGet('/api/business/cuadre?include_deleted=true', [record, trashedRecord], 'test');
    expect(cachedGet('/api/movements?include_deleted=true', 'test')).toEqual([movement, trashedMovement]);
    expect(cachedGet('/api/business/cuadre?include_deleted=true', 'test')).toEqual([record, trashedRecord]);

    applySyncChanges({
      products: [], sales: [], server_time_ms: Date.now(), stock_movements: [], business_records: [],
      tombstones: [
        { entity_type: 'stock_movement', entity_id: trashedMovement.id },
        { entity_type: 'business:cuadre', entity_id: trashedRecord.id }
      ]
    }, 'test');
    expect(cachedGet('/api/movements', 'test')).toEqual([movement]);
    expect(cachedGet('/api/business/cuadre', 'test')).toEqual([record]);
    expect(cachedGet('/api/movements?include_deleted=true', 'test')).toBeUndefined();
    expect(cachedGet('/api/business/cuadre?include_deleted=true', 'test')).toBeUndefined();
  });
});
