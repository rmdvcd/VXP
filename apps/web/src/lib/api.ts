import { browser } from '$app/env';
import { CANONICAL_ROLES, CAPABILITIES, PERMISSIONS } from './types';
import type {
  AuthResponse,
  AuthStatus,
  OwnerSetupInput,
  AdvancedReport,
  AuditEvent,
  BackupInput,
  BusinessData,
  BusinessModule,
  BusinessRecord,
  SystemHealth,
  ExtendedSyncChanges,
  Branch,
  BranchListResponse,
  Contact,
  ContactInput,
  Product,
  ProductInput,
  RestoreResult,
  Sale,
  SaleDetail,
  SaleLineInput,
  SaleOptions,
  Settings,
  StockInput,
  StockMovement,
  StockReservation,
  StockTransfer,
  Summary,
  User,
  UserInput,
  UserUpdateInput,
  ListPagination,
  PageResult,
  Permission,
  Capability,
  Role
} from './types';
import { downloadBlob } from './download.ts';
import {
  applySyncChanges,
  cacheGet,
  cachedGet,
  cachedPage,
  clearOfflineData,
  createOperationId,
  enqueueMutation,
  enqueueOperation,
  flushPendingOperations,
  getActiveBranch,
  setActiveBranch,
  operationForSync,
  pendingCount,
  rememberProductId,
  rememberSaleId,
  rememberReservationId,
  rememberTransferId,
  removeOperation,
  type FlushResult,
  type PendingOperation
} from './offline';

const TOKEN_KEY = 'vxp.session.token';
const USER_KEY = 'vxp.session.user';
const configuredBaseUrl = import.meta.env.VXP_API_BASE_URL as string | undefined;
const API_BASE_URL = (configuredBaseUrl || '').replace(/\/$/, '');
const API_SOURCE = API_BASE_URL || 'same-origin';

export class ApiError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
  }
}

function apiUrl(path: string): string { return `${API_BASE_URL}${path}`; }

function readAuthValue(key: string): string | null {
  if (!browser) return null;
  try {
    const current = sessionStorage.getItem(key);
    if (current !== null) return current;
    // Migra una sesión antigua una sola vez y retira el token persistente.
    const legacy = localStorage.getItem(key);
    if (legacy !== null) {
      sessionStorage.setItem(key, legacy);
      localStorage.removeItem(key);
      return legacy;
    }
  } catch { /* el almacenamiento puede estar deshabilitado */ }
  return null;
}

export function getToken(): string | null {
  return readAuthValue(TOKEN_KEY);
}

export function getStoredUser(): User | null {
  const value = readAuthValue(USER_KEY);
  if (!value) return null;
  try {
    const parsed = JSON.parse(value) as Partial<User> | null;
    if (!parsed || typeof parsed.id !== 'string' || typeof parsed.username !== 'string' || !parsed.role) return null;
    const roles: Role[] = [...CANONICAL_ROLES, 'manager', 'operator', 'reader'];
    if (!roles.includes(parsed.role as Role)) return null;
    const rawPermissions = parsed.permissions as unknown;
    const rawCapabilities = parsed.capabilities as unknown;
    let storedPermissions: Permission[] | undefined;
    let storedCapabilities: User['capabilities'];
    if (rawPermissions !== undefined) {
      if (!Array.isArray(rawPermissions) || rawPermissions.some((permission) =>
        typeof permission !== 'string' || !PERMISSIONS.includes(permission as Permission)
      )) return null;
      storedPermissions = [...new Set(rawPermissions as Permission[])];
    }
    if (rawCapabilities !== undefined) {
      if (!Array.isArray(rawCapabilities) || rawCapabilities.some((capability) =>
        typeof capability !== 'string' || !CAPABILITIES.includes(capability as Capability)
      )) return null;
      storedCapabilities = [...new Set(rawCapabilities as NonNullable<User['capabilities']>)];
    } else if (rawPermissions === undefined && parsed.permissions_overridden === true) {
      // Un override declarado sin ninguna lista no es una sesión válida.
      return null;
    }
    // Las sesiones anteriores no tenían active ni permisos; se consideran
    // activas y heredan los defaults del rol hasta refresh desde /api/me.
    const normalized = { ...parsed, active: parsed.active !== false } as User;
    if (Array.isArray(parsed.branch_ids)) {
      normalized.branch_ids = parsed.branch_ids.filter((id): id is string => typeof id === 'string');
    }
    if (storedPermissions !== undefined) normalized.permissions = storedPermissions;
    if (storedCapabilities !== undefined) normalized.capabilities = storedCapabilities;
    if (parsed.permissions_overridden !== undefined) {
      normalized.permissions_overridden = parsed.permissions_overridden === true;
    }
    return normalized;
  } catch { return null; }
}

