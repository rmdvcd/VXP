import type { Contact, Product, ProductInput, PurchaseOrder, Sale, SaleDetail, SaleLineInput, Settings, Summary, SyncChanges } from './types';

export interface PendingOperation {
  id: string;
  method: 'POST' | 'PUT' | 'DELETE';
  path: string;
  body: Record<string, unknown>;
  createdAt: string;
}

interface OfflineMetadata {
  source: string;
  updatedAt: string;
}

export interface CachedPage {
  items: unknown[];
  total: number | null;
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
  customers: Contact[] | null;
  suppliers: Contact[] | null;
  customersComplete: boolean;
  suppliersComplete: boolean;
  customersIncludeInactive: boolean;
  suppliersIncludeInactive: boolean;
  purchaseOrders: PurchaseOrder[] | null;
  purchaseOrdersComplete: boolean;
  saleDetails: SaleDetail[] | null;
  saleDetailsComplete: boolean;
  settings: Settings | null;
  pages: Record<string, CachedPage>;
  metadata: OfflineMetadata | null;
}

const CACHE_KEY = 'vxp.offline.cache';
const QUEUE_KEY = 'vxp.offline.queue';
const ID_MAP_KEY = 'vxp.offline.product-ids';
const emptyCache = (): OfflineCache => ({
  products: [], sales: [], summary: null, lowStock: null,
  productsComplete: false, salesComplete: false,
  summaryDirty: true, lowStockDirty: true,
  customers: null, suppliers: null,
  customersComplete: false, suppliersComplete: false,
  customersIncludeInactive: false, suppliersIncludeInactive: false,
  purchaseOrders: null, purchaseOrdersComplete: false,
  saleDetails: null, saleDetailsComplete: false, settings: null,
  pages: {}, metadata: null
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
  // Los campos nuevos se infieren con cautela: una lista de contactos
  // activa no se presenta como una lista completa que incluye archivados.
  if (!('customersComplete' in value)) current.customersComplete = Array.isArray(value.customers);
  if (!('suppliersComplete' in value)) current.suppliersComplete = Array.isArray(value.suppliers);
  if (!('purchaseOrdersComplete' in value)) current.purchaseOrdersComplete = Array.isArray(value.purchaseOrders);
  if (!('saleDetailsComplete' in value)) current.saleDetailsComplete = Array.isArray(value.saleDetails);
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
  invalidatePages(current);
  current.saleDetails = current.saleDetails?.map((detail) => ({
    ...detail,
    sale: {
      ...detail.sale,
      lines: detail.sale.lines.map((line) =>
        line.product_id === localId ? { ...line, product_id: serverId } : line
      )
    }
  })) || null;
  saveCache(current);
}

/** Reemplaza una venta temporal por la respuesta autoritativa. */
export function rememberSaleId(localId: string, serverSale: Sale): void {
  const current = cache();
  const localDetail = current.saleDetails?.find((detail) => detail.sale.id === localId);
  const existingDetail = current.saleDetails?.find((detail) => detail.sale.id === serverSale.id);
  const withoutLocalSale = current.sales.filter((sale) => sale.id !== localId);
  current.sales = withoutLocalSale.some((sale) => sale.id === serverSale.id)
    ? withoutLocalSale.map((sale) => sale.id === serverSale.id ? serverSale : sale)
    : [serverSale, ...withoutLocalSale];
  if (current.saleDetails) {
    const metadata = localDetail?.metadata || existingDetail?.metadata;
    current.saleDetails = current.saleDetails.filter((detail) =>
      detail.sale.id !== localId && detail.sale.id !== serverSale.id
    );
    if (metadata) {
      current.saleDetails.unshift({
        sale: serverSale,
        metadata: { ...metadata, sale_id: serverSale.id }
      });
    }
  }
  // Confirmar una venta no convierte una caché parcial en una lista completa.
  current.summaryDirty = true;
  invalidatePages(current);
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

function mergeById<T extends { id: string }>(current: T[] | null, incoming: T[], replace: boolean): T[] {
  if (replace) return incoming;
  const merged = new Map<string, T>((current || []).map((item) => [item.id, item]));
  for (const item of incoming) merged.set(item.id, item);
  return [...merged.values()];
}

function mergeSaleDetails(current: SaleDetail[] | null, incoming: SaleDetail[]): SaleDetail[] {
  const merged = new Map<string, SaleDetail>((current || []).map((detail) => [detail.sale.id, detail]));
  for (const detail of incoming) merged.set(detail.sale.id, detail);
  return [...merged.values()];
}

function saleIsCancelledIn(current: OfflineCache, saleId: string): boolean {
  return current.saleDetails?.some((detail) =>
    detail.sale.id === saleId && detail.metadata.status === 'cancelled'
  ) === true;
}

/** Exportado para que los reportes offline respeten el estado de la venta. */
export function isSaleCancelled(saleId: string): boolean {
  return saleIsCancelledIn(cache(), saleId);
}

export function applySyncChanges(changes: SyncChanges, source = 'same-origin', replace = false): void {
  const current = cache();
  let inventoryChanged = false;
  let salesChanged = false;

  if (Array.isArray(changes.products)) {
    current.products = mergeById(current.products, changes.products, replace);
    if (replace) current.productsComplete = true;
    inventoryChanged = true;
  } else if (replace) {
    current.productsComplete = false;
  }
  if (Array.isArray(changes.sales)) {
    current.sales = mergeById(current.sales, changes.sales, replace);
    if (replace) current.salesComplete = true;
    salesChanged = true;
  } else if (replace) {
    current.salesComplete = false;
  }

  if (replace) {
    current.customers = Array.isArray(changes.customers) ? changes.customers : null;
    current.customersComplete = Array.isArray(changes.customers);
    // sync_changes_extended siempre lista contactos, incluidos los archivados.
    current.customersIncludeInactive = Array.isArray(changes.customers);
    current.suppliers = Array.isArray(changes.suppliers) ? changes.suppliers : null;
    current.suppliersComplete = Array.isArray(changes.suppliers);
    current.suppliersIncludeInactive = Array.isArray(changes.suppliers);
    current.purchaseOrders = Array.isArray(changes.purchase_orders) ? changes.purchase_orders : null;
    current.purchaseOrdersComplete = Array.isArray(changes.purchase_orders);
    current.saleDetails = Array.isArray(changes.sale_details) ? changes.sale_details : null;
    current.saleDetailsComplete = Array.isArray(changes.sale_details);
  } else {
    if (Array.isArray(changes.customers)) current.customers = mergeById(current.customers, changes.customers, false);
    if (Array.isArray(changes.suppliers)) current.suppliers = mergeById(current.suppliers, changes.suppliers, false);
    if (Array.isArray(changes.purchase_orders)) current.purchaseOrders = mergeById(current.purchaseOrders, changes.purchase_orders, false);
    if (Array.isArray(changes.sale_details)) {
      current.saleDetails = mergeSaleDetails(current.saleDetails, changes.sale_details);
      salesChanged = true;
    }
  }

  if (Array.isArray(changes.tombstones)) {
    for (const tombstone of changes.tombstones) {
      if (tombstone.entity_type === 'product') {
        current.products = current.products.map((product) =>
          product.id === tombstone.entity_id ? { ...product, active: false } : product
        );
        inventoryChanged = true;
      } else if (tombstone.entity_type === 'customer') {
        current.customers = current.customers?.map((contact) =>
          contact.id === tombstone.entity_id ? { ...contact, active: false } : contact
        ) || null;
      } else if (tombstone.entity_type === 'supplier') {
        current.suppliers = current.suppliers?.map((contact) =>
          contact.id === tombstone.entity_id ? { ...contact, active: false } : contact
        ) || null;
      }
    }
  }
  if (changes.settings) current.settings = changes.settings;
  if (inventoryChanged) {
    current.summaryDirty = true;
    current.lowStockDirty = true;
  }
  if (salesChanged) current.summaryDirty = true;
  invalidatePages(current);
  current.metadata = { source, updatedAt: new Date().toISOString() };
  saveCache(current);
}

function saleDetailPathId(path: string): string | null {
  const match = path.match(/^\/api\/sales\/([^/?]+)$/);
  if (!match) return null;
  try { return decodeURIComponent(match[1]); } catch { return null; }
}

function contactCacheMode(path: string, collection: 'customers' | 'suppliers'): 'active' | 'all' | null {
  const collectionPath = `/api/${collection}`;
  if (path === collectionPath) return 'active';
  if (!path.startsWith(`${collectionPath}?`)) return null;
  const query = new URLSearchParams(path.split('?')[1] || '');
  if ([...query.keys()].some((key) => key !== 'include_inactive')) return null;
  return query.get('include_inactive') === 'true' ? 'all' : 'active';
}

const listPaths = new Set([
  '/api/products', '/api/sales', '/api/customers', '/api/suppliers',
  '/api/users', '/api/purchase-orders'
]);

function pathname(path: string): string { return path.split('?')[0]; }

function paginationQuery(path: string): URLSearchParams | null {
  if (!listPaths.has(pathname(path)) || !path.includes('?')) return null;
  const query = new URLSearchParams(path.split('?')[1] || '');
  return query.has('limit') || query.has('offset') ? query : null;
}

function withoutPagination(path: string): string {
  const [base, rawQuery = ''] = path.split('?');
  const query = new URLSearchParams(rawQuery);
  query.delete('limit');
  query.delete('offset');
  const suffix = query.toString();
  return suffix ? `${base}?${suffix}` : base;
}

function validTotal(value: unknown): number | null {
  return typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : null;
}

function pageValues(query: URLSearchParams): { limit: number; offset: number } | null {
  const values: Record<'limit' | 'offset', number> = { limit: 50, offset: 0 };
  for (const name of ['limit', 'offset'] as const) {
    const raw = query.getAll(name);
    if (raw.length > 1 || (raw.length === 1 && !/^\d+$/.test(raw[0]))) return null;
    if (raw.length === 1) {
      const parsed = Number(raw[0]);
      if (!Number.isSafeInteger(parsed)) return null;
      values[name] = parsed;
    }
  }
  return {
    limit: Math.min(100, Math.max(1, values.limit)),
    offset: values.offset
  };
}

function collectionForPath(path: string): string | null {
  const base = pathname(path);
  if (base === '/api/products' || base.startsWith('/api/products/')) return '/api/products';
  if (base === '/api/sales' || base.startsWith('/api/sales/')) return '/api/sales';
  if (base === '/api/customers' || base.startsWith('/api/customers/')) return '/api/customers';
  if (base === '/api/suppliers' || base.startsWith('/api/suppliers/')) return '/api/suppliers';
  if (base === '/api/users' || base.startsWith('/api/users/')) return '/api/users';
  if (base === '/api/purchase-orders' || base.startsWith('/api/purchase-orders/')) return '/api/purchase-orders';
  return null;
}

function invalidatePages(current: OfflineCache, collection?: string): void {
  if (!current.pages) return;
  if (!collection) {
    current.pages = {};
    return;
  }
  current.pages = Object.fromEntries(
    Object.entries(current.pages).filter(([path]) => pathname(path) !== collection)
  );
}

function collectionComplete(path: string, current: OfflineCache): boolean {
  switch (pathname(path)) {
    case '/api/products': return current.productsComplete;
    case '/api/sales': return current.salesComplete;
    case '/api/customers': return current.customersComplete;
    case '/api/suppliers': return current.suppliersComplete;
    case '/api/purchase-orders': return current.purchaseOrdersComplete;
    default: return false;
  }
}

/** Devuelve una página cacheada o la deriva de una colección completa. */
export function cachedPage(path: string, source = 'same-origin'): CachedPage | undefined {
  if (!hasCachedData()) return undefined;
  const current = cache();
  if (current.metadata && current.metadata.source !== source) return undefined;
  const query = paginationQuery(path);
  if (!query) return undefined;
  const values = pageValues(query);
  if (!values) return undefined;

  // Una colección completa es más reciente que cualquier página guardada:
  // se deriva primero para no reutilizar una página que ya quedó obsoleta.
  const base = withoutPagination(path);
  if (collectionComplete(base, current)) {
    const value = cachedGet(base, source);
    if (Array.isArray(value)) {
      return {
        items: value.slice(values.offset, values.offset + values.limit),
        total: value.length
      };
    }
  }

  const stored = current.pages?.[path];
  if (stored && Array.isArray(stored.items)) {
    return { items: stored.items, total: validTotal(stored.total) };
  }
  return undefined;
}

export function cacheGet(
  path: string,
  value: unknown,
  source = 'same-origin',
  total: number | null = null
): void {
  if (!path.startsWith('/api/') || path.includes('/auth/')) return;
  const current = cache();
  current.metadata = { source, updatedAt: new Date().toISOString() };
  const pageQuery = paginationQuery(path);
  if (!pageQuery) {
    const collection = collectionForPath(path);
    if (collection) invalidatePages(current, collection);
  }
  if (pageQuery && Array.isArray(value)) {
    current.pages ||= {};
    current.pages[path] = { items: value, total: validTotal(total) };
  } else if (path === '/api/products' || path.startsWith('/api/products?')) {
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
  } else if (contactCacheMode(path, 'customers') && Array.isArray(value)) {
    current.customers = value as Contact[];
    current.customersComplete = true;
    current.customersIncludeInactive = contactCacheMode(path, 'customers') === 'all';
  } else if (contactCacheMode(path, 'suppliers') && Array.isArray(value)) {
    current.suppliers = value as Contact[];
    current.suppliersComplete = true;
    current.suppliersIncludeInactive = contactCacheMode(path, 'suppliers') === 'all';
  } else if (path === '/api/purchase-orders' && Array.isArray(value)) {
    current.purchaseOrders = value as PurchaseOrder[];
    current.purchaseOrdersComplete = true;
  } else if (path === '/api/settings' && value) {
    current.settings = value as Settings;
  } else if (path === '/api/reports/summary' && value) {
    current.summary = value as Summary;
    current.summaryDirty = false;
  } else if (path === '/api/reports/low-stock' && Array.isArray(value)) {
    current.lowStock = value as Product[];
    current.lowStockDirty = false;
  } else if (saleDetailPathId(path) && value) {
    const detail = value as SaleDetail;
    if (detail.sale?.id && detail.metadata?.sale_id) {
      current.saleDetails = [detail, ...(current.saleDetails || []).filter((item) => item.sale.id !== detail.sale.id)];
      current.sales = [detail.sale, ...current.sales.filter((item) => item.id !== detail.sale.id)];
      current.summaryDirty = true;
    }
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

export function cachedGet(path: string, source = 'same-origin'): unknown {
  if (!hasCachedData()) return undefined;
  const current = cache();
  if (current.metadata && current.metadata.source !== source) return undefined;
  if (paginationQuery(path)) return cachedPage(path, source)?.items;
  if (path === '/api/products' || path.startsWith('/api/products?')) {
    const activeProducts = current.products.filter((product) => product.active);
    const search = new URLSearchParams(path.split('?')[1] || '').get('search')?.trim().toLowerCase();
    if (!search) return activeProducts;
    return activeProducts.filter((product) =>
      `${product.name} ${product.sku} ${product.category || ''}`.toLowerCase().includes(search)
    );
  }
  if (path === '/api/sales') return current.sales;
  if (path === '/api/customers' || path.startsWith('/api/customers?')) {
    if (!current.customersComplete || !current.customers) return undefined;
    const query = new URLSearchParams(path.split('?')[1] || '');
    const includeInactive = query.get('include_inactive') === 'true';
    if (includeInactive && !current.customersIncludeInactive) return undefined;
    const search = query.get('search')?.toLowerCase();
    return current.customers
      .filter((contact) => includeInactive || contact.active)
      .filter((contact) => !search || `${contact.name} ${contact.email || ''}`.toLowerCase().includes(search));
  }
  if (path === '/api/suppliers' || path.startsWith('/api/suppliers?')) {
    if (!current.suppliersComplete || !current.suppliers) return undefined;
    const includeInactive = new URLSearchParams(path.split('?')[1] || '').get('include_inactive') === 'true';
    if (includeInactive && !current.suppliersIncludeInactive) return undefined;
    return current.suppliers.filter((contact) => includeInactive || contact.active);
  }
  if (path === '/api/purchase-orders') return current.purchaseOrdersComplete ? current.purchaseOrders || undefined : undefined;
  if (path === '/api/settings') return current.settings || undefined;
  const saleDetailId = saleDetailPathId(path);
  if (saleDetailId) return current.saleDetails?.find((detail) => detail.sale.id === saleDetailId);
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

export function offlineMetadata(): OfflineMetadata | null {
  const metadata = cache().metadata;
  return metadata ? { ...metadata } : null;
}

export function offlineCacheIsStale(maxAgeMs = 24 * 60 * 60 * 1000): boolean {
  const metadata = cache().metadata;
  if (!metadata) return true;
  const updated = Date.parse(metadata.updatedAt);
  return !Number.isFinite(updated) || Date.now() - updated > maxAgeMs;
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
    const lineValue = product.price_cents * product.stock_on_hand;
    if (!Number.isSafeInteger(lineValue)) return null;
    inventoryValue += lineValue;
    if (!Number.isSafeInteger(inventoryValue)) return null;
  }

  // El servidor agrupa el resumen en el día local configurado, no en UTC.
  const offset = current.settings?.utc_offset_minutes ?? 0;
  if (!Number.isSafeInteger(offset)) return null;
  const boundedOffset = Math.max(-840, Math.min(840, offset));
  const localNow = new Date(Date.now() + boundedOffset * 60_000);
  const start = Date.UTC(
    localNow.getUTCFullYear(), localNow.getUTCMonth(), localNow.getUTCDate()
  ) - boundedOffset * 60_000;
  const end = start + 86_400_000;
  let salesToday = 0;
  let revenue = 0;
  for (const sale of current.sales) {
    if (saleIsCancelledIn(current, sale.id)) continue;
    const created = Date.parse(sale.created_at);
    if (!Number.isFinite(created) || !Number.isSafeInteger(sale.total_cents)) return null;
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
  invalidatePages(current);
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
    const input = operation.body as unknown as {
      lines: SaleLineInput[];
      customer_id?: string | null;
      payment_method?: string | null;
      notes?: string | null;
      discount_cents?: number;
      tax_cents?: number;
    };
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
    const subtotalCents = lines.reduce((sum, line) => sum + line.line_total_cents, 0);
    const discountCents = Number(input.discount_cents || 0);
    const taxCents = Number(input.tax_cents || 0);
    if (!Number.isSafeInteger(subtotalCents) || !Number.isSafeInteger(discountCents) || discountCents < 0 ||
      !Number.isSafeInteger(taxCents) || taxCents < 0) {
      throw new Error('El descuento, impuesto o total no es válido.');
    }
    const totalCents = subtotalCents + taxCents - discountCents;
    if (!Number.isSafeInteger(totalCents) || totalCents < 0) throw new Error('La venta excede el rango numérico permitido.');
    const sale: Sale = {
      id: operation.id,
      lines,
      total_cents: totalCents,
      revision: 1,
      created_at: new Date().toISOString()
    };
    const metadata = {
      sale_id: sale.id,
      status: 'completed',
      customer_id: input.customer_id || null,
      payment_method: input.payment_method || null,
      notes: input.notes || null,
      discount_cents: discountCents,
      tax_cents: taxCents,
      revision: 1,
      updated_at: sale.created_at,
      cancelled_at: null,
      cancellation_reason: null
    };
    current.saleDetails = [
      { sale, metadata },
      ...(current.saleDetails || []).filter((detail) => detail.sale.id !== sale.id)
    ];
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
