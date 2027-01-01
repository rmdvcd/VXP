import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/env', () => ({ browser: true }));

import {
  ApiError,
  adjustStock,
  authStatus,
  clearSession,
  createProduct,
  createSale,
  deleteProduct,
  getLowStock,
  getProduct,
  getStoredUser,
  getSummary,
  getSyncChanges,
  getToken,
  listProducts,
  listSales,
  login,
  logout,
  me,
  pendingOfflineCount,
  saveSession,
  setupOwner,
  syncPendingOperations,
  updateProduct
} from './api';
import { restoreSession } from './session';
import { enqueueOperation, offlineMetadata, pendingOperations, resolveProductId, setActiveBranch } from './offline';
import type { AuthResponse, ProductInput } from './types';

const session: AuthResponse = {
  token: 'token-de-prueba',
  user: { id: 'user-1', username: 'admin', role: 'admin', active: true }
};

const productInput: ProductInput = {
  sku: 'A-1', name: 'Producto', category: 'Prueba', price_cents: 1000,
  stock_on_hand_milesimas: 5000, low_stock_threshold_milesimas: 2000
};

const product = {
  id: 'product-1', sku: 'A-1', name: 'Producto', category: 'Prueba', price_cents: 1000,
  stock_on_hand_milesimas: 5000, stock_reserved_milesimas: 0, low_stock_threshold_milesimas: 2000, active: true, revision: 1,
  updated_at: '2026-12-18T12:00:00Z'
};

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
}

