import type { Product, ProductInput, Sale, SaleLineInput, Summary } from './types';

export interface PendingOperation {
  id: string;
  method: 'POST' | 'PUT' | 'DELETE';
  path: string;
  body: Record<string, unknown>;
  createdAt: string;
}

interface OfflineCache {
  products: Product[];
  sales: Sale[];
  summary: Summary | null;
  lowStock: Product[];
}

const CACHE_KEY = 'vxp.offline.cache';
const QUEUE_KEY = 'vxp.offline.queue';
const ID_MAP_KEY = 'vxp.offline.product-ids';
const emptyCache = (): OfflineCache => ({ products: [], sales: [], summary: null, lowStock: [] });

function read<T>(key: string, fallback: T): T {
  if (typeof localStorage === 'undefined') return fallback;
  try {
    const value = localStorage.getItem(key);
    return value ? (JSON.parse(value) as T) : fallback;
  } catch {
    return fallback;
  }
}

function write(key: string, value: unknown): void {
  if (typeof localStorage === 'undefined') return;
  try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* un storage lleno no debe bloquear la operación comercial */ }
}

function cache(): OfflineCache {
  return { ...emptyCache(), ...read<Partial<OfflineCache>>(CACHE_KEY, {}) };
}

function hasCachedData(): boolean {
  if (typeof localStorage === 'undefined') return false;
  try { return localStorage.getItem(CACHE_KEY) !== null; } catch { return false; }
}

function saveCache(value: OfflineCache): void { write(CACHE_KEY, value); }

export function pendingOperations(): PendingOperation[] {
  const value = read<PendingOperation[]>(QUEUE_KEY, []);
  return Array.isArray(value) ? value : [];
}

export function pendingCount(): number { return pendingOperations().length; }

