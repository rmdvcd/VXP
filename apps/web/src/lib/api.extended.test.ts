import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/env', () => ({ browser: true }));

import {
  cancelSale,
  createContact,
  createUser,
  downloadBackup,
  downloadCsv,
  downloadJson,
  getAdvancedReport,
  getContact,
  getSaleDetail,
  getSettings,
  listContacts,
  listBranches,
  listReservations,
  listTransfers,
  createReservation,
  releaseReservation,
  createTransfer,
  completeTransfer,
  listAuditEvents,
  listUsers,
  refreshAuthoritativeCache,
  restoreBackup,
  saveSession,
  updateContact,
  updateSettings
} from './api';
import { cacheGet, clearOfflineData } from './offline';
import type { BackupInput, Product, Sale, SaleDetail, Settings } from './types';

const settings: Settings = { currency: 'PEN', locale: 'es-PE', time_zone: 'America/Lima', utc_offset_minutes: -300 };
const product: Product = {
  id: 'product-1', sku: 'A-1', name: 'Producto', category: 'Prueba', price_cents: 1000,
  stock_on_hand_milesimas: 5000, stock_reserved_milesimas: 0, low_stock_threshold_milesimas: 2000, active: true, revision: 1,
  updated_at: '2026-12-18T12:00:00Z'
};
const sale: Sale = {
  id: 'sale-1',
  lines: [{ id: 'line-1', product_id: product.id, quantity_milesimas: 1000, unit_price_cents: 1000, line_total_cents: 1000 }],
  total_cents: 1000, revision: 1, created_at: '2026-12-18T12:00:00Z'
};
const detail: SaleDetail = {
  sale,
  metadata: {
    sale_id: sale.id, status: 'completed', customer_id: null, payment_method: 'efectivo', notes: null,
    discount_cents: 0, tax_cents: 0, revision: 1, updated_at: sale.created_at,
    cancelled_at: null, cancellation_reason: null
  }
};
const backup: BackupInput = {
  format_version: 3, created_at: sale.created_at, products: [product], sales: [detail],
  customers: [], settings
};

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
}

describe('API client_extended', () => {
  const fetchMock = vi.fn();
  const originalCreateObjectURL = Object.getOwnPropertyDescriptor(URL, 'createObjectURL');
  const originalRevokeObjectURL = Object.getOwnPropertyDescriptor(URL, 'revokeObjectURL');

  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    clearOfflineData();
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
    saveSession({ token: 'token-de-prueba', user: { id: 'user-1', username: 'admin', role: 'admin', active: true } });
    Object.defineProperty(URL, 'createObjectURL', { configurable: true, value: vi.fn(() => 'blob:test') });
    Object.defineProperty(URL, 'revokeObjectURL', { configurable: true, value: vi.fn() });
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    if (originalCreateObjectURL) Object.defineProperty(URL, 'createObjectURL', originalCreateObjectURL);
    else Reflect.deleteProperty(URL, 'createObjectURL');
    if (originalRevokeObjectURL) Object.defineProperty(URL, 'revokeObjectURL', originalRevokeObjectURL);
    else Reflect.deleteProperty(URL, 'revokeObjectURL');
    localStorage.clear();
    sessionStorage.clear();
    clearOfflineData();
  });

  it('cubre los recursos extendidos y sus parámetros', async () => {
    fetchMock.mockImplementation((url, options) => {
      const path = String(url);
      if (path.includes('/cancel')) return Promise.resolve(jsonResponse(detail));
      if (path === '/api/settings' && options?.method === 'PUT') return Promise.resolve(jsonResponse(settings));
      return Promise.resolve(jsonResponse({}));
    });
    const requests = [
      () => getSaleDetail('sale/1'),
      () => cancelSale('sale-1', { expected_revision: 1, reason: 'Prueba' }),
      () => listContacts('customers', true),
      () => getContact('customers', 'customer/1'),
      () => createContact('customers', { name: 'Cliente' }),
      () => updateContact('customers', 'customer-1', { name: 'Cliente', expected_revision: 1 }),
      () => listBranches(),
      () => listReservations(),
      () => createReservation(product.id, 1000, 1),
      () => releaseReservation('reservation-1'),
      () => listTransfers(),
      () => createTransfer({ product_id: product.id, to_branch_id: 'branch-2', quantity_milesimas: 1000, expected_revision: 1 }),
      () => completeTransfer('transfer-1', 1),
      () => getSettings(),
      () => updateSettings(settings),
      () => getAdvancedReport(),
      () => getAdvancedReport(100, 200),
      () => listAuditEvents(),
      () => listUsers(),
      () => createUser({ username: 'nuevo', password: 'clave-segura-123', role: 'reader' }),
      () => restoreBackup(backup)
    ];
    for (const request of requests) await request();
    expect(fetchMock).toHaveBeenCalledTimes(requests.length);
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('include_inactive=true'))).toBe(true);
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('from=100&to=200'))).toBe(true);
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('customer%2F1'))).toBe(true);
  });

  it('refresca el snapshot autoritativo y conserva las respuestas opcionales', async () => {
    fetchMock.mockImplementation((url) => {
      const path = String(url);
      if (path.startsWith('/api/sync/changes')) return Promise.resolve(jsonResponse({ products: [product], sales: [sale], settings }));
      if (path === '/api/reports/summary') return Promise.resolve(jsonResponse({ products: 1 }));
      if (path === '/api/reports/low-stock') return Promise.resolve(jsonResponse([]));
      return Promise.resolve(jsonResponse({}));
    });
    await refreshAuthoritativeCache();
    expect(fetchMock.mock.calls.map(([url]) => String(url))).toEqual(expect.arrayContaining([
      '/api/sync/changes?since=0&all_now=true', '/api/reports/summary', '/api/reports/low-stock'
    ]));
  });

  it('descarga respaldos y exportaciones online', async () => {
    fetchMock.mockImplementation(() => Promise.resolve(new Response('contenido', { status: 200 })));
    await downloadBackup();
    await downloadCsv('products');
    await downloadCsv('sales');
    await downloadJson('products');
    await downloadJson('sales');
    expect(fetchMock.mock.calls.map(([url]) => String(url))).toEqual([
      '/api/backup', '/api/export/products.csv', '/api/export/sales.csv',
      '/api/export/products.json', '/api/export/sales.json'
    ]);
  });

  it('exporta desde caché cuando la red no está disponible', async () => {
    cacheGet('/api/products', [product], 'same-origin');
    cacheGet('/api/sales', [sale], 'same-origin');
    fetchMock.mockRejectedValue(new TypeError('offline'));
    await downloadCsv('products');
    await downloadCsv('sales');
    await downloadJson('products');
    await downloadJson('sales');
    expect(fetchMock).toHaveBeenCalledTimes(4);
  });

  it('informa cuando una exportación offline no tiene caché', async () => {
    fetchMock.mockResolvedValue(new Response('unavailable', { status: 503 }));
    await expect(downloadCsv('products')).rejects.toMatchObject({ status: 0 });
  });
});
