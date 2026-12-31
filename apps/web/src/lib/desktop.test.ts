import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('$app/env', () => ({ browser: true }));

import { listAuditEvents, listProducts, listSales, restoreBackup } from './api';
import { resolveAppMode } from './appMode';
import { clearOfflineData } from './offline';
import type { BackupInput } from './types';

function jsonResponse(body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { 'Content-Type': 'application/json' }
  });
}

describe('Desktop y clientes conectados al mismo servidor', () => {
  const fetchMock = vi.fn();

  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    clearOfflineData();
    fetchMock.mockReset();
    vi.stubGlobal('fetch', fetchMock);
    // Una URL antigua de Desktop no debe convertir las API comerciales en un
    // bloqueo local: el servidor decide la autorización con los permisos.
    window.history.replaceState({}, '', '/?app=desktop');
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    clearOfflineData();
    localStorage.clear();
    sessionStorage.clear();
    window.history.replaceState({}, '', '/');
  });

  it('no reactiva el modo Desktop legacy', () => {
    expect(resolveAppMode('?app=desktop', 'desktop')).toBe('pwa');
    expect(resolveAppMode('?app=pwa', 'desktop')).toBe('pwa');
  });

  it('envía productos y ventas al servidor aunque la URL indique Desktop', async () => {
    fetchMock
      .mockResolvedValueOnce(jsonResponse([]))
      .mockResolvedValueOnce(jsonResponse([]));

    await expect(listProducts()).resolves.toEqual([]);
    await expect(listSales()).resolves.toEqual([]);

    expect(fetchMock.mock.calls.map(([url]) => url)).toEqual([
      '/api/products',
      '/api/sales'
    ]);
  });

  it('no bloquea auditoría ni restauración de respaldos en el cliente', async () => {
    fetchMock
      .mockResolvedValueOnce(jsonResponse([]))
      .mockResolvedValueOnce(jsonResponse({ restored: true }));

    await expect(listAuditEvents()).resolves.toEqual([]);
    await expect(restoreBackup({ format_version: 3 } as BackupInput)).resolves.toEqual({
      restored: true
    });

    expect(fetchMock.mock.calls.map(([url]) => url)).toEqual([
      '/api/audit',
      '/api/backup/restore'
    ]);
  });
});
