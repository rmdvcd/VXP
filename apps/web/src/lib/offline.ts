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
  lowStock: Product[] | null;
  productsComplete: boolean;
  salesComplete: boolean;
  summaryDirty: boolean;
  lowStockDirty: boolean;
}

const CACHE_KEY = 'vxp.offline.cache';
const QUEUE_KEY = 'vxp.offline.queue';
const ID_MAP_KEY = 'vxp.offline.product-ids';
const emptyCache = (): OfflineCache => ({
  products: [], sales: [], summary: null, lowStock: null,
  productsComplete: false, salesComplete: false,
  summaryDirty: true, lowStockDirty: true
});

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
  try { localStorage.setItem(key, JSON.stringify(value)); } catch {
    throw new Error('No se pudo guardar la información offline en este navegador.');
  }
}

function cache(): OfflineCache {
  const stored = read<Partial<OfflineCache>>(CACHE_KEY, {});
  const value = stored && typeof stored === 'object' && !Array.isArray(stored) ? stored : {};
  const current: OfflineCache = { ...emptyCache(), ...value };
  if (!('summaryDirty' in value) && value.summary) current.summaryDirty = false;
  if (!('lowStockDirty' in value) && Array.isArray(value.lowStock)) current.lowStockDirty = false;
  return current;
}

function hasCachedData(): boolean {
  if (typeof localStorage === 'undefined') return false;
  try { return localStorage.getItem(CACHE_KEY) !== null; } catch { return false; }
}

function saveCache(value: OfflineCache): void {
  try {
    write(CACHE_KEY, value);
  } catch {
    // La cola es obligatoria; la caché es solo un beneficio. Si no hay espacio,
    // se retira la copia anterior para no ofrecer datos obsoletos como actuales.
    try { localStorage.removeItem(CACHE_KEY); } catch { /* almacenamiento no disponible */ }
  }
}

export function pendingOperations(): PendingOperation[] {
  const value = read<PendingOperation[]>(QUEUE_KEY, []);
  return Array.isArray(value) ? value : [];
}

export function pendingCount(): number { return pendingOperations().length; }

export function createOperationId(): string {
  if (typeof crypto !== 'undefined') {
    if (typeof crypto.randomUUID === 'function') return crypto.randomUUID();
    const bytes = crypto.getRandomValues(new Uint8Array(16));
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
  }
  return `offline-${Date.now()}-${Math.random().toString(36).slice(2)}`;
}

