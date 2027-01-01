import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import {
  applySyncChanges,
  cacheGet,
  cachedGet,
  clearOfflineData,
  enqueueMutation,
  enqueueOperation,
  flushPendingOperations,
  operationForSync,
  pendingOperations,
  rememberProductId,
  rememberReservationId,
  rememberTransferId,
  setActiveBranch
} from './offline';
import { canReleaseReservation } from './inventory';
import type { Product, Sale, StockReservation, StockTransfer } from './types';

const productA: Product = {
  id: 'product-a', sku: 'A-1', name: 'Producto A', category: null,
  price_cents: 1000, stock_on_hand_milesimas: 10000, stock_reserved_milesimas: 0,
  low_stock_threshold_milesimas: 2000, active: true, revision: 1,
  updated_at: '2026-12-18T12:00:00Z'
};
const productB: Product = {
  ...productA, id: 'product-b', sku: 'B-1', name: 'Producto B', stock_on_hand_milesimas: 8000
};

function mutate(method: 'POST' | 'PUT' | 'DELETE', path: string, body: Record<string, unknown> = {}): unknown {
  const operation = enqueueOperation(method, path, body);
  return enqueueMutation(operation);
}

describe('inventario offline y reservas', () => {
  beforeEach(() => {
    localStorage.clear();
    clearOfflineData();
    cacheGet('/api/products', [productA, productB], 'test');
  });

  afterEach(() => clearOfflineData());

  it('consume solo las reservas del producto, usa el precio del catálogo y revierte al cancelar', () => {
    const reservationA = mutate('POST', '/api/products/product-a/reservations', {
      quantity_milesimas: 4000, expected_revision: 1
    }) as StockReservation;
    mutate('POST', '/api/products/product-b/reservations', { quantity_milesimas: 2000, expected_revision: 1 });

    const sale = mutate('POST', '/api/sales', {
      lines: [{ product_id: 'product-a', quantity_milesimas: 3000, unit_price_cents: 1 }]
    }) as Sale;
    expect(sale.total_cents).toBe(3000);
    expect(sale.lines[0].unit_price_cents).toBe(1000);

    let products = cachedGet('/api/products', 'test') as Product[];
    expect(products.find((item) => item.id === 'product-a')).toMatchObject({
      stock_on_hand_milesimas: 7000, stock_reserved_milesimas: 1000, revision: 3
    });
    expect(products.find((item) => item.id === 'product-b')).toMatchObject({
      stock_on_hand_milesimas: 8000, stock_reserved_milesimas: 2000, revision: 2
    });
    let reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations.find((item) => item.id === reservationA.id)).toMatchObject({
      consumed_quantity_milesimas: 3000, status: 'active', sale_id: null
    });
    expect(reservations.find((item) => item.product_id === 'product-b')).toMatchObject({
      consumed_quantity_milesimas: 0, status: 'active'
    });

    const cancelled = mutate('POST', `/api/sales/${sale.id}/cancel`, {
      expected_revision: 1, reason: 'Error de prueba'
    }) as { metadata: { status: string } };
    expect(cancelled.metadata.status).toBe('cancelled');
    products = cachedGet('/api/products', 'test') as Product[];
    expect(products.find((item) => item.id === 'product-a')).toMatchObject({
      stock_on_hand_milesimas: 10000, stock_reserved_milesimas: 4000
    });
    reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations.find((item) => item.id === reservationA.id)).toMatchObject({
      consumed_quantity_milesimas: 0, status: 'active', sale_id: null
    });
  });

  it('resuelve IDs temporales de reservas y transferencias antes de reenviar', () => {
    const reservation = mutate('POST', '/api/products/product-a/reservations', {
      quantity_milesimas: 1000, expected_revision: 1
    }) as StockReservation;
    rememberReservationId(reservation.id, 'server-reservation');
    const release = enqueueOperation('DELETE', `/api/reservations/${reservation.id}`, {});
    expect(operationForSync(release).path).toBe('/api/reservations/server-reservation');

    const transfer = mutate('POST', '/api/stock/transfers', {
      product_id: 'product-a', to_branch_id: 'branch-b', quantity_milesimas: 1000, expected_revision: 2
    }) as StockTransfer;
    rememberTransferId(transfer.id, 'server-transfer');
    const complete = enqueueOperation('POST', `/api/stock/transfers/${transfer.id}/complete`, {
      expected_revision: 3
    });
    expect(operationForSync(complete).path).toBe('/api/stock/transfers/server-transfer/complete');
  });


  it('resuelve IDs codificados sin duplicar segmentos al reenviar', () => {
    rememberProductId('local/1', 'server/1');
    const operation = enqueueOperation('POST', '/api/products/local%2F1/stock', {
      delta_milesimas: 1000, reason: 'Ajuste', expected_revision: 1
    });

    expect(operationForSync(operation).path).toBe('/api/products/server%2F1/stock');
  });

  it('aisla las cachés por sucursal y conserva main al sincronizar registros legacy', () => {
    const mainProduct = { ...productA, branch_id: 'main' };
    const otherProduct = { ...productA, id: 'product-other', branch_id: 'branch-b' };
    cacheGet('/api/products', [mainProduct], 'test');
    setActiveBranch('branch-b');
    cacheGet('/api/products', [otherProduct], 'test');
    expect(cachedGet('/api/products', 'test')).toEqual([otherProduct]);

    applySyncChanges({
      products: [{ ...productB, branch_id: undefined }],
      sales: [], server_time_ms: Date.now()
    }, 'test', true);
    expect(cachedGet('/api/products', 'test')).toEqual([]);
    setActiveBranch('main');
    expect(cachedGet('/api/products', 'test')).toEqual([mainProduct]);
  });

  it('filtra reservas y consumos de una respuesta amplia por sucursal', () => {
    const reservation = (id: string, branch_id: string): StockReservation => ({
      id, product_id: 'product-a', branch_id, quantity_milesimas: 1000, consumed_quantity_milesimas: 0,
      status: 'active', sale_id: null, created_at: '2026-12-18T12:00:00Z',
      updated_at: '2026-12-18T12:00:00Z'
    });
    const mainReservation = reservation('reservation-main', 'main');
    const otherReservation = reservation('reservation-other', 'branch-b');
    const changes = {
      products: [], sales: [], server_time_ms: Date.now(),
      reservations: [mainReservation, otherReservation],
      reservation_consumptions: [
        { reservation_id: mainReservation.id, sale_id: 'sale-main', quantity_milesimas: 1000 },
        { reservation_id: otherReservation.id, sale_id: 'sale-other', quantity_milesimas: 1000 }
      ]
    };
    setActiveBranch('main');
    applySyncChanges(changes, 'test', true, 'main');
    applySyncChanges(changes, 'test', true, 'branch-b');

    const mainCache = JSON.parse(localStorage.getItem('vxp.offline.cache') || '{}');
    const otherCache = JSON.parse(localStorage.getItem('vxp.offline.cache.branch-b') || '{}');
    expect(mainCache.reservations.map((item: StockReservation) => item.id)).toEqual([mainReservation.id]);
    expect(mainCache.reservationConsumptions).toEqual([
      { reservation_id: mainReservation.id, sale_id: 'sale-main', quantity_milesimas: 1000 }
    ]);
    expect(otherCache.reservations.map((item: StockReservation) => item.id)).toEqual([otherReservation.id]);
    expect(otherCache.reservationConsumptions).toEqual([
      { reservation_id: otherReservation.id, sale_id: 'sale-other', quantity_milesimas: 1000 }
    ]);
  });

  it('revierte varias ventas parciales en orden inverso sin marcar la reserva consumida', () => {
    const reservation = mutate('POST', '/api/products/product-a/reservations', {
      quantity_milesimas: 5000, expected_revision: 1
    }) as StockReservation;
    const first = mutate('POST', '/api/sales', {
      lines: [{ product_id: 'product-a', quantity_milesimas: 3000, unit_price_cents: 1 }]
    }) as Sale;
    const second = mutate('POST', '/api/sales', {
      lines: [{ product_id: 'product-a', quantity_milesimas: 2000, unit_price_cents: 1 }]
    }) as Sale;

    mutate('POST', `/api/sales/${second.id}/cancel`, {
      expected_revision: 1, reason: 'Cancelar la segunda primero'
    });
    let products = cachedGet('/api/products', 'test') as Product[];
    expect(products.find((item) => item.id === 'product-a')).toMatchObject({
      stock_on_hand_milesimas: 7000, stock_reserved_milesimas: 2000
    });
    let reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations.find((item) => item.id === reservation.id)).toMatchObject({
      consumed_quantity_milesimas: 3000, status: 'active', sale_id: null
    });

    mutate('POST', `/api/sales/${first.id}/cancel`, {
      expected_revision: 1, reason: 'Cancelar la primera después'
    });
    products = cachedGet('/api/products', 'test') as Product[];
    expect(products.find((item) => item.id === 'product-a')).toMatchObject({
      stock_on_hand_milesimas: 10000, stock_reserved_milesimas: 5000
    });
    reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations.find((item) => item.id === reservation.id)).toMatchObject({
      consumed_quantity_milesimas: 0, status: 'active', sale_id: null
    });
  });

  it('restaura el fallback legacy solo cuando no existe detalle de consumo', () => {
    const reservation = mutate('POST', '/api/products/product-a/reservations', {
      quantity_milesimas: 5000, expected_revision: 1
    }) as StockReservation;
    const sale = mutate('POST', '/api/sales', {
      lines: [{ product_id: 'product-a', quantity_milesimas: 5000, unit_price_cents: 1 }]
    }) as Sale;
    // Simula un respaldo/cache anterior al detalle por venta: conserva el
    // sale_id y el total consumido, pero no la tabla de consumos.
    const cacheKey = 'vxp.offline.cache';
    const stored = JSON.parse(localStorage.getItem(cacheKey) || '{}');
    stored.reservationConsumptions = [];
    localStorage.setItem(cacheKey, JSON.stringify(stored));

    mutate('POST', `/api/sales/${sale.id}/cancel`, {
      expected_revision: 1, reason: 'Cancelar venta legacy'
    });
    const products = cachedGet('/api/products', 'test') as Product[];
    expect(products.find((item) => item.id === 'product-a')).toMatchObject({
      stock_on_hand_milesimas: 10000, stock_reserved_milesimas: 5000
    });
    const reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations.find((item) => item.id === reservation.id)).toMatchObject({
      consumed_quantity_milesimas: 0, status: 'active', sale_id: null
    });
  });

  it('restaura solo el residuo legacy y conserva el detalle de otra venta', () => {
    const reservation = mutate('POST', '/api/products/product-a/reservations', {
      quantity_milesimas: 7000, expected_revision: 1
    }) as StockReservation;
    const legacySale = mutate('POST', '/api/sales', {
      lines: [{ product_id: 'product-a', quantity_milesimas: 3000, unit_price_cents: 1 }]
    }) as Sale;
    const detailedSale = mutate('POST', '/api/sales', {
      lines: [{ product_id: 'product-a', quantity_milesimas: 2000, unit_price_cents: 1 }]
    }) as Sale;

    // Representa un respaldo mixto: la venta legacy ya no tiene fila
    // detallada, pero su cantidad forma parte del total agregado.
    const cacheKey = 'vxp.offline.cache';
    const stored = JSON.parse(localStorage.getItem(cacheKey) || '{}');
    stored.reservations = stored.reservations.map((item: StockReservation) =>
      item.id === reservation.id ? { ...item, sale_id: legacySale.id } : item);
    stored.reservationConsumptions = stored.reservationConsumptions.filter(
      (item: { sale_id: string }) => item.sale_id !== legacySale.id);
    localStorage.setItem(cacheKey, JSON.stringify(stored));

    mutate('POST', `/api/sales/${legacySale.id}/cancel`, {
      expected_revision: 1, reason: 'Cancelar la venta legacy'
    });
    let products = cachedGet('/api/products', 'test') as Product[];
    expect(products.find((item) => item.id === 'product-a')).toMatchObject({
      stock_on_hand_milesimas: 8000, stock_reserved_milesimas: 5000
    });
    let reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations.find((item) => item.id === reservation.id)).toMatchObject({
      consumed_quantity_milesimas: 2000, status: 'active', sale_id: null
    });
    let current = JSON.parse(localStorage.getItem(cacheKey) || '{}');
    expect(current.reservationConsumptions).toEqual([{
      reservation_id: reservation.id, sale_id: detailedSale.id, quantity_milesimas: 2000
    }]);

    mutate('POST', `/api/sales/${detailedSale.id}/cancel`, {
      expected_revision: 1, reason: 'Cancelar la venta detallada restante'
    });
    products = cachedGet('/api/products', 'test') as Product[];
    expect(products.find((item) => item.id === 'product-a')).toMatchObject({
      stock_on_hand_milesimas: 10000, stock_reserved_milesimas: 7000
    });
    reservations = cachedGet('/api/reservations', 'test') as StockReservation[];
    expect(reservations.find((item) => item.id === reservation.id)).toMatchObject({
      consumed_quantity_milesimas: 0, status: 'active', sale_id: null
    });
    current = JSON.parse(localStorage.getItem(cacheKey) || '{}');
    expect(current.reservationConsumptions).toEqual([]);
  });

  it('conserva colas e IDs de la sucursal durante un cambio de branch en el flush', async () => {
    setActiveBranch('main');
    const mainOperation = enqueueOperation('POST', '/api/sales', {
      lines: [{ product_id: 'local-main', quantity_milesimas: 1000, unit_price_cents: 1 }]
    }, 'main-operation');
    rememberProductId('local-main', 'server-main', 'main');

    setActiveBranch('branch-b');
    const otherOperation = enqueueOperation('POST', '/api/sales', {
      lines: [{ product_id: 'local-other', quantity_milesimas: 1000, unit_price_cents: 1 }]
    }, 'other-operation');
    rememberProductId('local-other', 'server-other', 'branch-b');

    setActiveBranch('main');
    await flushPendingOperations(async (operation) => {
      expect(operation.id).toBe(mainOperation.id);
      setActiveBranch('branch-b');
      const mapped = operationForSync(operation);
      expect(mapped.body).toMatchObject({ lines: [{ product_id: 'server-main' }] });
    }, 'main');

    expect(pendingOperations('main')).toEqual([]);
    expect(pendingOperations('branch-b')).toEqual([otherOperation]);
    const mappedOther = operationForSync(otherOperation);
    expect(mappedOther.body).toMatchObject({ lines: [{ product_id: 'server-other' }] });
  });

  it('ofrece Liberar solo para una reserva sin consumo ni venta legacy', () => {
    const reservation = {
      status: 'active', sale_id: null, consumed_quantity_milesimas: 0
    } as StockReservation;
    expect(canReleaseReservation(reservation)).toBe(true);
    expect(canReleaseReservation({ ...reservation, consumed_quantity_milesimas: 1000 })).toBe(false);
    expect(canReleaseReservation({ ...reservation, sale_id: 'sale-legacy' })).toBe(false);
    expect(canReleaseReservation({ ...reservation, status: 'consumed' })).toBe(false);
    expect(canReleaseReservation({ ...reservation, consumed_quantity_milesimas: undefined })).toBe(true);
  });

  it('no permite ajustar el stock por debajo de lo reservado', () => {
    cacheGet('/api/products', [{ ...productA, stock_reserved_milesimas: 4000 }], 'test');
    const operation = enqueueOperation('POST', '/api/products/product-a/stock', {
      delta_milesimas: -7000, expected_revision: 1, reason: 'Ajuste inválido'
    });
    expect(() => enqueueMutation(operation)).toThrow(/stock offline/);
  });
});