export function saveSession(session: AuthResponse): void {
  if (!browser) return;
  sessionStorage.setItem(TOKEN_KEY, session.token);
  sessionStorage.setItem(USER_KEY, JSON.stringify(session.user));
  // No dejar una copia persistente de credenciales en localStorage.
  localStorage.removeItem(TOKEN_KEY);
  localStorage.removeItem(USER_KEY);
}

/** Limpia credenciales, pero conserva deliberadamente caché y cola offline. */
export function clearSession(): void {
  if (!browser) return;
  for (const storage of [sessionStorage, localStorage]) {
    for (const key of [TOKEN_KEY, USER_KEY]) {
      try { storage.removeItem(key); } catch { /* continúa con la siguiente clave */ }
    }
  }
}

/** Limpieza explícita para cuando el usuario acepta descartar lo offline. */
export function clearSessionAndOffline(): void {
  clearSession();
  clearOfflineData();
}

function authHeaders(): Headers {
  const headers = new Headers();
  const token = getToken();
  if (token) headers.set('Authorization', `Bearer ${token}`);
  withBranchHeader(headers);
  return headers;
}

function withBranchHeader(headers: Headers, branch = getActiveBranch()): Headers {
  if (branch) headers.set('X-Branch-Id', branch);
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

function isTemporaryGatewayStatus(status: number): boolean {
  return status === 502 || status === 503 || status === 504;
}

function responseTotal(response: Response): number | null {
  const raw = response.headers.get('X-Total-Count');
  if (raw === null) return null;
  const parsed = Number(raw);
  return Number.isSafeInteger(parsed) && parsed >= 0 ? parsed : null;
}

function isOfflineMutation(path: string, options: RequestInit): boolean {
  const method = (options.method || 'GET').toUpperCase();
  if (method === 'POST' && (
    path === '/api/products' || path === '/api/sales' || /\/stock$/.test(path) ||
    /^\/api\/products\/[^/]+\/reservations$/.test(path) ||
    path === '/api/stock/transfers' || /^\/api\/stock\/transfers\/[^/]+\/complete$/.test(path) ||
    /^\/api\/sales\/[^/]+\/cancel$/.test(path)
  )) return true;
  if (method === 'DELETE' && /^\/api\/reservations\/[^/?]+(?:\?|$)/.test(path)) return true;
  if ((method === 'PUT' || method === 'DELETE') && /^\/api\/products\/[^/?]+(?:\?|$)/.test(path)) return true;
  return false;
}

function offlineMutation<T>(path: string, options: RequestInit, operationId: string, branch: string): T {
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
    operation = enqueueOperation(method, path.split('?')[0], body, operationId, branch);
  } catch (cause) {
    const message = cause instanceof Error ? cause.message : 'No se pudo guardar la operación offline.';
    throw new ApiError(message, 0);
  }
  try {
    return enqueueMutation(operation, branch) as T;
  } catch (cause) {
    try { removeOperation(operation.id, branch); } catch { /* conserva el error original */ }
    const message = cause instanceof Error ? cause.message : 'No se pudo guardar la operación offline.';
    throw new ApiError(message, 0);
  }
}

