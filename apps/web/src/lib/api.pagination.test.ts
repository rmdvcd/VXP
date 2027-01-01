import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/env', () => ({ browser: true }));

import {
  getStoredUser,
  listContacts,
  listProductsPage,
  listReservations,
  listTransfers,
  listSalesPage,
  listUsers,
  saveSession,
  updateUser
} from './api';
import { cacheGet, cachedGet, cachedPage, clearOfflineData } from './offline';
import type { Product, User } from './types';

const product: Product = {
  id: 'product-1', sku: 'A-1', name: 'Producto', category: null,
  price_cents: 1000, stock_on_hand_milesimas: 5000, stock_reserved_milesimas: 0,
  low_stock_threshold_milesimas: 2000, active: true, revision: 1,
  updated_at: '2026-12-18T12:00:00Z'
};

const user: User = { id: 'user-1', username: 'admin', role: 'admin', active: true };

function jsonResponse(body: unknown, headers: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { 'Content-Type': 'application/json', ...headers }
  });
}

describe('API pagination and user management', () => {
  const fetchMock = vi.fn();

  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    clearOfflineData();
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
    saveSession({ token: 'token-de-prueba', user });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
    sessionStorage.clear();
    clearOfflineData();
  });

  it('lee una página de productos y conserva búsqueda, total y límites', async () => {
    fetchMock.mockResolvedValueOnce(jsonResponse([product], {
      'X-Total-Count': '5', 'X-Limit': '2', 'X-Offset': '1'
    }));
    const page = await listProductsPage('café', { limit: 2, offset: 1 });
    expect(fetchMock.mock.calls[0][0]).toBe('/api/products?search=caf%C3%A9&limit=2&offset=1');
    expect(page).toEqual({ items: [product], total: 5, limit: 2, offset: 1 });
  });

  it('mantiene la paginación cuando se pasa un objeto vacío', async () => {
    fetchMock.mockResolvedValueOnce(jsonResponse([product], {
      'X-Total-Count': '1', 'X-Limit': '50', 'X-Offset': '0'
    }));

    const page = await listProductsPage('', {});

    expect(fetchMock.mock.calls[0][0]).toBe('/api/products?limit=50&offset=0');
    expect(page).toEqual({ items: [product], total: 1, limit: 50, offset: 0 });
  });

  it('agrega paginación sin perder filtros de contactos ni parámetros de otros listados', async () => {
    fetchMock.mockImplementation(() => Promise.resolve(jsonResponse([])));
    await listContacts('customers', true, { limit: 25, offset: 50 });
    await listReservations();
    await listTransfers();
    await listUsers({ offset: 50 });
    await listSalesPage({ limit: 50, offset: 0 });
    expect(fetchMock.mock.calls.map(([url]) => String(url))).toEqual([
      '/api/customers?include_inactive=true&limit=25&offset=50',
      '/api/reservations',
      '/api/stock/transfers',
      '/api/users?offset=50',
      '/api/sales?limit=50&offset=0'
    ]);
  });

  it('actualiza rol, estado y contraseña solo con el endpoint de administración', async () => {
    const updated: User = { ...user, role: 'reader', active: false };
    fetchMock.mockResolvedValueOnce(jsonResponse(updated));
    await expect(updateUser('user/1', {
      role: 'reader', active: false, password: 'una-clave-segura-123'
    })).resolves.toEqual(updated);
    const [url, options] = fetchMock.mock.calls[0];
    expect(url).toBe('/api/users/user%2F1');
    expect(options?.method).toBe('PUT');
    expect(options?.headers.get('Authorization')).toBe('Bearer token-de-prueba');
    expect(JSON.parse(String(options?.body))).toEqual({
      role: 'reader', active: false, password: 'una-clave-segura-123'
    });
  });

  it('deriva offsets offline desde una colección completa', async () => {
    const second = { ...product, id: 'product-2', sku: 'A-2', name: 'Segundo' };
    const third = { ...product, id: 'product-3', sku: 'A-3', name: 'Tercero' };
    cacheGet('/api/products', [product, second, third], 'same-origin');
    fetchMock.mockRejectedValue(new TypeError('offline'));
    const page = await listProductsPage('', { limit: 2, offset: 1 });
    expect(page.items.map((item) => item.id)).toEqual(['product-2', 'product-3']);
    expect(page.total).toBe(3);
    expect(cachedGet('/api/products?limit=2&offset=1', 'same-origin')).toEqual(page.items);
    expect(cachedPage('/api/products?limit=2&offset=1', 'same-origin')?.total).toBe(3);
  });

  it('no presenta una página parcial como colección completa offline', () => {
    cacheGet('/api/products?limit=1&offset=0', [product], 'same-origin', 3);
    expect(cachedPage('/api/products?limit=1&offset=0', 'same-origin')).toMatchObject({
      items: [product], total: 3
    });
    expect(cachedPage('/api/products?limit=1&offset=1', 'same-origin')).toBeUndefined();
  });

  it('rechaza parámetros inválidos y aplica el límite mínimo como el servidor', () => {
    cacheGet('/api/products', [product], 'same-origin');
    expect(cachedPage('/api/products?limit=0&offset=0', 'same-origin')).toMatchObject({
      items: [product], total: 1
    });
    for (const path of [
      '/api/products?limit=-1',
      '/api/products?offset=abc',
      '/api/products?limit=1.5',
      '/api/products?limit=1&limit=2'
    ]) {
      expect(cachedPage(path, 'same-origin')).toBeUndefined();
    }
  });

  it('invalida páginas parciales al refrescar su colección', () => {
    const second = { ...product, id: 'product-2', sku: 'A-2', name: 'Segundo' };
    cacheGet('/api/products?limit=1&offset=0', [product], 'same-origin', 1);
    cacheGet('/api/products', [product, second], 'same-origin');
    expect(cachedPage('/api/products?limit=1&offset=1', 'same-origin')).toMatchObject({
      items: [second], total: 2
    });
  });

  it('normaliza sesiones antiguas sin el campo active', () => {
    sessionStorage.setItem('vxp.session.user', JSON.stringify({
      id: 'legacy-user', username: 'legacy', role: 'reader'
    }));
    expect(getStoredUser()).toEqual({
      id: 'legacy-user', username: 'legacy', role: 'reader', active: true
    });
  });
});