export function enqueueOperation(
  method: PendingOperation['method'],
  path: string,
  body: Record<string, unknown>,
  id = createOperationId()
): PendingOperation {
  const operation: PendingOperation = {
    id, method, path, body, createdAt: new Date().toISOString()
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
  current.lowStock = current.lowStock?.map((product) =>
    product.id === localId ? { ...product, id: serverId } : product
  ) ?? null;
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
  for (const key of [CACHE_KEY, QUEUE_KEY, ID_MAP_KEY]) {
    try { localStorage.removeItem(key); } catch { /* la limpieza debe continuar con las demás claves */ }
  }
}

export function cacheGet(path: string, value: unknown): void {
  if (!path.startsWith('/api/') || path.includes('/auth/')) return;
  const current = cache();
  if (path === '/api/products' || path.startsWith('/api/products?')) {
    if (Array.isArray(value) && !path.includes('?')) {
      current.products = value as Product[];
      current.productsComplete = true;
      current.summaryDirty = true;
      current.lowStockDirty = true;
    }
  } else if (path === '/api/sales' && Array.isArray(value)) {
    current.sales = value as Sale[];
    current.salesComplete = true;
    if (current.productsComplete) current.summaryDirty = true;
  } else if (path === '/api/reports/summary' && value) {
    current.summary = value as Summary;
    current.summaryDirty = false;
  } else if (path === '/api/reports/low-stock' && Array.isArray(value)) {
    current.lowStock = value as Product[];
    current.lowStockDirty = false;
  } else {
    const productMatch = path.match(/^\/api\/products\/([^/?]+)$/);
    if (productMatch && value) {
      const product = value as Product;
      current.products = [...current.products.filter((item) => item.id !== product.id), product];
      current.summaryDirty = true;
      current.lowStockDirty = true;
    }
  }
  try {
    saveCache(current);
  } catch {
    // Una lectura online válida no debe fallar si el caché no tiene espacio.
  }
}

export function cachedGet(path: string): unknown {
  if (!hasCachedData()) return undefined;
  const current = cache();
  if (path === '/api/products' || path.startsWith('/api/products?')) {
    const activeProducts = current.products.filter((product) => product.active);
    const search = new URLSearchParams(path.split('?')[1] || '').get('search')?.toLowerCase();
    if (!search) return activeProducts;
    return activeProducts.filter((product) =>
      `${product.name} ${product.sku} ${product.category || ''}`.toLowerCase().includes(search)
    );
  }
  if (path === '/api/sales') return current.sales;
  if (path === '/api/reports/summary') {
    if (current.summaryDirty) {
      const derived = deriveSummary(current);
      if (derived === null) return undefined;
      current.summary = derived;
      current.summaryDirty = false;
    }
    return current.summary ?? undefined;
  }
  if (path === '/api/reports/low-stock') {
    if (current.lowStockDirty) {
      const derived = deriveLowStock(current);
      if (derived === null) return undefined;
      current.lowStock = derived;
      current.lowStockDirty = false;
    }
    return current.lowStock ?? undefined;
  }
  const productMatch = path.match(/^\/api\/products\/([^/?]+)$/);
  if (productMatch) return current.products.find((product) => product.id === productMatch[1] && product.active);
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

function deriveLowStock(current: OfflineCache): Product[] | null {
  if (!current.productsComplete) return null;
  const result: Product[] = [];
  for (const product of current.products.filter((item) => item.active)) {
    const available = product.stock_on_hand - product.stock_reserved;
    if (!Number.isSafeInteger(available)) return null;
    if (available <= product.low_stock_threshold) result.push(product);
  }
  return result;
}

function deriveSummary(current: OfflineCache): Summary | null {
  if (!current.productsComplete || !current.salesComplete) return null;
  const lowStock = deriveLowStock(current);
  if (lowStock === null) return null;
  const active = current.products.filter((product) => product.active);
  let inventoryValue = 0;
  for (const product of active) {
    inventoryValue += product.price_cents * product.stock_on_hand;
    if (!Number.isSafeInteger(inventoryValue)) return null;
  }

  const start = new Date();
  start.setUTCHours(0, 0, 0, 0);
  const end = new Date(start);
  end.setUTCDate(end.getUTCDate() + 1);
  let salesToday = 0;
  let revenue = 0;
  for (const sale of current.sales) {
    const created = new Date(sale.created_at);
    if (created >= start && created < end) {
      salesToday += 1;
      revenue += sale.total_cents;
      if (!Number.isSafeInteger(revenue)) return null;
    }
  }
  return {
    products: active.length,
    low_stock: lowStock.length,
    sales_today: salesToday,
    revenue_today_cents: revenue,
    inventory_value_cents: inventoryValue
  };
}

function refreshDerivedCache(current: OfflineCache): void {
  current.lowStock = deriveLowStock(current);
  current.lowStockDirty = current.lowStock === null;
  current.summary = deriveSummary(current);
  current.summaryDirty = current.summary === null;
}

function saveMutationCache(current: OfflineCache): void {
  refreshDerivedCache(current);
  saveCache(current);
}

/** Aplica la misma validación MVP a la copia offline antes de encolar. */
export function enqueueMutation(operation: PendingOperation): unknown {
  const current = cache();
  if (operation.method === 'POST' && operation.path === '/api/products') {
    const product = productFromInput(operation);
    if (
      !product.sku || !product.name ||
      !Number.isSafeInteger(product.price_cents) || product.price_cents < 0 ||
      !Number.isSafeInteger(product.stock_on_hand) || product.stock_on_hand < 0 ||
      !Number.isSafeInteger(product.low_stock_threshold) || product.low_stock_threshold < 0
    ) {
      throw new Error('Los datos del producto no son válidos.');
    }
    if (current.products.some((item) => item.sku === product.sku && item.active)) {
      throw new Error('El SKU ya existe en la caché local.');
    }
    current.products.push(product);
    saveMutationCache(current);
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
    if (!sku || !name || !Number.isSafeInteger(price) || price < 0 || !Number.isSafeInteger(threshold) || threshold < 0) {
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
    saveMutationCache(current);
    return updated;
  }

  if (operation.method === 'DELETE' && operation.path.startsWith('/api/products/')) {
    const id = operation.path.split('/')[3];
    const product = requireProduct(current, id);
    checkRevision(product, operation.body.expected_revision);
    const updated = { ...product, active: false, revision: product.revision + 1, updated_at: new Date().toISOString() };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveMutationCache(current);
    return undefined;
  }

  if (operation.method === 'POST' && /\/stock$/.test(operation.path)) {
    const id = operation.path.split('/')[3];
    const product = requireProduct(current, id);
    checkRevision(product, operation.body.expected_revision);
    const delta = Number(operation.body.delta);
    const nextStock = product.stock_on_hand + delta;
    if (!Number.isSafeInteger(delta) || !delta || !Number.isSafeInteger(nextStock) || nextStock < 0) {
      throw new Error('El stock offline no puede ser negativo o la cantidad no es válida.');
    }
    if (typeof operation.body.reason !== 'string' || !operation.body.reason.trim()) {
      throw new Error('El movimiento de stock necesita una razón.');
    }
    const updated = { ...product, stock_on_hand: nextStock, revision: product.revision + 1, updated_at: new Date().toISOString() };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveMutationCache(current);
    return updated;
  }

  if (operation.method === 'POST' && operation.path === '/api/sales') {
    const input = operation.body as unknown as { lines: SaleLineInput[] };
    if (!Array.isArray(input.lines) || !input.lines.length) throw new Error('La venta necesita líneas.');
    const quantities = new Map<string, number>();
    for (const line of input.lines) {
      if (!line || typeof line.product_id !== 'string' || !line.product_id.trim() ||
        !Number.isSafeInteger(line.quantity) || line.quantity <= 0 ||
        !Number.isSafeInteger(line.unit_price_cents) || line.unit_price_cents < 0) {
        throw new Error('Cantidad y precio de cada línea no son válidos.');
      }
      const lineTotal = line.quantity * line.unit_price_cents;
      const quantity = (quantities.get(line.product_id) || 0) + line.quantity;
      if (!Number.isSafeInteger(lineTotal) || !Number.isSafeInteger(quantity)) {
        throw new Error('La venta excede el rango numérico permitido.');
      }
      quantities.set(line.product_id, quantity);
    }
    for (const [id, quantity] of quantities) {
      const product = requireProduct(current, id);
      const available = product.stock_on_hand - product.stock_reserved;
      if (!Number.isSafeInteger(available) || available < quantity) {
        throw new Error(`Existentes insuficientes para ${product.name}.`);
      }
    }
    const lines = input.lines.map((line, index) => ({
      ...line,
      id: `${operation.id}-${index}`,
      line_total_cents: line.quantity * line.unit_price_cents
    }));
    const totalCents = lines.reduce((sum, line) => sum + line.line_total_cents, 0);
    if (!Number.isSafeInteger(totalCents)) throw new Error('La venta excede el rango numérico permitido.');
    const sale: Sale = {
      id: operation.id,
      lines,
      total_cents: totalCents,
      revision: 1,
      created_at: new Date().toISOString()
    };
    current.products = current.products.map((product) => {
      const quantity = quantities.get(product.id);
      return quantity ? { ...product, stock_on_hand: product.stock_on_hand - quantity, revision: product.revision + 1, updated_at: sale.created_at } : product;
    });
    current.sales = [sale, ...current.sales];
    saveMutationCache(current);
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