async function request<T>(
  path: string,
  options: RequestInit = {},
  onResponse?: (response: Response) => void,
  fallback?: () => T | undefined,
  branch = getActiveBranch()
): Promise<T> {
  const headers = new Headers(options.headers);
  if (options.body && !headers.has('Content-Type')) headers.set('Content-Type', 'application/json');
  const token = getToken();
  if (token) headers.set('Authorization', `Bearer ${token}`);
  withBranchHeader(headers, branch);
  const method = (options.method || 'GET').toUpperCase();
  const canQueueOffline = isOfflineMutation(path, options);
  const operationId = canQueueOffline ? createOperationId() : null;
  if (operationId) headers.set('Idempotency-Key', operationId);

  let response: Response;
  try {
    response = await fetch(apiUrl(path), { ...options, headers });
  } catch {
    if (canQueueOffline && operationId) return offlineMutation<T>(path, options, operationId, branch);
    if (method === 'GET') {
      const cached = (fallback ? fallback() : cachedGet(path, API_SOURCE, branch)) as T | undefined;
      if (cached !== undefined) return cached;
    }
    throw new ApiError('No se pudo conectar con el servidor. La operación quedará pendiente si es compatible.', 0);
  }

  if (response.status === 204) return undefined as T;
  if (!response.ok) {
    if (isTemporaryGatewayStatus(response.status)) {
      if (method === 'GET') {
        const cached = (fallback ? fallback() : cachedGet(path, API_SOURCE, branch)) as T | undefined;
        if (cached !== undefined) return cached;
      }
      if (canQueueOffline && operationId) return offlineMutation<T>(path, options, operationId, branch);
    }
    throw await responseError(response);
  }
  onResponse?.(response);
  const text = await response.text();
  let data: unknown = null;
  if (text) {
    try { data = JSON.parse(text); } catch { data = text; }
  }
  if (method === 'GET') cacheGet(path, data, API_SOURCE, responseTotal(response), branch);
  return data as T;
}

function withPagination(path: string, pagination?: ListPagination): string {
  if (!pagination) return path;
  const query = new URLSearchParams();
  if (pagination.limit !== undefined) query.set('limit', String(pagination.limit));
  if (pagination.offset !== undefined) query.set('offset', String(pagination.offset));
  if (!query.size) return path;
  return `${path}${path.includes('?') ? '&' : '?'}${query.toString()}`;
}

async function requestPage<T>(path: string, pagination: ListPagination, branch = getActiveBranch()): Promise<PageResult<T>> {
  const limit = Math.min(100, Math.max(1, pagination.limit ?? 50));
  const offset = Math.max(0, pagination.offset ?? 0);
  // requestPage siempre pide una página. Un objeto vacío no debe convertirse
  // accidentalmente en la compatibilidad "sin paginación" del servidor.
  const paginatedPath = withPagination(
    path,
    pagination.limit === undefined && pagination.offset === undefined ? { limit, offset } : pagination
  );
  let total: number | null = null;
  const result = await request<T[] | PageResult<T>>(
    paginatedPath,
    {},
    (response) => { total = responseTotal(response); },
    () => {
      const cached = cachedPage(paginatedPath, API_SOURCE, branch);
      if (!cached) return undefined;
      return { items: cached.items as T[], total: cached.total, limit, offset };
    },
    branch
  );
  if (Array.isArray(result)) return { items: result, total, limit, offset };
  return result;
}

function hasPagination(pagination?: ListPagination): boolean {
  return pagination?.limit !== undefined || pagination?.offset !== undefined;
}

async function requestList<T>(path: string, pagination?: ListPagination): Promise<T[]> {
  if (!hasPagination(pagination)) return request<T[]>(path);
  const page = await requestPage<T>(path, pagination!);
  return page.items;
}

async function requestBlob(path: string, options: RequestInit = {}): Promise<Blob> {
  try {
    const headers = new Headers(options.headers);
    authHeaders().forEach((value, key) => headers.set(key, value));
    const response = await fetch(apiUrl(path), { ...options, headers });
    if (!response.ok) {
      const error = await responseError(response);
      if (isTemporaryGatewayStatus(response.status)) {
        throw new ApiError('El servidor no está disponible temporalmente.', 0);
      }
      throw error;
    }
    return await response.blob();
  } catch (cause) {
    if (cause instanceof ApiError && cause.status !== 0) throw cause;
    throw new ApiError('No se pudo conectar para exportar; abre Reportes con datos en caché.', 0);
  }
}

export const authStatus = () => request<AuthStatus>('/api/auth/status');
export const gatewayHealth = () => request<{ status: string }>('/healthz');
export const login = (username: string, password: string) =>
  request<AuthResponse>('/api/auth/login', {
    method: 'POST', body: JSON.stringify({ username, password })
  });
export const setupOwner = (input: OwnerSetupInput) =>
  request<AuthResponse>('/api/auth/owner-setup', { method: 'POST', body: JSON.stringify(input) });
