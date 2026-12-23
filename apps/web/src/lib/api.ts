import { browser } from '$app/environment';
import type {
  AuthResponse,
  Product,
  ProductInput,
  Sale,
  SaleLineInput,
  StockInput,
  Summary,
  SyncChanges,
  User
} from './types';
import {
  cacheGet,
  cachedGet,
  clearOfflineData,
  createOperationId,
  enqueueMutation,
  enqueueOperation,
  flushPendingOperations,
  operationForSync,
  pendingCount,
  rememberProductId,
  removeOperation,
  type FlushResult,
  type PendingOperation
} from './offline';

const TOKEN_KEY = 'vxp.session.token';
const USER_KEY = 'vxp.session.user';
const configuredBaseUrl = import.meta.env.VXP_API_BASE_URL as string | undefined;
const API_BASE_URL = (configuredBaseUrl || '').replace(/\/$/, '');

export class ApiError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
  }
}

function apiUrl(path: string): string { return `${API_BASE_URL}${path}`; }

export function getToken(): string | null {
  if (!browser) return null;
  try { return localStorage.getItem(TOKEN_KEY); } catch { return null; }
}

export function getStoredUser(): User | null {
  if (!browser) return null;
  try {
    const value = localStorage.getItem(USER_KEY);
    return value ? (JSON.parse(value) as User) : null;
  } catch { return null; }
}

export function saveSession(session: AuthResponse): void {
  if (!browser) return;
  localStorage.setItem(TOKEN_KEY, session.token);
  localStorage.setItem(USER_KEY, JSON.stringify(session.user));
}

export function clearSession(): void {
  if (!browser) return;
  for (const key of [TOKEN_KEY, USER_KEY]) {
    try { localStorage.removeItem(key); } catch { /* continúa con la siguiente clave */ }
  }
  clearOfflineData();
}

function authHeaders(): Headers {
  const headers = new Headers();
  const token = getToken();
  if (token) headers.set('Authorization', `Bearer ${token}`);
  return headers;
}

async function responseError(response: Response): Promise<ApiError> {
  const text = await response.text();
  let data: unknown = null;
  if (text) {
    try { data = JSON.parse(text); } catch { data = text; }
  }
  const message =
    typeof data === 'object' && data && 'error' in data
      ? String(data.error)
      : `La solicitud falló (${response.status})`;
  return new ApiError(message, response.status);
}

function isOfflineMutation(path: string, options: RequestInit): boolean {
  const method = (options.method || 'GET').toUpperCase();
  if (method === 'POST' && (path === '/api/products' || path === '/api/sales' || /\/stock$/.test(path))) return true;
  if ((method === 'PUT' || method === 'DELETE') && /^\/api\/products\/[^/?]+(?:\?|$)/.test(path)) return true;
  return false;
}