function operationId(): string {
  if (typeof crypto !== 'undefined' && 'randomUUID' in crypto) return crypto.randomUUID();
  return `offline-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

export function enqueueOperation(
  method: PendingOperation['method'],
  path: string,
  body: Record<string, unknown>
): PendingOperation {
  const operation: PendingOperation = {
    id: operationId(), method, path, body, createdAt: new Date().toISOString()
  };
  write(QUEUE_KEY, [...pendingOperations(), operation]);
  return operation;
}

export function removeOperation(id: string): void {
  write(QUEUE_KEY, pendingOperations().filter((operation) => operation.id !== id));
}

function idMap(): Record<string, string> {
  const value = read<Record<string, string>>(ID_MAP_KEY, {});
  return value && typeof value === 'object' && !Array.isArray(value) ? value : {};
}

/** Conserva el ID temporal y actualiza la caché al confirmar el alta. */
export function rememberProductId(localId: string, serverId: string): void {
  write(ID_MAP_KEY, { ...idMap(), [localId]: serverId });
  if (localId === serverId) return;
  const current = cache();
  current.products = current.products.map((product) =>
    product.id === localId ? { ...product, id: serverId } : product
  );
  current.lowStock = current.lowStock.map((product) =>
    product.id === localId ? { ...product, id: serverId } : product
  );
  current.sales = current.sales.map((sale) => ({
    ...sale,
    lines: sale.lines.map((line) =>
      line.product_id === localId ? { ...line, product_id: serverId } : line
    )
  }));
  saveCache(current);
}

export function resolveProductId(id: string): string {
  return idMap()[id] || id;
}

/** Reescribe referencias de productos creados offline antes de reenviar. */
export function operationForSync(operation: PendingOperation): PendingOperation {
  const path = operation.path.replace(
    /^(\/api\/products\/)([^/]+)/,
    (_match: string, prefix: string, id: string) => `${prefix}${resolveProductId(id)}`
  );
  const body = { ...operation.body };
  if (typeof body.product_id === 'string') body.product_id = resolveProductId(body.product_id);
  if (Array.isArray(body.lines)) {
    body.lines = body.lines.map((line) => {
      if (typeof line !== 'object' || line === null) return line;
      const record = line as Record<string, unknown>;
      return typeof record.product_id === 'string'
        ? { ...record, product_id: resolveProductId(record.product_id) }
        : record;
    });
  }
  return { ...operation, path, body };
}

export function clearOfflineData(): void {
  if (typeof localStorage === 'undefined') return;
  localStorage.removeItem(CACHE_KEY);
  localStorage.removeItem(QUEUE_KEY);
  localStorage.removeItem(ID_MAP_KEY);
}

export function cacheGet(path: string, value: unknown): void {
  if (!path.startsWith('/api/') || path.includes('/auth/')) return;
  const current = cache();
  if (path === '/api/products' || path.startsWith('/api/products?')) {
    if (Array.isArray(value) && !path.includes('?')) current.products = value as Product[];
  } else if (path === '/api/sales' && Array.isArray(value)) {
    current.sales = value as Sale[];
  } else if (path === '/api/reports/summary' && value) {
    current.summary = value as Summary;
  } else if (path === '/api/reports/low-stock' && Array.isArray(value)) {
    current.lowStock = value as Product[];
  } else {
    const productMatch = path.match(/^\/api\/products\/([^/?]+)$/);
    if (productMatch && value) {
      const product = value as Product;
      current.products = [...current.products.filter((item) => item.id !== product.id), product];
    }
  }
  saveCache(current);
}

export function cachedGet(path: string): unknown {
  if (!hasCachedData()) return undefined;
  const current = cache();
  if (path === '/api/products' || path.startsWith('/api/products?')) {
    const search = new URLSearchParams(path.split('?')[1] || '').get('search')?.toLowerCase();
    if (!search) return current.products;
    return current.products.filter((product) =>
      `${product.name} ${product.sku} ${product.category || ''}`.toLowerCase().includes(search)
    );
  }
  if (path === '/api/sales') return current.sales;
  if (path === '/api/reports/summary') return current.summary ?? undefined;
  if (path === '/api/reports/low-stock') return current.lowStock;
  const productMatch = path.match(/^\/api\/products\/([^/?]+)$/);
  if (productMatch) return current.products.find((product) => product.id === productMatch[1]);
  return undefined;
}

function productFromInput(operation: PendingOperation): Product {
  const input = operation.body as unknown as ProductInput;
  const now = new Date().toISOString();
  return {
    id: operation.id,
    sku: String(input.sku || '').trim().toUpperCase(),
    name: String(input.name || '').trim(),
    category: input.category || null,
    price_cents: Number(input.price_cents),
    stock_on_hand: Number(input.stock_on_hand),
    stock_reserved: 0,
    low_stock_threshold: Number(input.low_stock_threshold),
    active: true,
    revision: 1,
    updated_at: now
  };
}

function requireProduct(current: OfflineCache, id: string): Product {
  const product = current.products.find((item) => item.id === id && item.active);
  if (!product) throw new Error('Sin conexión: el producto no está disponible en la caché local.');
  return product;
}

function checkRevision(product: Product, expected: unknown): void {
  if (expected !== undefined && Number(expected) !== product.revision) {
    throw new Error(`Conflicto de revisión: la versión local es ${product.revision}.`);
  }
}

/** Aplica la misma validación MVP a la copia offline antes de encolar. */
export function enqueueMutation(operation: PendingOperation): unknown {
  const current = cache();
  if (operation.method === 'POST' && operation.path === '/api/products') {
    const product = productFromInput(operation);
    if (
      !product.sku || !product.name ||
      !Number.isInteger(product.price_cents) || product.price_cents < 0 ||
      !Number.isInteger(product.stock_on_hand) || product.stock_on_hand < 0 ||
      !Number.isInteger(product.low_stock_threshold) || product.low_stock_threshold < 0
    ) {
      throw new Error('Los datos del producto no son válidos.');
    }
    if (current.products.some((item) => item.sku === product.sku && item.active)) {
      throw new Error('El SKU ya existe en la caché local.');
    }
    current.products.push(product);
    saveCache(current);
    return product;
  }

  if (operation.method === 'PUT' && operation.path.startsWith('/api/products/')) {
    const id = operation.path.split('/').pop()!;
    const product = requireProduct(current, id);
    checkRevision(product, operation.body.expected_revision);
    const input = operation.body as unknown as ProductInput;
    const sku = String(input.sku || product.sku).trim().toUpperCase();
    const name = String(input.name || product.name).trim();
    const price = Number(input.price_cents);
    const threshold = Number(input.low_stock_threshold);
    if (!sku || !name || !Number.isInteger(price) || price < 0 || !Number.isInteger(threshold) || threshold < 0) {
      throw new Error('Los datos del producto no son válidos.');
    }
    const updated: Product = {
      ...product,
      sku,
      name,
      category: input.category || null,
      price_cents: price,
      low_stock_threshold: threshold,
      revision: product.revision + 1,
      updated_at: new Date().toISOString()
    };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveCache(current);
    return updated;
  }

  if (operation.method === 'DELETE' && operation.path.startsWith('/api/products/')) {
    const id = operation.path.split('/')[3];
    const product = requireProduct(current, id);
    checkRevision(product, operation.body.expected_revision);
    const updated = { ...product, active: false, revision: product.revision + 1, updated_at: new Date().toISOString() };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveCache(current);
    return undefined;
  }

  if (operation.method === 'POST' && /\/stock$/.test(operation.path)) {
    const id = operation.path.split('/')[3];
    const product = requireProduct(current, id);
    checkRevision(product, operation.body.expected_revision);
    const delta = Number(operation.body.delta);
    if (!Number.isInteger(delta) || !delta || product.stock_on_hand + delta < 0) {
      throw new Error('El stock offline no puede ser negativo o la cantidad no es válida.');
    }
    if (typeof operation.body.reason !== 'string' || !operation.body.reason.trim()) {
      throw new Error('El movimiento de stock necesita una razón.');
    }
    const updated = { ...product, stock_on_hand: product.stock_on_hand + delta, revision: product.revision + 1, updated_at: new Date().toISOString() };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveCache(current);
    return updated;
  }

  if (operation.method === 'POST' && operation.path === '/api/sales') {
    const input = operation.body as unknown as { lines: SaleLineInput[] };
    if (!Array.isArray(input.lines) || !input.lines.length) throw new Error('La venta necesita líneas.');
    const quantities = new Map<string, number>();
    for (const line of input.lines) {
      if (!line || typeof line.product_id !== 'string' || !line.product_id.trim() ||
        !Number.isInteger(line.quantity) || line.quantity <= 0 ||
        !Number.isInteger(line.unit_price_cents) || line.unit_price_cents < 0) {
        throw new Error('Cantidad y precio de cada línea no son válidos.');
      }
      quantities.set(line.product_id, (quantities.get(line.product_id) || 0) + line.quantity);
    }
    for (const [id, quantity] of quantities) {
      const product = requireProduct(current, id);
      if (product.stock_on_hand - product.stock_reserved < quantity) {
        throw new Error(`Existentes insuficientes para ${product.name}.`);
      }
    }
    const lines = input.lines.map((line, index) => ({
      ...line,
      id: `${operation.id}-${index}`,
      line_total_cents: line.quantity * line.unit_price_cents
    }));
    const sale: Sale = {
      id: operation.id,
      lines,
      total_cents: lines.reduce((sum, line) => sum + line.line_total_cents, 0),
      revision: 1,
      created_at: new Date().toISOString()
    };
    current.products = current.products.map((product) => {
      const quantity = quantities.get(product.id);
      return quantity ? { ...product, stock_on_hand: product.stock_on_hand - quantity, revision: product.revision + 1, updated_at: sale.created_at } : product;
    });
    current.sales = [sale, ...current.sales];
    saveCache(current);
    return sale;
  }

  throw new Error('Operación offline no reconocida.');
}

export interface FlushResult {
  synced: number;
  remaining: number;
  error?: unknown;
}

/** Reenvía en orden; un error de red o conflicto detiene la cola sin perderla. */
export async function flushPendingOperations(
  send: (operation: PendingOperation) => Promise<void>
): Promise<FlushResult> {
  let synced = 0;
  for (const operation of pendingOperations()) {
    try {
      await send(operation);
      removeOperation(operation.id);
      synced += 1;
    } catch (error) {
      return { synced, remaining: pendingCount(), error };
    }
  }
  return { synced, remaining: pendingCount() };
}