export const logout = () => request<void>('/api/auth/logout', { method: 'POST' });
export const me = () => request<User>('/api/me');

export const listProducts = (search = '', pagination?: ListPagination) =>
  requestList<Product>(`/api/products${search ? `?search=${encodeURIComponent(search)}` : ''}`, pagination);
export const listProductsPage = (search = '', pagination: ListPagination = { limit: 50, offset: 0 }) =>
  requestPage<Product>(`/api/products${search ? `?search=${encodeURIComponent(search)}` : ''}`, pagination);
export const getProduct = (id: string) => request<Product>(`/api/products/${encodeURIComponent(id)}`);
export const createProduct = (input: ProductInput) =>
  request<Product>('/api/products', { method: 'POST', body: JSON.stringify(input) });
export const updateProduct = (id: string, input: ProductInput) =>
  request<Product>(`/api/products/${encodeURIComponent(id)}`, { method: 'PUT', body: JSON.stringify(input) });
export const deleteProduct = (id: string, expectedRevision: number) =>
  request<void>(`/api/products/${encodeURIComponent(id)}?expected_revision=${expectedRevision}`, { method: 'DELETE' });
export const listProductTrash = () => request<Product[]>('/api/products/trash');
export const restoreProduct = (id: string, expectedRevision: number) =>
  request<Product>(`/api/products/${encodeURIComponent(id)}/restore`, {
    method: 'POST', body: JSON.stringify({ expected_revision: expectedRevision })
  });
export const purgeProduct = (id: string, expectedRevision: number) =>
  request<{ id: string; purged: boolean }>(`/api/products/${encodeURIComponent(id)}/purge`, {
    method: 'DELETE', body: JSON.stringify({ expected_revision: expectedRevision })
  });
export const adjustStock = (id: string, input: StockInput) =>
  request<Product>(`/api/products/${encodeURIComponent(id)}/stock`, { method: 'POST', body: JSON.stringify(input) });

export const listMovements = (includeDeleted = false) =>
  request<StockMovement[]>(`/api/movements${includeDeleted ? '?include_deleted=true' : ''}`);
export const getMovement = (id: string) =>
  request<StockMovement>(`/api/movements/${encodeURIComponent(id)}`);
export const deleteMovement = (id: string) =>
  request<StockMovement>(`/api/movements/${encodeURIComponent(id)}`, {
    method: 'DELETE', body: JSON.stringify({})
  });
export const restoreMovement = (id: string) =>
  request<StockMovement>(`/api/movements/${encodeURIComponent(id)}/restore`, {
    method: 'POST', body: JSON.stringify({})
  });
export const purgeMovement = (id: string) =>
  request<{ id: string; purged: boolean }>(`/api/movements/${encodeURIComponent(id)}/purge`, {
    method: 'DELETE', body: JSON.stringify({})
  });

const businessPath = (module: BusinessModule, id?: string, action?: string): string =>
  `/api/business/${encodeURIComponent(module)}${id ? `/${encodeURIComponent(id)}` : ''}${action ? `/${action}` : ''}`;

export const listBusinessRecords = (module: BusinessModule, includeDeleted = false) =>
  request<BusinessRecord[]>(`${businessPath(module)}${includeDeleted ? '?include_deleted=true' : ''}`);
export const getBusinessRecord = (module: BusinessModule, id: string) =>
  request<BusinessRecord>(businessPath(module, id));
export const createBusinessRecord = (module: BusinessModule, data: BusinessData) =>
  request<BusinessRecord>(businessPath(module), { method: 'POST', body: JSON.stringify({ data }) });
export const updateBusinessRecord = (module: BusinessModule, id: string, data: BusinessData, expectedRevision: number) =>
  request<BusinessRecord>(businessPath(module, id), {
    method: 'PUT', body: JSON.stringify({ data, expected_revision: expectedRevision })
  });
export const deleteBusinessRecord = (module: BusinessModule, id: string, expectedRevision: number, permanent = false) => {
  const query = new URLSearchParams({ expected_revision: String(expectedRevision) });
  if (permanent) query.set('permanent', 'true');
  return request<BusinessRecord | { id: string; purged: boolean }>(`${businessPath(module, id)}?${query}`, {
    method: 'DELETE', body: JSON.stringify({})
  });
};
export const restoreBusinessRecord = (module: BusinessModule, id: string, expectedRevision: number) =>
  request<BusinessRecord>(businessPath(module, id, 'restore'), {
    method: 'POST', body: JSON.stringify({ expected_revision: expectedRevision })
  });
