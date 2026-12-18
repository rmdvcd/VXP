import { browser } from '$app/environment';
import type {
  AuthResponse,
  Device,
  DeviceCredentials,
  PairingChallenge,
  Product,
  ProductInput,
  Sale,
  SaleLineInput,
  StockInput,
  Summary,
  SyncChanges,
  User
} from './types';

const TOKEN_KEY = 'vxp.session.token';
const USER_KEY = 'vxp.session.user';

export class ApiError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
  }
}

export function getToken(): string | null {
  if (!browser) return null;
  try {
    return localStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

export function getStoredUser(): User | null {
  if (!browser) return null;
  try {
    const value = localStorage.getItem(USER_KEY);
    return value ? (JSON.parse(value) as User) : null;
  } catch {
    return null;
  }
}

export function saveSession(session: AuthResponse): void {
  if (!browser) return;
  localStorage.setItem(TOKEN_KEY, session.token);
  localStorage.setItem(USER_KEY, JSON.stringify(session.user));
}

export function clearSession(): void {
  if (!browser) return;
  localStorage.removeItem(TOKEN_KEY);
  localStorage.removeItem(USER_KEY);
}

async function request<T>(path: string, options: RequestInit = {}): Promise<T> {
  const headers = new Headers(options.headers);
  if (options.body && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }
  const token = getToken();
  if (token) headers.set('Authorization', `Bearer ${token}`);

  let response: Response;
  try {
    response = await fetch(path, { ...options, headers });
  } catch {
    throw new ApiError('No se pudo conectar con el servidor VXP. Comprueba que la app desktop esté abierta.', 0);
  }

  if (response.status === 204) return undefined as T;
  const text = await response.text();
  let data: unknown = null;
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      data = text;
    }
  }
  if (!response.ok) {
    const message =
      typeof data === 'object' && data && 'error' in data
        ? String(data.error)
        : `La solicitud falló (${response.status})`;
    throw new ApiError(message, response.status);
  }
  return data as T;
}

async function requestBlob(path: string): Promise<Blob> {
  const headers = new Headers();
  const token = getToken();
  if (token) headers.set('Authorization', `Bearer ${token}`);
  const response = await fetch(path, { headers });
  if (!response.ok) {
    const data = await response.json().catch(() => null);
    throw new ApiError(data?.error || 'No se pudo generar la exportación', response.status);
  }
  return response.blob();
}

export const authStatus = () => request<{ needs_setup: boolean }>('/api/auth/status');
export const login = (username: string, password: string) =>
  request<AuthResponse>('/api/auth/login', { method: 'POST', body: JSON.stringify({ username, password }) });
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

export const listDevices = () => request<Device[]>('/api/devices');
export const revokeDevice = (id: string) => request<void>(`/api/devices/${id}`, { method: 'DELETE' });
export const createPairing = (baseUrl: string) =>
  request<PairingChallenge>('/api/pairing/challenge', {
    method: 'POST',
    body: JSON.stringify({ base_url: baseUrl })
  });
export const completePairing = (token: string, name: string, role: 'reader' | 'operator') =>
  request<DeviceCredentials>('/api/pairing/complete', {
    method: 'POST',
    body: JSON.stringify({ token, name, role })
  });

export const listUsers = () => request<User[]>('/api/users');
export const createUser = (username: string, password: string, role: User['role']) =>
  request<User>('/api/users', { method: 'POST', body: JSON.stringify({ username, password, role }) });

async function downloadFile(path: string, filename: string): Promise<void> {
  const blob = await requestBlob(path);
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  URL.revokeObjectURL(url);
}

export async function downloadCsv(kind: 'products' | 'sales'): Promise<void> {
  await downloadFile(
    `/api/export/${kind}.csv`,
    `vxp-${kind === 'products' ? 'productos' : 'ventas'}.csv`
  );
}

export async function downloadJson(kind: 'products' | 'sales'): Promise<void> {
  await downloadFile(
    `/api/export/${kind}.json`,
    `vxp-${kind === 'products' ? 'productos' : 'ventas'}.json`
  );
}