describe('API client', () => {
  const fetchMock = vi.fn();

  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
    sessionStorage.clear();
  });

  it('stores and clears a local session safely', () => {
    expect(getToken()).toBeNull();
    expect(getStoredUser()).toBeNull();
    saveSession(session);
    expect(getToken()).toBe(session.token);
    expect(getStoredUser()).toEqual(session.user);
    expect(sessionStorage.getItem('vxp.session.token')).toBe(session.token);
    expect(localStorage.getItem('vxp.session.token')).toBeNull();
    sessionStorage.setItem('vxp.session.user', '{invalid');
    expect(getStoredUser()).toBeNull();
    clearSession();
    expect(getToken()).toBeNull();
    expect(getStoredUser()).toBeNull();
  });

  it('keeps a stored session offline and clears it only after an authorization response', async () => {
    saveSession(session);
    fetchMock.mockRejectedValueOnce(new TypeError('offline'));
    await restoreSession();
    expect(getToken()).toBe(session.token);
    expect(getStoredUser()).toEqual(session.user);

    fetchMock.mockResolvedValueOnce(jsonResponse({ error: 'No autorizado' }, 401));
    await restoreSession();
    expect(getToken()).toBeNull();
    expect(getStoredUser()).toBeNull();
  });

  it('keeps the session and offline queue after a permission response', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse({ error: 'Permiso insuficiente' }, 403));
    await restoreSession();
    expect(getToken()).toBe(session.token);
    expect(getStoredUser()).toEqual(session.user);
  });

  it('builds authenticated requests for the MVP resource API', async () => {
    saveSession(session);
    fetchMock.mockImplementation(() => Promise.resolve(jsonResponse({})));
    const requests = [
      () => authStatus(), () => login('admin', '910409'),
      () => setupOwner({ admin_username: 'admin', admin_password: '910409', username: 'jefe', password: '123456', password_confirmation: '123456' }),
      () => me(), () => listProducts(),
      () => listProducts('café'), () => getProduct('product-1'), () => createProduct(productInput),
      () => updateProduct('product-1', { ...productInput, expected_revision: 1 }),
      () => deleteProduct('product-1', 1),
      () => adjustStock('product-1', { delta_milesimas: -1000, reason: 'Venta', expected_revision: 1 }),
      () => listSales(), () => createSale([{ product_id: 'product-1', quantity_milesimas: 1000, unit_price_cents: 1000 }]),
      () => getSummary(), () => getLowStock(), () => getSyncChanges(123), () => logout()
    ];
    for (const request of requests) await request();

    expect(fetchMock).toHaveBeenCalledTimes(requests.length);
    const productRequest = fetchMock.mock.calls.find(([url]) => String(url).includes('search='));
    expect(productRequest?.[0]).toBe('/api/products?search=caf%C3%A9');
    expect(productRequest?.[1]?.headers.get('Authorization')).toBe('Bearer token-de-prueba');
    const loginRequest = fetchMock.mock.calls.find(([url]) => url === '/api/auth/login');
    expect(JSON.parse(String(loginRequest?.[1]?.body))).toEqual({
      username: 'admin', password: '910409'
    });
    const ownerRequest = fetchMock.mock.calls.find(([url]) => url === '/api/auth/owner-setup');
    expect(JSON.parse(String(ownerRequest?.[1]?.body))).toEqual({
      admin_username: 'admin', admin_password: '910409', username: 'jefe',
      password: '123456', password_confirmation: '123456'
    });
    const saleRequest = fetchMock.mock.calls.find(([url, options]) => url === '/api/sales' && options?.method === 'POST');
    expect(JSON.parse(String(saleRequest?.[1]?.body))).toEqual({
      lines: [{ product_id: 'product-1', quantity_milesimas: 1000, unit_price_cents: 1000 }]
    });
    expect(saleRequest?.[1]?.headers.get('Idempotency-Key')).toBeTruthy();
  });

  it('escapa identificadores de producto en todas las rutas de detalle y mutación', async () => {
    saveSession(session);
    fetchMock.mockImplementation(() => Promise.resolve(jsonResponse({})));
    const id = 'product/1?#';

    await getProduct(id);
    await updateProduct(id, productInput);
    await deleteProduct(id, 1);
    await adjustStock(id, { delta_milesimas: -1000, reason: 'Venta', expected_revision: 1 });

    const encoded = 'product%2F1%3F%23';
    expect(fetchMock.mock.calls.map(([url]) => String(url))).toEqual([
      `/api/products/${encoded}`,
      `/api/products/${encoded}`,
      `/api/products/${encoded}?expected_revision=1`,
      `/api/products/${encoded}/stock`
    ]);
  });

  it('reports connection, API and non-JSON errors', async () => {
    fetchMock.mockRejectedValueOnce(new TypeError('offline'));
    const connectionError = await listProducts().catch((error) => error);
    expect(connectionError).toBeInstanceOf(ApiError);
    expect(connectionError).toMatchObject({ name: 'ApiError', status: 0 });

    fetchMock.mockResolvedValueOnce(jsonResponse({ error: 'No autorizado' }, 401));
    await expect(listProducts()).rejects.toMatchObject({ message: 'No autorizado', status: 401 });

    fetchMock.mockResolvedValueOnce(new Response('error de servidor', { status: 500 }));
    await expect(listProducts()).rejects.toMatchObject({ name: 'ApiError', message: 'La solicitud falló (500)', status: 500 });
  });

  it('uses cached reads only for temporary gateway failures', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse([product]));
    await listProducts();
    fetchMock.mockResolvedValueOnce(jsonResponse({ error: 'Bad gateway' }, 502));
    await expect(listProducts()).resolves.toEqual([product]);
    fetchMock.mockResolvedValueOnce(jsonResponse({ error: 'Forbidden' }, 403));
    await expect(listProducts()).rejects.toMatchObject({ status: 403 });
  });

  it('queues an offline sale and synchronizes it without losing the queue', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse([product]));
    await listProducts();
    fetchMock.mockRejectedValue(new TypeError('offline'));
    const sale = await createSale([{ product_id: product.id, quantity_milesimas: 2000, unit_price_cents: 1000 }]);
    expect(sale.total_cents).toBe(2000);
    expect(pendingOfflineCount()).toBe(1);
    const queuedOperation = JSON.parse(localStorage.getItem('vxp.offline.queue') || '[]')[0];
    expect((await listProducts())[0].stock_on_hand_milesimas).toBe(3000);

    fetchMock.mockReset();
    fetchMock.mockResolvedValueOnce(jsonResponse(sale, 201));
    const result = await syncPendingOperations();
    expect(result).toMatchObject({ synced: 1, remaining: 0 });
    expect(pendingOfflineCount()).toBe(0);
    expect(fetchMock.mock.calls[0][1]?.headers.get('Idempotency-Key')).toBe(queuedOperation.id);
  });

  it('maps a locally created product ID when syncing a later offline sale', async () => {
    saveSession(session);
    fetchMock.mockRejectedValue(new TypeError('offline'));
    const created = await createProduct(productInput);
    await createSale([{ product_id: created.id, quantity_milesimas: 1000, unit_price_cents: 1000 }]);
    expect(pendingOfflineCount()).toBe(2);

    fetchMock.mockReset();
    fetchMock.mockImplementation((url, options) => {
      if (url === '/api/products') {
        return Promise.resolve(jsonResponse({ ...created, id: 'server-product-1' }, 201));
      }
      if (url === '/api/sales') {
        const body = JSON.parse(String(options?.body));
        expect(body.lines[0].product_id).toBe('server-product-1');
        return Promise.resolve(jsonResponse({}, 201));
      }
      return Promise.reject(new Error(`Unexpected request: ${url}`));
    });
    const result = await syncPendingOperations();
    expect(result).toMatchObject({ synced: 2, remaining: 0 });
    expect(fetchMock).toHaveBeenCalledTimes(2);

    fetchMock.mockRejectedValue(new TypeError('offline'));
    expect((await listProducts())[0].id).toBe('server-product-1');
  });

  it('refreshes cached reports and hides deactivated products offline', async () => {
    saveSession(session);
    fetchMock
      .mockResolvedValueOnce(jsonResponse([product]))
      .mockResolvedValueOnce(jsonResponse([]))
      .mockResolvedValueOnce(jsonResponse({
        products: 1, low_stock: 0, sales_today: 0,
        revenue_today_cents: 0, inventory_value_cents: 5000
      }));
    await listProducts();
    await listSales();
    await getSummary();
    fetchMock.mockRejectedValue(new TypeError('offline'));

    await createSale([{ product_id: product.id, quantity_milesimas: 2000, unit_price_cents: 1000 }]);
    expect(await getSummary()).toMatchObject({
      products: 1, sales_today: 1, revenue_today_cents: 2000,
      inventory_value_cents: 3000
    });

    await deleteProduct(product.id, 2);
    expect(await listProducts()).toEqual([]);
    expect(await getSummary()).toMatchObject({
      products: 0, sales_today: 1, revenue_today_cents: 2000,
      inventory_value_cents: 0
    });
  });

  it('records the source and freshness of the offline cache', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse([product]));
    await listProducts();
    expect(offlineMetadata()?.source).toBe('same-origin');
    expect(Number.isFinite(Date.parse(offlineMetadata()?.updatedAt || ''))).toBe(true);
  });

  it('rejects unsafe offline totals without leaving a queued operation', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse([product]));
    await listProducts();
    fetchMock.mockRejectedValue(new TypeError('offline'));
    await expect(createSale([{
      product_id: product.id,
      quantity_milesimas: Number.MAX_SAFE_INTEGER,
      unit_price_cents: Number.MAX_SAFE_INTEGER
    }])).rejects.toThrow('rango numérico');
    expect(pendingOfflineCount()).toBe(0);
  });

  it('keeps online reads and offline mutations usable when the cache is full', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse([product]));
    await listProducts();
    const originalSetItem = Storage.prototype.setItem;
    const spy = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (this: Storage, key, value) {
      if (key === 'vxp.offline.cache') throw new DOMException('Storage full', 'QuotaExceededError');
      return originalSetItem.call(this, key, value);
    });
    try {
      fetchMock.mockRejectedValue(new TypeError('offline'));
      await expect(createSale([{ product_id: product.id, quantity_milesimas: 1000, unit_price_cents: 1000 }]))
        .resolves.toMatchObject({ total_cents: 1000 });
      expect(pendingOfflineCount()).toBe(1);
      fetchMock.mockResolvedValueOnce(jsonResponse([product]));
      await expect(listProducts()).resolves.toEqual([product]);
    } finally {
      spy.mockRestore();
    }
  });

  it('does not report an operation when the queue cannot be stored', async () => {
    saveSession(session);
    fetchMock.mockRejectedValue(new TypeError('offline'));
    const originalSetItem = Storage.prototype.setItem;
    const spy = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(function (this: Storage, key, value) {
      if (key === 'vxp.offline.queue') throw new DOMException('Storage full', 'QuotaExceededError');
      return originalSetItem.call(this, key, value);
    });
    try {
      await expect(createSale([{ product_id: product.id, quantity_milesimas: 1000, unit_price_cents: 1000 }]))
        .rejects.toMatchObject({ status: 0 });
      expect(pendingOfflineCount()).toBe(0);
    } finally {
      spy.mockRestore();
    }
  });

  it('shares concurrent synchronization instead of sending an operation twice', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse([product]));
    await listProducts();
    fetchMock.mockRejectedValue(new TypeError('offline'));
    await createSale([{ product_id: product.id, quantity_milesimas: 1000, unit_price_cents: 1000 }]);

    let resolveRequest!: (response: Response) => void;
    fetchMock.mockReset();
    fetchMock.mockImplementation(() => new Promise<Response>((resolve) => {
      resolveRequest = resolve;
    }));
    const first = syncPendingOperations();
    const second = syncPendingOperations();
    expect(second).toBe(first);
    expect(fetchMock).toHaveBeenCalledTimes(1);

    resolveRequest(jsonResponse({}, 201));
    await expect(first).resolves.toMatchObject({ synced: 1, remaining: 0 });
    await second;
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });

  it('sincroniza dos sucursales sin compartir colas, cabeceras ni remapeos', async () => {
    saveSession(session);
    setActiveBranch('main');
    enqueueOperation('POST', '/api/products', { ...productInput, sku: 'MAIN' }, 'main-operation');
    setActiveBranch('branch-b');
    enqueueOperation('POST', '/api/products', { ...productInput, sku: 'OTHER' }, 'other-operation');
    setActiveBranch('main');

    const resolvers = new Map<string, (response: Response) => void>();
    fetchMock.mockImplementation((_url, options) => new Promise<Response>((resolve) => {
      const branch = new Headers(options?.headers).get('X-Branch-Id') || 'missing';
      resolvers.set(branch, resolve);
    }));
    const mainSync = syncPendingOperations();
    setActiveBranch('branch-b');
    const otherSync = syncPendingOperations();
    expect([...resolvers.keys()].sort()).toEqual(['branch-b', 'main']);

    resolvers.get('main')?.(jsonResponse({ ...product, id: 'server-main', branch_id: 'main' }, 201));
    await mainSync;
    resolvers.get('branch-b')?.(jsonResponse({ ...product, id: 'server-other', branch_id: 'branch-b' }, 201));
    await otherSync;

    expect(resolveProductId('main-operation', 'main')).toBe('server-main');
    expect(resolveProductId('other-operation', 'branch-b')).toBe('server-other');
    expect(pendingOperations('main')).toEqual([]);
    expect(pendingOperations('branch-b')).toEqual([]);
  });

  it('conserva la sucursal al fallar una petición después de cambiar el selector', async () => {
    saveSession(session);
    setActiveBranch('main');
    let rejectRequest!: (reason?: unknown) => void;
    fetchMock.mockImplementation(() => new Promise<Response>((_resolve, reject) => {
      rejectRequest = reject;
    }));

    const pending = createProduct(productInput);
    setActiveBranch('branch-b');
    rejectRequest(new TypeError('offline'));
    const created = await pending;

    expect(created.branch_id).toBe('main');
    expect(pendingOperations('main')).toHaveLength(1);
    expect(pendingOperations('branch-b')).toHaveLength(0);
  });

  it('requests an authoritative full snapshot with all_now', async () => {
    saveSession(session);
    fetchMock.mockResolvedValueOnce(jsonResponse({ products: [], sales: [], server_time_ms: 123 }));
    await getSyncChanges(123, true);
    expect(fetchMock.mock.calls[0][0]).toBe('/api/sync/changes?since=123&all_now=true');
  });
});