export const closeBusinessRecord = (module: BusinessModule, id: string, expectedRevision: number) =>
  request<BusinessRecord>(businessPath(module, id, 'close'), {
    method: 'POST', body: JSON.stringify({ expected_revision: expectedRevision })
  });
export const reopenBusinessRecord = (module: BusinessModule, id: string, expectedRevision: number) =>
  request<BusinessRecord>(businessPath(module, id, 'reopen'), {
    method: 'POST', body: JSON.stringify({ expected_revision: expectedRevision })
  });
export const addFiadoMovement = (id: string, input: {
  kind: 'charge' | 'payment'; amount_cents: number; reason: string; expected_revision: number;
}) => request<BusinessRecord>(businessPath('fiados', id, 'movements'), {
  method: 'POST', body: JSON.stringify(input)
});
export const convertBusinessMoney = (id: string, amountCents: number) =>
  request<{ amount_cents: number; converted_cents: number; rate_millionths: number; base: unknown; quote: unknown }>(
    businessPath('monedas', id, 'convert'), { method: 'POST', body: JSON.stringify({ amount_cents: amountCents }) }
  );
export const printBusinessRecord = (id: string) =>
  requestBlob(businessPath('impresiones', id, 'print'));
export const getSystemHealth = () => request<SystemHealth>('/api/system/health');

export const listSales = (pagination?: ListPagination) =>
  requestList<Sale>('/api/sales', pagination);
export const listSalesPage = (pagination: ListPagination = { limit: 50, offset: 0 }) =>
  requestPage<Sale>('/api/sales', pagination);
export const createSale = (lines: SaleLineInput[], options: SaleOptions = {}) =>
  request<Sale>('/api/sales', { method: 'POST', body: JSON.stringify({ lines, ...options }) });
export const getSaleDetail = (id: string) => request<SaleDetail>(`/api/sales/${encodeURIComponent(id)}`);
export const cancelSale = async (id: string, input: { expected_revision: number; reason: string }): Promise<SaleDetail> => {
  const branch = getActiveBranch();
  const detail = await request<SaleDetail>(`/api/sales/${encodeURIComponent(id)}/cancel`, {
    method: 'POST', body: JSON.stringify(input)
  }, undefined, undefined, branch);
  cacheGet(`/api/sales/${encodeURIComponent(id)}`, detail, API_SOURCE, null, branch);
  return detail;
};

export type ContactKind = 'customers';
export const listContacts = (kind: ContactKind, includeInactive = false, pagination?: ListPagination) =>
  requestList<Contact>(`/api/${kind}${includeInactive ? '?include_inactive=true' : ''}`, pagination);
export const getContact = (kind: ContactKind, id: string) =>
  request<Contact>(`/api/${kind}/${encodeURIComponent(id)}`);
export const createContact = (kind: ContactKind, input: ContactInput) =>
  request<Contact>(`/api/${kind}`, { method: 'POST', body: JSON.stringify(input) });
export const updateContact = (kind: ContactKind, id: string, input: ContactInput) =>
  request<Contact>(`/api/${kind}/${encodeURIComponent(id)}`, { method: 'PUT', body: JSON.stringify(input) });
export const deleteContact = (kind: ContactKind, id: string, expectedRevision: number) =>
  request<void>(`/api/${kind}/${encodeURIComponent(id)}?expected_revision=${expectedRevision}`, { method: 'DELETE' });

export { getActiveBranch, setActiveBranch };

export const listBranches = async (): Promise<BranchListResponse> => {
  const response = await request<BranchListResponse | Branch[]>('/api/branches');
  return Array.isArray(response)
    ? { branches: response, active_branch_id: getActiveBranch() }
    : response;
};
export const createBranch = (name: string) =>
  request<Branch>('/api/branches', { method: 'POST', body: JSON.stringify({ name }) });
export const updateUserBranches = (id: string, branchIds: string[]) =>
  request<void>(`/api/users/${encodeURIComponent(id)}/branches`, {
    method: 'PUT', body: JSON.stringify({ branch_ids: branchIds })
  });