function offlineMutation<T>(path: string, options: RequestInit, operationId: string): T {
  const method = (options.method || 'POST').toUpperCase() as PendingOperation['method'];
  let body: Record<string, unknown> = {};
  if (options.body) {
    try { body = JSON.parse(String(options.body)) as Record<string, unknown>; }
    catch { throw new ApiError('El cuerpo de la operación no es JSON válido.', 0); }
  }
  if (method === 'DELETE') {
    const expected = new URLSearchParams(path.split('?')[1] || '').get('expected_revision');
    if (expected) body.expected_revision = Number(expected);
  }
  let operation: PendingOperation;
  try {
    operation = enqueueOperation(method, path.split('?')[0], body, operationId);
  } catch (cause) {
    const message = cause instanceof Error ? cause.message : 'No se pudo guardar la operación offline.';
    throw new ApiError(message, 0);
  }
  try {
    return enqueueMutation(operation) as T;
  } catch (cause) {
    try { removeOperation(operation.id); } catch { /* conserva el error original */ }
    const message = cause instanceof Error ? cause.message : 'No se pudo guardar la operación offline.';
    throw new ApiError(message, 0);
  }
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const headers = new Headers(options.headers);
  if (options.body && !headers.has('Content-Type')) headers.set('Content-Type', 'application/json');
  const token = getToken();
  if (token) headers.set('Authorization', `Bearer ${token}`);
  const method = (options.method || 'GET').toUpperCase();
  const canQueueOffline = isOfflineMutation(path, options);
  const operationId = canQueueOffline ? createOperationId() : null;
  if (operationId) headers.set('Idempotency-Key', operationId);

  let response: Response;
  try {
    response = await fetch(apiUrl(path), { ...options, headers });
  } catch {
    if (canQueueOffline && operationId) return offlineMutation<T>(path, options, operationId);
    if (method === 'GET') {
      const cached = cachedGet(path);
      if (cached !== undefined) return cached as T;
    }
    throw new ApiError('No se pudo conectar con el servidor. La operación quedará pendiente si es compatible.', 0);
  }

  if (response.status === 204) return undefined as T;
  if (!response.ok) throw await responseError(response);
  const text = await response.text();
  let data: unknown = null;
  if (text) {
    try { data = JSON.parse(text); } catch { data = text; }
  }
  if (method === 'GET') cacheGet(path, data);
  return data as T;
}

async function requestBlob(path: string): Promise<Blob> {
  try {
    const response = await fetch(apiUrl(path), { headers: authHeaders() });
    if (!response.ok) throw await responseError(response);
    return await response.blob();
  } catch (cause) {
    if (cause instanceof ApiError && cause.status !== 0) throw cause;
    throw new ApiError('No se pudo conectar para exportar; abre Reportes con datos en caché.', 0);
  }
}

export const authStatus = () => request<{ needs_setup: boolean }>('/api/auth/status');
export const gatewayHealth = () => request<{ status: string }>('/healthz');
export const login = (username: string, password: string) =>
  request<AuthResponse>('/api/auth/login', {
    method: 'POST', body: JSON.stringify({ username, password })
  });
export const setup = (username: string, password: string) =>
  request<AuthResponse>('/api/auth/setup', { method: 'POST', body: JSON.stringify({ username, password }) });
export const logout = () => request<void>('/api/auth/logout', { method: 'POST' });
export const me = () => request<User>('/api/me');

export const listProducts = (search = '') =>
  request<Product[]>(`/api/products${search ? `?search=${encodeURIComponent(search)}` : ''}`);
export const getProduct = (id: string) => request<Product>(`/api/products/${id}`);
export const createProduct = (input: ProductInput) =>
  request<Product>('/api/products', { method: 'POST', body: JSON.stringify(input) });
export const updateProduct = (id: string, input: ProductInput) =>
  request<Product>(`/api/products/${id}`, { method: 'PUT', body: JSON.stringify(input) });
export const deleteProduct = (id: string, expectedRevision: number) =>
  request<void>(`/api/products/${id}?expected_revision=${expectedRevision}`, { method: 'DELETE' });
export const adjustStock = (id: string, input: StockInput) =>
  request<Product>(`/api/products/${id}/stock`, { method: 'POST', body: JSON.stringify(input) });

export const listSales = () => request<Sale[]>('/api/sales');
export const createSale = (lines: SaleLineInput[]) =>
  request<Sale>('/api/sales', { method: 'POST', body: JSON.stringify({ lines }) });
export const getSummary = () => request<Summary>('/api/reports/summary');
export const getLowStock = () => request<Product[]>('/api/reports/low-stock');
export const getSyncChanges = (since = 0) => request<SyncChanges>(`/api/sync/changes?since=${since}`);

export function pendingOfflineCount(): number { return pendingCount(); }

let syncInFlight: Promise<FlushResult> | null = null;

