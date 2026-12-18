import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/environment', () => ({ browser: true }));

import {
  ApiError,
  adjustStock,
  authStatus,
  clearSession,
  createPairing,
  createProduct,
  createSale,
  createUser,
  completePairing,
  deleteProduct,
  getLowStock,
  getProduct,
  getStoredUser,
  getSummary,
  getSyncChanges,
  getToken,
  listDevices,
  listProducts,
  listSales,
  listUsers,
  login,
  logout,
  me,
  revokeDevice,
  saveSession,
  setup,
  updateProduct
} from './api';
import type { AuthResponse, ProductInput } from './types';

const session: AuthResponse = {
  token: 'token-de-prueba',
  user: { id: 'user-1', username: 'admin', role: 'admin' }
};

const productInput: ProductInput = {
  sku: 'A-1',
  name: 'Producto',
  category: 'Prueba',
  price_cents: 1000,
  stock_on_hand: 5,
  low_stock_threshold: 2
};

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' }
  });
}

describe('API client', () => {
  const fetchMock = vi.fn();

  beforeEach(() => {
    localStorage.clear();
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('stores and clears a local session safely', () => {
    expect(getToken()).toBeNull();
    expect(getStoredUser()).toBeNull();
    saveSession(session);
    expect(getToken()).toBe(session.token);
    expect(getStoredUser()).toEqual(session.user);
    localStorage.setItem('vxp.session.user', '{invalid');
    expect(getStoredUser()).toBeNull();
    clearSession();
    expect(getToken()).toBeNull();
    expect(getStoredUser()).toBeNull();
  });

  it('builds authenticated requests for the resource API', async () => {
    saveSession(session);
    fetchMock.mockImplementation(() => Promise.resolve(jsonResponse({})));
    const requests = [
      () => authStatus(),
      () => login('admin', 'clave-segura-123'),
      () => setup('admin', 'clave-segura-123'),
      () => me(),
      () => listProducts(),
      () => listProducts('café'),
      () => getProduct('product-1'),
      () => createProduct(productInput),
      () => updateProduct('product-1', { ...productInput, expected_revision: 1 }),
      () => deleteProduct('product-1', 1),
      () => adjustStock('product-1', { delta: -1, reason: 'Venta', expected_revision: 1 }),
      () => listSales(),
      () => createSale([{ product_id: 'product-1', quantity: 1, unit_price_cents: 1000 }]),
      () => getSummary(),
      () => getLowStock(),
      () => getSyncChanges(123),
      () => listDevices(),
      () => revokeDevice('device-1'),
      () => createPairing('http://192.168.1.2:8787'),
      () => completePairing('pair-token', 'Android', 'reader'),
      () => listUsers(),
      () => createUser('lector', 'clave-segura-123', 'reader'),
      () => logout()
    ];

    for (const request of requests) await request();

    expect(fetchMock).toHaveBeenCalledTimes(requests.length);
    const productRequest = fetchMock.mock.calls.find(([url]) => String(url).includes('search='));
    expect(productRequest?.[0]).toBe('/api/products?search=caf%C3%A9');
    expect(productRequest?.[1]?.headers.get('Authorization')).toBe('Bearer token-de-prueba');
    const saleRequest = fetchMock.mock.calls.find(
      ([url, options]) => url === '/api/sales' && options?.method === 'POST'
    );
    expect(saleRequest).toBeDefined();
    expect(JSON.parse(String(saleRequest?.[1]?.body))).toEqual({
      lines: [{ product_id: 'product-1', quantity: 1, unit_price_cents: 1000 }]
    });
  });

  it('reports connection, API and non-JSON errors', async () => {
    fetchMock.mockRejectedValueOnce(new TypeError('offline'));
    const connectionError = await listProducts().catch((error) => error);
    expect(connectionError).toBeInstanceOf(ApiError);
    expect(connectionError).toMatchObject({ name: 'ApiError', status: 0 });

    fetchMock.mockResolvedValueOnce(jsonResponse({ error: 'No autorizado' }, 401));
    await expect(listProducts()).rejects.toMatchObject({ message: 'No autorizado', status: 401 });

    fetchMock.mockResolvedValueOnce(new Response('error de servidor', { status: 500 }));
    await expect(listProducts()).rejects.toMatchObject({
      name: 'ApiError',
      message: 'La solicitud falló (500)',
      status: 500
    });
  });
});