export const listReservations = () => request<StockReservation[]>('/api/reservations');
export const createReservation = (productId: string, quantity_milesimas: number, expectedRevision?: number) =>
  request<StockReservation>(`/api/products/${encodeURIComponent(productId)}/reservations`, {
    method: 'POST', body: JSON.stringify({ quantity_milesimas, expected_revision: expectedRevision ?? null })
  });
export const releaseReservation = (id: string) =>
  request<StockReservation>(`/api/reservations/${encodeURIComponent(id)}`, {
    method: 'DELETE', body: JSON.stringify({})
  });
export const listTransfers = () => request<StockTransfer[]>('/api/stock/transfers');
export const createTransfer = (input: {
  product_id: string;
  to_branch_id: string;
  quantity_milesimas: number;
  expected_revision: number;
}) => request<StockTransfer>('/api/stock/transfers', {
  method: 'POST', body: JSON.stringify(input)
});
export const completeTransfer = (id: string, expectedRevision: number) =>
  request<StockTransfer>(`/api/stock/transfers/${encodeURIComponent(id)}/complete`, {
    method: 'POST', body: JSON.stringify({ expected_revision: expectedRevision })
  });

export const getSettings = (branch = getActiveBranch()) => request<Settings>('/api/settings', {}, undefined, undefined, branch);
export const updateSettings = async (input: Settings): Promise<Settings> => {
  const branch = getActiveBranch();
  const settings = await request<Settings>('/api/settings', { method: 'PUT', body: JSON.stringify(input) }, undefined, undefined, branch);
  cacheGet('/api/settings', settings, API_SOURCE, null, branch);
  return settings;
};
export const getAdvancedReport = (from?: number, to?: number) => {
  const query = new URLSearchParams();
  if (from !== undefined) query.set('from', String(from));
  if (to !== undefined) query.set('to', String(to));
  const suffix = query.size ? `?${query.toString()}` : '';
  return request<AdvancedReport>(`/api/reports/advanced${suffix}`);
};
export const getSummary = (branch = getActiveBranch()) => request<Summary>('/api/reports/summary', {}, undefined, undefined, branch);
export const getLowStock = (branch = getActiveBranch()) => request<Product[]>('/api/reports/low-stock', {}, undefined, undefined, branch);
export const getSyncChanges = async (since = 0, allNow = false, branch = getActiveBranch()): Promise<ExtendedSyncChanges> => {
  const query = new URLSearchParams({ since: String(since) });
  if (allNow) query.set('all_now', 'true');
  const changes = await request<ExtendedSyncChanges>(`/api/sync/changes?${query.toString()}`, {}, undefined, undefined, branch);
  applySyncChanges(changes, API_SOURCE, allNow, branch);
  return changes;
};
export const listAuditEvents = () => request<AuditEvent[]>('/api/audit');
export const listUsers = (pagination?: ListPagination) =>
  requestList<User>('/api/users', pagination);
export const listUsersPage = (pagination: ListPagination = { limit: 50, offset: 0 }) =>
  requestPage<User>('/api/users', pagination);
export const createUser = (input: UserInput) =>
  request<User>('/api/users', { method: 'POST', body: JSON.stringify(input) });
export const updateUser = (id: string, input: UserUpdateInput) =>
  request<User>(`/api/users/${encodeURIComponent(id)}`, { method: 'PUT', body: JSON.stringify(input) });
export const restoreBackup = (input: BackupInput) =>
  request<RestoreResult>('/api/backup/restore', { method: 'POST', body: JSON.stringify(input) });

export function pendingOfflineCount(): number { return pendingCount(); }

const syncInFlight = new Map<string, Promise<FlushResult>>();

export async function refreshAuthoritativeCache(branch = getActiveBranch()): Promise<void> {
  const changes = await getSyncChanges(0, true, branch);
  await Promise.all([getSummary(branch), getLowStock(branch)]);
  if (!changes.settings) {
    // Compatibilidad con respuestas sync antiguas o demo incompleta.
    try { await getSettings(branch); } catch { /* recurso opcional */ }
  }
}