export function syncPendingOperations(): Promise<FlushResult> {
  // El layout y Ajustes pueden recibir el mismo evento `online`. Comparte la
  // ejecución para no enviar dos veces la misma operación de la cola.
  if (syncInFlight) return syncInFlight;
  if (!pendingCount()) return Promise.resolve({ synced: 0, remaining: 0 });

  const running = flushPendingOperations(async (operation) => {
    const mapped = operationForSync(operation);
    const path = mapped.method === 'DELETE' && mapped.body.expected_revision !== undefined
      ? `${mapped.path}?expected_revision=${encodeURIComponent(String(mapped.body.expected_revision))}`
      : mapped.path;
    const headers = authHeaders();
    headers.set('Idempotency-Key', operation.id);
    if (mapped.method !== 'DELETE') headers.set('Content-Type', 'application/json');
    const response = await fetch(apiUrl(path), {
      method: mapped.method,
      headers,
      body: mapped.method === 'DELETE' ? undefined : JSON.stringify(mapped.body)
    });
    if (!response.ok) throw await responseError(response);
    if (mapped.method === 'POST' && mapped.path === '/api/products') {
      const created = await response.json() as Product;
      if (created.id) rememberProductId(operation.id, created.id);
    }
  }).finally(() => {
    syncInFlight = null;
  });
  syncInFlight = running;
  // La caché sigue disponible para consultas y exportaciones offline. Una
  // próxima lectura en línea la actualiza con el estado autoritativo.
  return running;
}

function downloadBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  URL.revokeObjectURL(url);
}

async function downloadFile(path: string, filename: string): Promise<void> {
  downloadBlob(await requestBlob(path), filename);
}

function csvCell(value: unknown): string {
  const text = String(value ?? '');
  const safe = /^[=+\-@\t\r]/.test(text) ? `'${text}` : text;
  return /[",\n\r]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe;
}

function offlineExport(kind: 'products' | 'sales', format: 'csv' | 'json'): void {
  const path = kind === 'products' ? '/api/products' : '/api/sales';
  const value = cachedGet(path) as Product[] | Sale[] | undefined;
  if (!value) throw new ApiError('No hay datos en caché para exportar offline.', 0);
  const filename = `vxp-${kind === 'products' ? 'productos' : 'ventas'}.${format}`;
  if (format === 'json') {
    downloadBlob(new Blob([JSON.stringify(value, null, 2)], { type: 'application/json' }), filename);
    return;
  }
  if (kind === 'products') {
    const products = value as Product[];
    const rows = products.map((product) => [product.id, product.sku, product.name, product.category, product.price_cents, product.stock_on_hand, product.stock_reserved, product.revision]);
    const header = 'id,sku,nombre,categoria,precio_centavos,existencias,reservadas,revision';
    downloadBlob(new Blob([[header, ...rows.map((row) => row.map(csvCell).join(','))].join('\n')], { type: 'text/csv' }), filename);
  } else {
    const sales = value as Sale[];
    const rows = sales.map((sale) => [sale.id, sale.created_at, sale.total_cents, sale.lines.length]);
    const header = 'id,fecha,total_centavos,lineas';
    downloadBlob(new Blob([[header, ...rows.map((row) => row.map(csvCell).join(','))].join('\n')], { type: 'text/csv' }), filename);
  }
}

export async function downloadCsv(kind: 'products' | 'sales'): Promise<void> {
  try { await downloadFile(`/api/export/${kind}.csv`, `vxp-${kind === 'products' ? 'productos' : 'ventas'}.csv`); }
  catch (cause) {
    if (cause instanceof ApiError && cause.status === 0) offlineExport(kind, 'csv');
    else throw cause;
  }
}

export async function downloadJson(kind: 'products' | 'sales'): Promise<void> {
  try { await downloadFile(`/api/export/${kind}.json`, `vxp-${kind === 'products' ? 'productos' : 'ventas'}.json`); }
  catch (cause) {
    if (cause instanceof ApiError && cause.status === 0) offlineExport(kind, 'json');
    else throw cause;
  }
}
