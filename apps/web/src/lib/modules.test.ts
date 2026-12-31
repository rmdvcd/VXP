import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { canAccessPath, canManageCatalog, canManageSales, canManageSettings, canManageUsers, roleLabel } from './authz';
import { clearOfflineData, createOperationId, enqueueOperation, flushPendingOperations, offlineCacheIsStale, operationForSync, pendingCount, pendingOperations, rememberProductId, removeOperation, resolveProductId } from './offline';
import { availableStock, configureFormatting, errorMessage, formatDate, formatDay, formatMoney, getFormattingSettings, isLowStock } from './format';
import { initTheme, setTheme, theme } from './theme';
import { themeColors } from './designTokens';
import type { Product, Settings } from './types';

const settings: Settings = { currency: 'USD', locale: 'es-ES', time_zone: 'UTC', utc_offset_minutes: 0 };
const product: Product = {
  id: 'local-product', sku: 'A-1', name: 'Producto', category: null,
  price_cents: 1250, stock_on_hand_milesimas: 5000, stock_reserved_milesimas: 2000,
  low_stock_threshold_milesimas: 3000, active: true, revision: 1,
  updated_at: '2026-12-18T12:00:00Z'
};

describe('módulos de la PWA', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    document.documentElement.dataset.theme = '';
    document.querySelector('meta[name="theme-color"]')?.remove();
    configureFormatting(settings);
    setTheme('dark');
  });

  afterEach(() => {
    clearOfflineData();
    vi.restoreAllMocks();
  });

  it('aplica los roles y protege las rutas de administración', () => {
    expect(canManageCatalog('admin')).toBe(true);
    expect(canManageCatalog('manager')).toBe(true);
    expect(canManageCatalog('operator')).toBe(false);
    expect(canManageSales('operator')).toBe(true);
    expect(canManageSales('reader')).toBe(false);
    expect(canManageUsers('admin')).toBe(true);
    expect(canManageUsers('manager')).toBe(false);
    expect(canManageSettings(null)).toBe(false);
    expect(canAccessPath('/usuarios', 'admin')).toBe(true);
    expect(canAccessPath('/auditoria', 'reader')).toBe(false);
    expect(canAccessPath('/productos', 'reader')).toBe(true);
    expect(canAccessPath('/productos', null)).toBe(false);
    expect(roleLabel('admin')).toBe('Administrador');
    expect(roleLabel('manager')).toBe('Gerente');
    expect(roleLabel('operator')).toBe('Operador');
    expect(roleLabel('reader')).toBe('Lector');
  });

  it('aplica el tema sin guardarlo y actualiza el color de la meta', () => {
    const meta = document.createElement('meta');
    meta.name = 'theme-color';
    document.head.append(meta);
    setTheme('light');
    expect(get(theme)).toBe('light');
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(document.documentElement.style.colorScheme).toBe('light');
    expect(meta).toHaveAttribute('content', themeColors.light);
    expect(localStorage.getItem('vxp.theme')).toBeNull();
    setTheme('dark');
    expect(get(theme)).toBe('dark');
    expect(meta).toHaveAttribute('content', themeColors.dark);
  });

  it('sigue prefers-color-scheme y retira el listener al desmontar', () => {
    const addEventListener = vi.fn();
    const removeEventListener = vi.fn();
    Object.defineProperty(window, 'matchMedia', {
      configurable: true,
      value: vi.fn().mockReturnValue({ matches: true, addEventListener, removeEventListener })
    });
    const stop = initTheme();
    expect(get(theme)).toBe('dark');
    expect(addEventListener).toHaveBeenCalledWith('change', expect.any(Function));
    stop();
    expect(removeEventListener).toHaveBeenCalledWith('change', expect.any(Function));
  });

  it('formatea importes, fechas y stock con fallback regional', () => {
    expect(formatMoney(1250)).toContain('12');
    expect(formatMoney(Number.NaN)).toBe('—');
    expect(formatDate('2026-12-18T12:00:00Z')).not.toBe('—');
    expect(formatDate('fecha inválida')).toBe('—');
    expect(formatDay('2026-12-18')).not.toBe('2026-12-18');
    expect(formatDay('inválida')).toBe('inválida');
    expect(availableStock(product)).toBe(3000);
    expect(isLowStock(product)).toBe(true);
    expect(errorMessage(new Error('error localizado'))).toBe('error localizado');
    expect(errorMessage('otro')).toBe('Ocurrió un error inesperado');
    configureFormatting({ ...settings, locale: 'no-existe', time_zone: 'No/Zone', currency: 'NOPE' });
    expect(() => formatMoney(100)).not.toThrow();
    expect(() => formatDate(Date.now())).not.toThrow();
    expect(getFormattingSettings().locale).toBe('no-existe');
  });

  it('detiene el reenvío ante un conflicto y conserva la operación pendiente', async () => {
    enqueueOperation('POST', '/api/products', { sku: 'A-1' }, 'operation-1');
    enqueueOperation('POST', '/api/sales', { lines: [] }, 'operation-2');
    enqueueOperation('POST', '/api/products', { sku: 'A-2' }, 'operation-3');
    const conflict = Object.assign(new Error('conflict'), { status: 409 });
    const send = vi.fn()
      .mockResolvedValueOnce(undefined)
      .mockRejectedValueOnce(conflict);
    const result = await flushPendingOperations(send);
    expect(send).toHaveBeenCalledTimes(2);
    expect(result).toMatchObject({ synced: 1, remaining: 2, error: conflict });
    expect(pendingOperations().map((operation) => operation.id)).toEqual(['operation-2', 'operation-3']);
  });

  it('conserva una cola offline idempotente y resuelve IDs temporales', () => {
    const first = enqueueOperation('POST', '/api/products', { sku: 'A-1' }, 'operation-1');
    enqueueOperation('PUT', '/api/products/local-product', { product_id: 'local-product', lines: [{ product_id: 'local-product' }] }, 'operation-2');
    expect(pendingCount()).toBe(2);
    expect(pendingOperations()[0]).toMatchObject(first);
    rememberProductId('local-product', 'server-product');
    expect(resolveProductId('local-product')).toBe('server-product');
    expect(operationForSync(pendingOperations()[1])).toMatchObject({
      path: '/api/products/server-product',
      body: { product_id: 'server-product', lines: [{ product_id: 'server-product' }] }
    });
    removeOperation('operation-1');
    expect(pendingCount()).toBe(1);
    expect(createOperationId()).not.toBe('operation-1');
    expect(offlineCacheIsStale()).toBe(true);
  });
});