export function syncPendingOperations(refreshAfter = false): Promise<FlushResult> {
  // Comparte solo la ejecución de la misma sucursal. Dos sucursales pueden
  // sincronizarse en paralelo sin compartir colas ni cachés.
  const branch = getActiveBranch();
  const inFlight = syncInFlight.get(branch);
  if (inFlight) return inFlight;
  if (!pendingCount(branch)) {
    if (!refreshAfter) return Promise.resolve({ synced: 0, remaining: 0 });
    const running = refreshAuthoritativeCache(branch)
      .then(() => ({ synced: 0, remaining: 0 }))
      .catch((error: unknown) => ({ synced: 0, remaining: 0, error }))
      .finally(() => { syncInFlight.delete(branch); });
    syncInFlight.set(branch, running);
    return running;
  }

  const running = flushPendingOperations(async (operation) => {
    const operationBranch = operation.branchId || branch;
    const mapped = operationForSync(operation, operationBranch);
    const path = mapped.method === 'DELETE' && mapped.body.expected_revision !== undefined
      ? `${mapped.path}?expected_revision=${encodeURIComponent(String(mapped.body.expected_revision))}`
      : mapped.path;
    const headers = authHeaders();
    withBranchHeader(headers, operationBranch);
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
      if (created.id) rememberProductId(operation.id, created.id, operationBranch);
    } else if (mapped.method === 'POST' && mapped.path === '/api/sales') {
      const created = await response.json() as Sale;
      if (created.id) rememberSaleId(operation.id, created, operationBranch);
    } else if (mapped.method === 'POST' && /\/reservations$/.test(mapped.path)) {
      const created = await response.json() as StockReservation;
      if (created.id) rememberReservationId(operation.id, created.id, operationBranch);
    } else if (mapped.method === 'POST' && mapped.path === '/api/stock/transfers') {
      const created = await response.json() as StockTransfer;
      if (created.id) rememberTransferId(operation.id, created.id, operationBranch);
    } else if (mapped.method === 'POST' && /^\/api\/sales\/[^/]+\/cancel$/.test(mapped.path)) {
      const detail = await response.json() as SaleDetail;
      if (detail.sale?.id) {
        rememberSaleId(operation.id, detail.sale, operationBranch);
        cacheGet(`/api/sales/${encodeURIComponent(detail.sale.id)}`, detail, API_SOURCE, null, operationBranch);
      }
    }
  }, branch).then(async (result) => {
    if (refreshAfter && !result.error && result.synced > 0) {
      // No converter un refresco fallido en una pérdida de la cola ya enviada.
      try { await refreshAuthoritativeCache(branch); } catch { /* se reintentará en línea */ }
    }
    return result;
  }).finally(() => {
    syncInFlight.delete(branch);
  });
  syncInFlight.set(branch, running);
  return running;
}

async function downloadFile(path: string, filename: string): Promise<void> {
  downloadBlob(await requestBlob(path), filename);
}

export async function downloadBackup(): Promise<void> {
  await downloadFile('/api/backup', 'vxp-backup.json');
}

export async function createBackup(): Promise<Blob> {
  return requestBlob('/api/backup', { method: 'POST' });
}

export async function downloadCreatedBackup(): Promise<void> {
  downloadBlob(await createBackup(), 'vxp-backup.json');
}

function csvCell(value: unknown): string {
  const text = String(value ?? '');
  const safe = /^[=+\-@\t\r]/.test(text) ? `'${text}` : text;
  return /[",\n\r]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe;
}

function offlineExport(kind: 'products' | 'sales', format: 'csv' | 'json'): void {
  const path = kind === 'products' ? '/api/products' : '/api/sales';
  const value = cachedGet(path, API_SOURCE) as Product[] | Sale[] | undefined;
  if (!value) throw new ApiError('No hay datos en caché para exportar offline.', 0);
  const filename = `vxp-${kind === 'products' ? 'productos' : 'ventas'}.${format}`;
  if (format === 'json') {
    downloadBlob(new Blob([JSON.stringify(value, null, 2)], { type: 'application/json' }), filename);
    return;
  }
  if (kind === 'products') {
    const products = value as Product[];
    const rows = products.map((product) => [product.id, product.sku, product.codigo_barras ?? '', product.name, product.category, product.price_cents, product.stock_on_hand_milesimas, product.stock_reserved_milesimas, product.revision]);
    const header = 'id,sku,codigo_barras,nombre,categoria,precio_centavos,existencias_milesimas,reservadas_milesimas,revision';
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
