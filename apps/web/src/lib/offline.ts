import type { BusinessModule, BusinessRecord, Branch, Contact, Product, ProductInput, Sale, SaleDetail, SaleLineInput, Settings, StockMovement, StockReservation, StockTransfer, Summary, SyncChanges } from './types';
import { subtotalCents as calculateSubtotalCents } from './quantity';
import {
  normalizeApiValue,
  normalizeOfflineCache,
  normalizePendingOperation,
  normalizeSyncChanges
} from './legacy';

export interface PendingOperation {
  id: string;
  method: 'POST' | 'PUT' | 'DELETE';
  path: string;
  body: Record<string, unknown>;
  createdAt: string;
  /** Sucursal efectiva al encolar; ausente en colas legacy (main). */
  branchId?: string;
}

interface OfflineMetadata {
  source: string;
  updatedAt: string;
}

export interface CachedPage {
  items: unknown[];
  total: number | null;
}

interface OfflineConsumption {
  reservation_id: string;
  sale_id: string;
  quantity_milesimas: number;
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
  customersComplete: boolean;
  customersIncludeInactive: boolean;
  branches: Branch[] | null;
  reservations: StockReservation[] | null;
  transfers: StockTransfer[] | null;
  reservationConsumptions: OfflineConsumption[];
  saleDetails: SaleDetail[] | null;
  saleDetailsComplete: boolean;
  /** Null diferencia una colección no recibida de una lista completa. */
  stockMovements: StockMovement[] | null;
  stockMovementsDeletedComplete: boolean;
  businessRecords: BusinessRecord[] | null;
  businessRecordsDeletedComplete: Partial<Record<BusinessModule, boolean>>;
  settings: Settings | null;
  pages: Record<string, CachedPage>;
  metadata: OfflineMetadata | null;
}

const CACHE_KEY = 'vxp.offline.cache';
const QUEUE_KEY = 'vxp.offline.queue';
const ID_MAP_KEY = 'vxp.offline.product-ids';
const RESERVATION_ID_MAP_KEY = 'vxp.offline.reservation-ids';
const TRANSFER_ID_MAP_KEY = 'vxp.offline.transfer-ids';
const SALE_ID_MAP_KEY = 'vxp.offline.sale-ids';
const BRANCH_KEY = 'vxp.offline.branch';
const DEFAULT_BRANCH = 'main';

function scopedKey(base: string, branch: string): string {
  return branch === DEFAULT_BRANCH ? base : `${base}.${branch}`;
}

function cacheKey(branch = getActiveBranch()): string { return scopedKey(CACHE_KEY, branch); }
function queueKey(branch = getActiveBranch()): string { return scopedKey(QUEUE_KEY, branch); }
function idMapKey(branch = getActiveBranch()): string { return scopedKey(ID_MAP_KEY, branch); }
function reservationIdMapKey(branch = getActiveBranch()): string { return scopedKey(RESERVATION_ID_MAP_KEY, branch); }
function transferIdMapKey(branch = getActiveBranch()): string { return scopedKey(TRANSFER_ID_MAP_KEY, branch); }
function saleIdMapKey(branch = getActiveBranch()): string { return scopedKey(SALE_ID_MAP_KEY, branch); }

export function getActiveBranch(): string {
  const branch = read<string>(BRANCH_KEY, DEFAULT_BRANCH);
  return typeof branch === 'string' && branch.trim() ? branch.trim() : DEFAULT_BRANCH;
}

export function setActiveBranch(branchId: string): void {
  const branch = branchId.trim();
  if (!branch || branch.length > 128) throw new Error('Sucursal no válida.');
  write(BRANCH_KEY, branch);
}

function branchMatches(entity: { branch_id?: string }, branch = getActiveBranch()): boolean {
  // Los registros anteriores a las sucursales pertenecen a main; no deben
  // duplicarse en las cachés de otras sucursales.
  return (entity.branch_id || DEFAULT_BRANCH) === branch;
}

function scopedEntities<T extends { branch_id?: string }>(items: T[], branch = getActiveBranch()): T[] {
  return items.filter((item) => branchMatches(item, branch));
}

function transferMatches(transfer: StockTransfer, branch = getActiveBranch()): boolean {
  return transfer.from_branch_id === branch || transfer.to_branch_id === branch;
}

const BUSINESS_MODULES: BusinessModule[] = [
  'cuadre', 'contabilidad', 'monedas', 'precios', 'fichas-costo', 'fiados', 'licencia', 'impresiones'
];

function businessModule(value: string): BusinessModule | null {
  return (BUSINESS_MODULES as string[]).includes(value) ? value as BusinessModule : null;
}

function movementListMode(path: string): 'active' | 'all' | null {
  const base = pathname(path);
  if (base !== '/api/movements') return null;
  if (path === base) return 'active';
  if (!path.startsWith(`${base}?`)) return null;
  const query = new URLSearchParams(path.split('?')[1] || '');
  if ([...query.keys()].some((key) => key !== 'include_deleted')) return null;
  return query.get('include_deleted') === 'true' ? 'all' : 'active';
}

function movementDetailPathId(path: string): string | null {
  const match = path.match(/^\/api\/movements\/([^/?]+)$/);
  if (!match) return null;
  try { return decodeURIComponent(match[1]); } catch { return null; }
}

function businessListPath(path: string): { module: BusinessModule; includeDeleted: boolean } | null {
  const base = pathname(path);
  const match = base.match(/^\/api\/business\/([^/]+)$/);
  if (!match) return null;
  let rawModule: string;
  try { rawModule = decodeURIComponent(match[1]); } catch { return null; }
  const module = businessModule(rawModule);
  if (!module) return null;
  if (path === base) return { module, includeDeleted: false };
  if (!path.startsWith(`${base}?`)) return null;
  const query = new URLSearchParams(path.split('?')[1] || '');
  if ([...query.keys()].some((key) => key !== 'include_deleted')) return null;
  return { module, includeDeleted: query.get('include_deleted') === 'true' };
}

function businessDetailPath(path: string): { module: BusinessModule; id: string } | null {
  const match = path.match(/^\/api\/business\/([^/]+)\/([^/?]+)$/);
  if (!match) return null;
  try {
    const module = businessModule(decodeURIComponent(match[1]));
    return module ? { module, id: decodeURIComponent(match[2]) } : null;
  } catch { return null; }
}

const emptyCache = (): OfflineCache => ({
  products: [], sales: [], summary: null, lowStock: null,
  productsComplete: false, salesComplete: false,
  summaryDirty: true, lowStockDirty: true,
  customers: null,
  customersComplete: false,
  customersIncludeInactive: false,
  branches: null, reservations: null, transfers: null, reservationConsumptions: [],
  saleDetails: null, saleDetailsComplete: false,
  stockMovements: null, stockMovementsDeletedComplete: false,
  businessRecords: null, businessRecordsDeletedComplete: {}, settings: null,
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

function cache(branch = getActiveBranch()): OfflineCache {
  const stored = read<Partial<OfflineCache>>(cacheKey(branch), {});
  const value = stored && typeof stored === 'object' && !Array.isArray(stored) ? stored : {};
  const normalized = normalizeOfflineCache(value);
  if (normalized.changed) {
    try { write(cacheKey(branch), normalized.value); } catch { /* la caché se reconstruirá al guardar */ }
  }
  const current: OfflineCache = { ...emptyCache(), ...(normalized.value as Partial<OfflineCache>) };
  if (!('summaryDirty' in value) && value.summary) current.summaryDirty = false;
  if (!('lowStockDirty' in value) && Array.isArray(value.lowStock)) current.lowStockDirty = false;
  // Los campos nuevos se infieren con cautela: una lista de contactos
  // activa no se presenta como una lista completa que incluye archivados.
  if (!('customersComplete' in value)) current.customersComplete = Array.isArray(value.customers);
  if (!('saleDetailsComplete' in value)) current.saleDetailsComplete = Array.isArray(value.saleDetails);
  if (!Array.isArray(current.reservationConsumptions)) current.reservationConsumptions = [];
  if (typeof current.stockMovementsDeletedComplete !== 'boolean') current.stockMovementsDeletedComplete = false;
  if (!current.businessRecordsDeletedComplete || typeof current.businessRecordsDeletedComplete !== 'object' || Array.isArray(current.businessRecordsDeletedComplete)) {
    current.businessRecordsDeletedComplete = {};
  }
  return current;
}

function hasCachedData(branch = getActiveBranch()): boolean {
  if (typeof localStorage === 'undefined') return false;
  try { return localStorage.getItem(cacheKey(branch)) !== null; } catch { return false; }
}

function saveCache(value: OfflineCache, branch = getActiveBranch()): void {
  try {
    write(cacheKey(branch), value);
  } catch {
    // La cola es obligatoria; la caché es solo un beneficio. Si no hay espacio,
    // se retira la copia anterior para no ofrecer datos obsoletos como actuales.
    try { localStorage.removeItem(cacheKey(branch)); } catch { /* almacenamiento no disponible */ }
  }
}

export function pendingOperations(branch = getActiveBranch()): PendingOperation[] {
  const value = read<unknown>(queueKey(branch), []);
  if (!Array.isArray(value)) return [];
  return value.map((operation, index) => {
    try {
      return normalizePendingOperation(operation, branch) as unknown as PendingOperation;
    } catch (error) {
      throw new Error(`La operación offline ${index} no es compatible: ${error instanceof Error ? error.message : String(error)}`);
    }
  });
}

export function pendingCount(branch = getActiveBranch()): number { return pendingOperations(branch).length; }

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
  id = createOperationId(),
  branch = getActiveBranch()
): PendingOperation {
  const operation = normalizePendingOperation({
    id, method, path, body, createdAt: new Date().toISOString(), branchId: branch
  }, branch) as unknown as PendingOperation;
  write(queueKey(branch), [...pendingOperations(branch), operation]);
  return operation;
}

export function removeOperation(id: string, branch = getActiveBranch()): void {
  write(queueKey(branch), pendingOperations(branch).filter((operation) => operation.id !== id));
}

function readIdMap(key: string): Record<string, string> {
  const value = read<Record<string, string>>(key, {});
  return value && typeof value === 'object' && !Array.isArray(value) ? value : {};
}

function idMap(branch = getActiveBranch()): Record<string, string> { return readIdMap(idMapKey(branch)); }
function reservationIdMap(branch = getActiveBranch()): Record<string, string> { return readIdMap(reservationIdMapKey(branch)); }
function transferIdMap(branch = getActiveBranch()): Record<string, string> { return readIdMap(transferIdMapKey(branch)); }
function saleIdMap(branch = getActiveBranch()): Record<string, string> { return readIdMap(saleIdMapKey(branch)); }

/** Conserva el ID temporal y actualiza la caché al confirmar el alta. */
export function rememberProductId(localId: string, serverId: string, branch = getActiveBranch()): void {
  write(idMapKey(branch), { ...idMap(branch), [localId]: serverId });
  if (localId === serverId) return;
  const current = cache(branch);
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
  current.reservations = current.reservations?.map((item) =>
    item.product_id === localId ? { ...item, product_id: serverId } : item
  ) || null;
  current.transfers = current.transfers?.map((item) =>
    item.product_id === localId ? { ...item, product_id: serverId } : item
  ) || null;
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
  saveCache(current, branch);
}

/** Reemplaza una venta temporal por la respuesta autoritativa. */
export function rememberSaleId(localId: string, serverSale: Sale, branch = getActiveBranch()): void {
  write(saleIdMapKey(branch), { ...saleIdMap(branch), [localId]: serverSale.id });
  const current = cache(branch);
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
  current.reservations = current.reservations?.map((item) =>
    item.sale_id === localId ? { ...item, sale_id: serverSale.id } : item
  ) || null;
  current.reservationConsumptions = current.reservationConsumptions.map((item) =>
    item.sale_id === localId ? { ...item, sale_id: serverSale.id } : item
  );
  // Confirmar una venta no convierte una caché parcial en una lista completa.
  current.summaryDirty = true;
  invalidatePages(current);
  saveCache(current, branch);
}

export function rememberReservationId(localId: string, serverId: string, branch = getActiveBranch()): void {
  write(reservationIdMapKey(branch), { ...reservationIdMap(branch), [localId]: serverId });
  const current = cache(branch);
  current.reservations = current.reservations?.map((item) => item.id === localId ? { ...item, id: serverId } : item) || null;
  current.reservationConsumptions = current.reservationConsumptions.map((item) =>
    item.reservation_id === localId ? { ...item, reservation_id: serverId } : item
  );
  saveCache(current, branch);
}

export function rememberTransferId(localId: string, serverId: string, branch = getActiveBranch()): void {
  write(transferIdMapKey(branch), { ...transferIdMap(branch), [localId]: serverId });
  const current = cache(branch);
  current.transfers = current.transfers?.map((item) => item.id === localId ? { ...item, id: serverId } : item) || null;
  saveCache(current, branch);
}

export function resolveProductId(id: string, branch = getActiveBranch()): string {
  return idMap(branch)[id] || id;
}

export function resolveReservationId(id: string, branch = getActiveBranch()): string {
  return reservationIdMap(branch)[id] || id;
}

export function resolveTransferId(id: string, branch = getActiveBranch()): string {
  return transferIdMap(branch)[id] || id;
}

export function resolveSaleId(id: string, branch = getActiveBranch()): string {
  return saleIdMap(branch)[id] || id;
}

/** Reescribe referencias de productos creados offline antes de reenviar. */
export function operationForSync(
  operation: PendingOperation,
  branch = operation.branchId || getActiveBranch()
): PendingOperation {
  const normalized = normalizePendingOperation(operation, branch) as unknown as PendingOperation;
  const mappedPathId = (rawId: string, resolve: (id: string) => string): string => {
    const direct = resolve(rawId);
    if (direct !== rawId) return encodeURIComponent(direct);
    try {
      const decoded = decodeURIComponent(rawId);
      if (decoded !== rawId) {
        const mapped = resolve(decoded);
        if (mapped !== decoded) return encodeURIComponent(mapped);
      }
    } catch {
      // Una secuencia % incompleta se conserva como ID legacy.
    }
    return rawId;
  };
  const productId = (id: string): string => resolveProductId(id, branch);
  const reservationId = (id: string): string => resolveReservationId(id, branch);
  const transferId = (id: string): string => resolveTransferId(id, branch);
  const saleId = (id: string): string => resolveSaleId(id, branch);
  let path = normalized.path.replace(
    /^(\/api\/products\/)([^/]+)/,
    (_match: string, prefix: string, id: string) => `${prefix}${mappedPathId(id, productId)}`
  );
  path = path.replace(/^(\/api\/reservations\/)([^/]+)/, (_match, prefix: string, id: string) =>
    `${prefix}${mappedPathId(id, reservationId)}`);
  path = path.replace(/^(\/api\/stock\/transfers\/)([^/]+)(\/complete$)/, (_match, prefix: string, id: string, suffix: string) =>
    `${prefix}${mappedPathId(id, transferId)}${suffix}`);
  path = path.replace(/^(\/api\/sales\/)([^/]+)(\/cancel$)/, (_match, prefix: string, id: string, suffix: string) =>
    `${prefix}${mappedPathId(id, saleId)}${suffix}`);
  const body = { ...normalized.body };
  if (typeof body.product_id === 'string') body.product_id = resolveProductId(body.product_id, branch);
  if (Array.isArray(body.lines)) {
    body.lines = body.lines.map((line) => {
      if (typeof line !== 'object' || line === null) return line;
      const record = line as Record<string, unknown>;
      return typeof record.product_id === 'string'
        ? { ...record, product_id: resolveProductId(record.product_id, branch) }
        : record;
    });
  }
  return { ...normalized, path, body };
}

export function clearOfflineData(): void {
  if (typeof localStorage === 'undefined') return;
  const keys: string[] = [];
  for (let index = 0; index < localStorage.length; index += 1) {
    const key = localStorage.key(index);
    if (key?.startsWith('vxp.offline.')) keys.push(key);
  }
  for (const key of keys) {
    try { localStorage.removeItem(key); } catch { /* la limpieza debe continuar */ }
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

function businessRecordKey(record: BusinessRecord): string {
  return `${record.module}\u0000${record.id}`;
}

function mergeBusinessRecords(current: BusinessRecord[] | null, incoming: BusinessRecord[]): BusinessRecord[] {
  const merged = new Map<string, BusinessRecord>((current || []).map((record) => [businessRecordKey(record), record]));
  for (const record of incoming) merged.set(businessRecordKey(record), record);
  return [...merged.values()];
}

function replaceMovementSnapshot(incoming: StockMovement[], branch: string): StockMovement[] {
  return incoming.filter((movement) => branchMatches(movement, branch));
}

function replaceBusinessModuleSnapshot(
  current: BusinessRecord[] | null,
  incoming: BusinessRecord[],
  module: BusinessModule,
  branch: string
): BusinessRecord[] {
  const others = (current || []).filter((record) => record.module !== module && branchMatches(record, branch));
  const scopedIncoming = incoming.filter((record) => record.module === module && branchMatches(record, branch));
  return [...others, ...scopedIncoming];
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

export function applySyncChanges(changes: SyncChanges, source = 'same-origin', replace = false, branch = getActiveBranch()): void {
  changes = normalizeSyncChanges(changes) as SyncChanges;
  const current = cache(branch);
  let inventoryChanged = false;
  let salesChanged = false;

  const scoped = <T extends { branch_id?: string }>(items: T[]): T[] =>
    items.filter((item) => branchMatches(item, branch));
  const productTombstones = new Set<string>();
  const customerTombstones = new Set<string>();
  const movementTombstones = new Set<string>();
  const businessTombstones = new Set<string>();

  // Primero se invalidan las copias locales. Los detalles autorizados se
  // fusionan después: así un tombstone no borra la papelera que sí puede ver
  // el usuario, y no deja una copia activa obsoleta para quien no puede verla.
  if (Array.isArray(changes.tombstones)) {
    for (const tombstone of changes.tombstones) {
      if (tombstone.entity_type === 'product') {
        productTombstones.add(tombstone.entity_id);
        current.products = (current.products || []).filter((product) => product.id !== tombstone.entity_id);
        inventoryChanged = true;
      } else if (tombstone.entity_type === 'customer') {
        customerTombstones.add(tombstone.entity_id);
        current.customers = current.customers?.filter((contact) => contact.id !== tombstone.entity_id) || null;
      } else if (tombstone.entity_type === 'stock_movement') {
        movementTombstones.add(tombstone.entity_id);
        current.stockMovements = current.stockMovements?.filter((movement) => movement.id !== tombstone.entity_id) || null;
      } else if (tombstone.entity_type.startsWith('business:')) {
        const module = tombstone.entity_type.slice('business:'.length);
        const key = `${module}\u0000${tombstone.entity_id}`;
        businessTombstones.add(key);
        current.businessRecords = current.businessRecords?.filter((record) => businessRecordKey(record) !== key) || null;
      }
    }
  }

  const incomingProducts = Array.isArray(changes.products)
    ? scoped(changes.products).map((product) => productTombstones.has(product.id) ? { ...product, active: false } : product)
    : [];
  const incomingCustomers = Array.isArray(changes.customers)
    ? scoped(changes.customers).map((contact) => customerTombstones.has(contact.id) ? { ...contact, active: false } : contact)
    : [];
  const incomingMovements = Array.isArray(changes.stock_movements)
    ? scoped(changes.stock_movements).filter((movement) => !movementTombstones.has(movement.id) || movement.deleted_at != null)
    : [];
  const incomingBusinessRecords = Array.isArray(changes.business_records)
    ? scoped(changes.business_records).filter((record) => !businessTombstones.has(businessRecordKey(record)) || record.deleted_at != null)
    : [];
  const authorizedDeletedMovements = new Set(
    incomingMovements.filter((movement) => movement.deleted_at != null).map((movement) => movement.id)
  );
  if ([...movementTombstones].some((id) => !authorizedDeletedMovements.has(id))) {
    current.stockMovementsDeletedComplete = false;
  }
  const authorizedDeletedBusiness = new Set(
    incomingBusinessRecords.filter((record) => record.deleted_at != null).map(businessRecordKey)
  );
  for (const key of businessTombstones) {
    if (authorizedDeletedBusiness.has(key)) continue;
    const separator = key.indexOf('\u0000');
    if (separator <= 0) continue;
    const module = businessModule(key.slice(0, separator));
    if (module) current.businessRecordsDeletedComplete[module] = false;
  }

  if (Array.isArray(changes.products)) {
    current.products = mergeById(current.products, incomingProducts, replace);
    if (replace) current.productsComplete = true;
    inventoryChanged = true;
  } else if (replace) current.productsComplete = false;
  if (Array.isArray(changes.sales)) {
    current.sales = mergeById(current.sales, scoped(changes.sales), replace);
    if (replace) current.salesComplete = true;
    salesChanged = true;
  } else if (replace) current.salesComplete = false;

  if (Array.isArray(changes.reservations)) {
    current.reservations = replace
      ? scoped(changes.reservations)
      : mergeById(current.reservations, scoped(changes.reservations), false);
  } else if (replace) current.reservations = null;
  const reservationIds = new Set((current.reservations || []).map((item) => item.id));

  if (replace) {
    current.customers = Array.isArray(changes.customers) ? incomingCustomers : null;
    current.customersComplete = Array.isArray(changes.customers);
    current.customersIncludeInactive = Array.isArray(changes.customers);
    current.branches = Array.isArray(changes.branches) ? changes.branches : null;
    current.transfers = Array.isArray(changes.transfers) ? changes.transfers.filter((item) => transferMatches(item, branch)) : null;
    if (Array.isArray(changes.reservation_consumptions)) {
      current.reservationConsumptions = changes.reservation_consumptions.filter((item) => reservationIds.has(item.reservation_id));
    } else current.reservationConsumptions = [];
    current.saleDetails = Array.isArray(changes.sale_details) ? changes.sale_details.filter((detail) => branchMatches(detail.sale, branch)) : null;
    current.saleDetailsComplete = Array.isArray(changes.sale_details);
    current.stockMovements = Array.isArray(changes.stock_movements) ? incomingMovements : null;
    // Una respuesta sync no certifica por sí sola la papelera completa: el
    // servidor puede haber filtrado eliminados por capacidades.
    current.stockMovementsDeletedComplete = false;
    current.businessRecords = Array.isArray(changes.business_records) ? incomingBusinessRecords : null;
    current.businessRecordsDeletedComplete = {};
    if (Array.isArray(changes.sale_details)) salesChanged = true;
  } else {
    if (Array.isArray(changes.customers)) current.customers = mergeById(current.customers, incomingCustomers, false);
    if (Array.isArray(changes.branches)) current.branches = mergeById(current.branches, changes.branches, false);
    if (Array.isArray(changes.transfers)) current.transfers = mergeById(current.transfers, changes.transfers.filter((item) => transferMatches(item, branch)), false);
    if (Array.isArray(changes.reservation_consumptions)) {
      const merged = new Map(current.reservationConsumptions.map((item) => [`${item.reservation_id}\u0000${item.sale_id}`, item]));
      for (const item of changes.reservation_consumptions.filter((item) => reservationIds.has(item.reservation_id))) merged.set(`${item.reservation_id}\u0000${item.sale_id}`, item);
      current.reservationConsumptions = [...merged.values()].filter((item) => reservationIds.has(item.reservation_id));
    }
    if (Array.isArray(changes.sale_details)) {
      current.saleDetails = mergeSaleDetails(current.saleDetails, changes.sale_details.filter((detail) => branchMatches(detail.sale, branch)));
      salesChanged = true;
    }
    if (Array.isArray(changes.stock_movements)) current.stockMovements = mergeById(current.stockMovements, incomingMovements, false);
    if (Array.isArray(changes.business_records)) current.businessRecords = mergeBusinessRecords(current.businessRecords, incomingBusinessRecords);
  }

  if (changes.settings) current.settings = changes.settings;
  if (inventoryChanged) {
    current.summaryDirty = true;
    current.lowStockDirty = true;
  }
  if (salesChanged) current.summaryDirty = true;
  invalidatePages(current);
  current.metadata = { source, updatedAt: new Date().toISOString() };
  saveCache(current, branch);
}

function saleDetailPathId(path: string): string | null {
  const match = path.match(/^\/api\/sales\/([^/?]+)$/);
  if (!match) return null;
  try { return decodeURIComponent(match[1]); } catch { return null; }
}

function contactCacheMode(path: string, collection: 'customers'): 'active' | 'all' | null {
  const collectionPath = `/api/${collection}`;
  if (path === collectionPath) return 'active';
  if (!path.startsWith(`${collectionPath}?`)) return null;
  const query = new URLSearchParams(path.split('?')[1] || '');
  if ([...query.keys()].some((key) => key !== 'include_inactive')) return null;
  return query.get('include_inactive') === 'true' ? 'all' : 'active';
}

const listPaths = new Set([
  '/api/products', '/api/sales', '/api/customers', '/api/users',
  '/api/reservations', '/api/stock/transfers'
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
  if (base === '/api/users' || base.startsWith('/api/users/')) return '/api/users';
  if (base === '/api/reservations' || base.startsWith('/api/reservations/')) return '/api/reservations';
  if (base === '/api/stock/transfers' || base.startsWith('/api/stock/transfers/')) return '/api/stock/transfers';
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
    case '/api/reservations': return current.reservations !== null;
    case '/api/stock/transfers': return current.transfers !== null;
    default: return false;
  }
}

/** Devuelve una página cacheada o la deriva de una colección completa. */
export function cachedPage(path: string, source = 'same-origin', branch = getActiveBranch()): CachedPage | undefined {
  if (!hasCachedData(branch)) return undefined;
  const current = cache(branch);
  if (current.metadata && current.metadata.source !== source) return undefined;
  const query = paginationQuery(path);
  if (!query) return undefined;
  const values = pageValues(query);
  if (!values) return undefined;

  // Una colección completa es más reciente que cualquier página guardada:
  // se deriva primero para no reutilizar una página que ya quedó obsoleta.
  const base = withoutPagination(path);
  if (collectionComplete(base, current)) {
    const value = cachedGet(base, source, branch);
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
  total: number | null = null,
  branch = getActiveBranch()
): void {
  if (!path.startsWith('/api/') || path.includes('/auth/')) return;
  value = normalizeApiValue(path, value);
  const current = cache(branch);
  current.metadata = { source, updatedAt: new Date().toISOString() };
  const pageQuery = paginationQuery(path);
  if (!pageQuery) {
    const collection = collectionForPath(path);
    if (collection) invalidatePages(current, collection);
  }
  const movementMode = movementListMode(path);
  const movementId = movementDetailPathId(path);
  const businessList = businessListPath(path);
  const businessDetail = businessDetailPath(path);
  if (pageQuery && Array.isArray(value)) {
    current.pages ||= {};
    current.pages[path] = { items: value, total: validTotal(total) };
  } else if (movementMode && Array.isArray(value)) {
    const includeDeleted = movementMode === 'all';
    current.stockMovements = replaceMovementSnapshot(value as StockMovement[], branch);
    current.stockMovementsDeletedComplete = includeDeleted;
  } else if (movementId && value && typeof value === 'object' && !Array.isArray(value)) {
    const movement = value as StockMovement;
    if (movement.id === movementId && branchMatches(movement, branch)) {
      const known = current.stockMovements?.some((item) => item.id === movement.id) === true;
      current.stockMovements = mergeById(current.stockMovements, [movement], false);
      if (!known) current.stockMovementsDeletedComplete = false;
    }
  } else if (businessList && Array.isArray(value)) {
    const { module, includeDeleted } = businessList;
    current.businessRecords = replaceBusinessModuleSnapshot(
      current.businessRecords, value as BusinessRecord[], module, branch
    );
    current.businessRecordsDeletedComplete = { ...current.businessRecordsDeletedComplete, [module]: includeDeleted };
  } else if (businessDetail && value && typeof value === 'object' && !Array.isArray(value)) {
    const record = value as BusinessRecord;
    if (record.module === businessDetail.module && record.id === businessDetail.id && branchMatches(record, branch)) {
      const known = current.businessRecords?.some((item) => businessRecordKey(item) === businessRecordKey(record)) === true;
      current.businessRecords = mergeBusinessRecords(current.businessRecords, [record]);
      if (!known) {
        current.businessRecordsDeletedComplete = { ...current.businessRecordsDeletedComplete, [record.module]: false };
      }
    }
  } else if (path === '/api/products' || path.startsWith('/api/products?')) {
    if (Array.isArray(value) && !path.includes('?')) {
      current.products = scopedEntities(value as Product[], branch);
      current.productsComplete = true;
      current.summaryDirty = true;
      current.lowStockDirty = true;
    }
  } else if (path === '/api/sales' && Array.isArray(value)) {
      current.sales = scopedEntities(value as Sale[], branch);
    current.salesComplete = true;
    if (current.productsComplete) current.summaryDirty = true;
  } else if (contactCacheMode(path, 'customers') && Array.isArray(value)) {
    current.customers = scopedEntities(value as Contact[], branch);
    current.customersComplete = true;
    current.customersIncludeInactive = contactCacheMode(path, 'customers') === 'all';
  } else if (path === '/api/reservations' && Array.isArray(value)) {
    current.reservations = scopedEntities(value as StockReservation[], branch);
  } else if (path === '/api/stock/transfers' && Array.isArray(value)) {
    current.transfers = (value as StockTransfer[]).filter((item) => transferMatches(item, branch));
  } else if (path === '/api/branches' && value) {
    const branches = Array.isArray(value) ? value : (value as { branches?: Branch[] }).branches;
    if (Array.isArray(branches)) current.branches = branches;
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
    if (detail.sale?.id && detail.metadata?.sale_id && branchMatches(detail.sale, branch)) {
      current.saleDetails = [detail, ...(current.saleDetails || []).filter((item) => item.sale.id !== detail.sale.id)];
      current.sales = [detail.sale, ...current.sales.filter((item) => item.id !== detail.sale.id)];
      current.summaryDirty = true;
    }
  } else {
    const productMatch = path.match(/^\/api\/products\/([^/?]+)$/);
    if (productMatch && value) {
      const product = value as Product;
      if (branchMatches(product, branch)) current.products = [...current.products.filter((item) => item.id !== product.id), product];
      current.summaryDirty = true;
      current.lowStockDirty = true;
    }
  }
  try {
    saveCache(current, branch);
  } catch {
    // Una lectura online válida no debe fallar si el caché no tiene espacio.
  }
}

export function cachedGet(path: string, source = 'same-origin', branch = getActiveBranch()): unknown {
  if (!hasCachedData(branch)) return undefined;
  const current = cache(branch);
  if (current.metadata && current.metadata.source !== source) return undefined;
  if (paginationQuery(path)) return cachedPage(path, source, branch)?.items;
  const movementMode = movementListMode(path);
  if (movementMode) {
    if (current.stockMovements === null || (movementMode === 'all' && !current.stockMovementsDeletedComplete)) return undefined;
    const movements = scopedEntities(current.stockMovements, branch);
    return movementMode === 'all' ? movements : movements.filter((movement) => movement.deleted_at == null);
  }
  const movementId = movementDetailPathId(path);
  if (movementId) {
    return current.stockMovements?.find((movement) => movement.id === movementId && branchMatches(movement, branch));
  }
  const businessList = businessListPath(path);
  if (businessList) {
    const { module, includeDeleted } = businessList;
    if (current.businessRecords === null || (includeDeleted && current.businessRecordsDeletedComplete[module] !== true)) return undefined;
    const records = scopedEntities(current.businessRecords, branch).filter((record) => record.module === module);
    return includeDeleted ? records : records.filter((record) => record.deleted_at == null);
  }
  const businessDetail = businessDetailPath(path);
  if (businessDetail) {
    return current.businessRecords?.find((record) =>
      record.module === businessDetail.module && record.id === businessDetail.id && branchMatches(record, branch)
    );
  }
  if (path === '/api/products' || path.startsWith('/api/products?')) {
    const activeProducts = scopedEntities(current.products, branch).filter((product) => product.active);
    const search = new URLSearchParams(path.split('?')[1] || '').get('search')?.trim().toLowerCase();
    if (!search) return activeProducts;
    return activeProducts.filter((product) =>
      `${product.name} ${product.sku} ${product.codigo_barras || ''} ${product.category || ''}`.toLowerCase().includes(search)
    );
  }
  if (path === '/api/sales') return scopedEntities(current.sales, branch);
  if (path === '/api/customers' || path.startsWith('/api/customers?')) {
    if (!current.customersComplete || !current.customers) return undefined;
    const query = new URLSearchParams(path.split('?')[1] || '');
    const includeInactive = query.get('include_inactive') === 'true';
    if (includeInactive && !current.customersIncludeInactive) return undefined;
    const search = query.get('search')?.toLowerCase();
    return scopedEntities(current.customers, branch)
      .filter((contact) => includeInactive || contact.active)
      .filter((contact) => !search || `${contact.name} ${contact.email || ''}`.toLowerCase().includes(search));
  }
  if (path === '/api/reservations') return current.reservations ? scopedEntities(current.reservations, branch) : undefined;
  if (path === '/api/stock/transfers') return current.transfers ? current.transfers.filter((item) => transferMatches(item, branch)) : undefined;
  if (path === '/api/branches') {
    return current.branches ? { branches: current.branches, active_branch_id: branch } : undefined;
  }
  if (path === '/api/settings') return current.settings || undefined;
  const saleDetailId = saleDetailPathId(path);
  if (saleDetailId) return current.saleDetails?.find((detail) => detail.sale.id === saleDetailId && branchMatches(detail.sale, branch));
  if (path === '/api/reports/summary') {
    if (current.summaryDirty) {
      const derived = deriveSummary(current, branch);
      if (derived === null) return undefined;
      current.summary = derived;
      current.summaryDirty = false;
    }
    return current.summary ?? undefined;
  }
  if (path === '/api/reports/low-stock') {
    if (current.lowStockDirty) {
      const derived = deriveLowStock(current, branch);
      if (derived === null) return undefined;
      current.lowStock = derived;
      current.lowStockDirty = false;
    }
    return current.lowStock ?? undefined;
  }
  const productMatch = path.match(/^\/api\/products\/([^/?]+)$/);
  if (productMatch) return current.products.find((product) => product.id === productMatch[1] && product.active && branchMatches(product, branch));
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

function productFromInput(operation: PendingOperation, branch: string): Product {
  const input = operation.body as unknown as ProductInput;
  const now = new Date().toISOString();
  return {
    id: operation.id,
    sku: String(input.sku || '').trim().toUpperCase(),
    codigo_barras: input.codigo_barras?.trim() || null,
    name: String(input.name || '').trim(),
    branch_id: branch,
    category: input.category || null,
    price_cents: Number(input.price_cents),
    standard_cost_cents: Number(input.standard_cost_cents || 0),
    stock_on_hand_milesimas: Number(input.stock_on_hand_milesimas),
    stock_reserved_milesimas: 0,
    low_stock_threshold_milesimas: Number(input.low_stock_threshold_milesimas),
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
  if (expected !== undefined && expected !== null && Number(expected) !== product.revision) {
    throw new Error(`Conflicto de revisión: la versión local es ${product.revision}.`);
  }
}

function detailedConsumptionTotal(consumptions: OfflineConsumption[], reservationId: string): number {
  let total = 0;
  for (const consumption of consumptions) {
    if (consumption.reservation_id !== reservationId) continue;
    if (!Number.isSafeInteger(consumption.quantity_milesimas) || consumption.quantity_milesimas <= 0) {
      throw new Error('La reserva local no es consistente.');
    }
    total += consumption.quantity_milesimas;
    if (!Number.isSafeInteger(total)) throw new Error('La reserva local no es consistente.');
  }
  return total;
}

function deriveLowStock(current: OfflineCache, branch = getActiveBranch()): Product[] | null {
  if (!current.productsComplete) return null;
  const result: Product[] = [];
  for (const product of scopedEntities(current.products, branch).filter((item) => item.active)) {
    const available = product.stock_on_hand_milesimas - product.stock_reserved_milesimas;
    if (!Number.isSafeInteger(available)) return null;
    if (available <= product.low_stock_threshold_milesimas) result.push(product);
  }
  return result;
}

function deriveSummary(current: OfflineCache, branch = getActiveBranch()): Summary | null {
  if (!current.productsComplete || !current.salesComplete) return null;
  const lowStock = deriveLowStock(current, branch);
  if (lowStock === null) return null;
  const active = scopedEntities(current.products, branch).filter((product) => product.active);
  let inventoryValue = 0;
  for (const product of active) {
    let lineValue: number;
    try {
      lineValue = calculateSubtotalCents(product.price_cents, product.stock_on_hand_milesimas);
    } catch {
      return null;
    }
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
  for (const sale of scopedEntities(current.sales, branch)) {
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

function refreshDerivedCache(current: OfflineCache, branch = getActiveBranch()): void {
  current.lowStock = deriveLowStock(current, branch);
  current.lowStockDirty = current.lowStock === null;
  current.summary = deriveSummary(current, branch);
  current.summaryDirty = current.summary === null;
}

function saveMutationCache(current: OfflineCache, branch = getActiveBranch()): void {
  refreshDerivedCache(current, branch);
  invalidatePages(current);
  saveCache(current, branch);
}

/** Aplica la misma validación MVP a la copia offline antes de encolar. */
export function enqueueMutation(operation: PendingOperation, branch = getActiveBranch()): unknown {
  operation = normalizePendingOperation(operation, branch) as unknown as PendingOperation;
  const current = cache(branch);
  if (operation.method === 'POST' && operation.path === '/api/products') {
    const product = productFromInput(operation, branch);
    const standardCost = Number(product.standard_cost_cents || 0);
    if (
      !product.sku || !product.name ||
      !Number.isSafeInteger(product.price_cents) || product.price_cents < 0 ||
      !Number.isSafeInteger(standardCost) || standardCost < 0 ||
      !Number.isSafeInteger(product.stock_on_hand_milesimas) || product.stock_on_hand_milesimas < 0 ||
      !Number.isSafeInteger(product.low_stock_threshold_milesimas) || product.low_stock_threshold_milesimas < 0
    ) {
      throw new Error('Los datos del producto no son válidos.');
    }
    if (current.products.some((item) => item.sku === product.sku && item.active)) {
      throw new Error('El SKU ya existe en la caché local.');
    }
    current.products.push(product);
    saveMutationCache(current, branch);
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
    const standardCost = Number(input.standard_cost_cents || 0);
    const threshold = Number(input.low_stock_threshold_milesimas);
    if (!sku || !name || !Number.isSafeInteger(price) || price < 0 || !Number.isSafeInteger(threshold) || threshold < 0) {
      throw new Error('Los datos del producto no son válidos.');
    }
    const updated: Product = {
      ...product,
      sku,
      codigo_barras: input.codigo_barras?.trim() || null,
      name,
      category: input.category || null,
      price_cents: price,
      standard_cost_cents: standardCost,
      low_stock_threshold_milesimas: threshold,
      revision: product.revision + 1,
      updated_at: new Date().toISOString()
    };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveMutationCache(current, branch);
    return updated;
  }

  if (operation.method === 'DELETE' && operation.path.startsWith('/api/products/')) {
    const id = operation.path.split('/')[3];
    const product = requireProduct(current, id);
    checkRevision(product, operation.body.expected_revision);
    const updated = { ...product, active: false, revision: product.revision + 1, updated_at: new Date().toISOString() };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveMutationCache(current, branch);
    return undefined;
  }

  if (operation.method === 'POST' && /\/stock$/.test(operation.path)) {
    const id = operation.path.split('/')[3];
    const product = requireProduct(current, id);
    checkRevision(product, operation.body.expected_revision);
    const delta_milesimas = Number(operation.body.delta_milesimas);
    const nextStock = product.stock_on_hand_milesimas + delta_milesimas;
    if (!Number.isSafeInteger(delta_milesimas) || !delta_milesimas || !Number.isSafeInteger(nextStock) || nextStock < 0 || nextStock < product.stock_reserved_milesimas) {
      throw new Error('El stock offline no puede ser negativo o la cantidad no es válida.');
    }
    if (typeof operation.body.reason !== 'string' || !operation.body.reason.trim()) {
      throw new Error('El movimiento de stock necesita una razón.');
    }
    const updated = { ...product, stock_on_hand_milesimas: nextStock, revision: product.revision + 1, updated_at: new Date().toISOString() };
    current.products = current.products.map((item) => item.id === id ? updated : item);
    saveMutationCache(current, branch);
    return updated;
  }

  if (operation.method === 'POST' && /^\/api\/products\/[^/]+\/reservations$/.test(operation.path)) {
    const productId = operation.path.split('/')[3];
    const product = requireProduct(current, productId);
    const quantity_milesimas = Number(operation.body.quantity_milesimas);
    if (!Number.isSafeInteger(quantity_milesimas) || quantity_milesimas <= 0) throw new Error('La cantidad de la reserva no es válida.');
    checkRevision(product, operation.body.expected_revision);
    if (!Number.isSafeInteger(product.stock_on_hand_milesimas - product.stock_reserved_milesimas) ||
      product.stock_on_hand_milesimas - product.stock_reserved_milesimas < quantity_milesimas) throw new Error(`Existentes insuficientes para ${product.name}.`);
    const now = new Date().toISOString();
    const reservation: StockReservation = {
      id: operation.id,
      product_id: product.id,
      branch_id: branch,
      quantity_milesimas,
      consumed_quantity_milesimas: 0,
      status: 'active',
      sale_id: null,
      created_at: now,
      updated_at: now
    };
    current.products = current.products.map((item) => item.id === product.id ? {
      ...item,
      stock_reserved_milesimas: item.stock_reserved_milesimas + quantity_milesimas,
      revision: item.revision + 1,
      updated_at: now
    } : item);
    current.reservations = [reservation, ...(current.reservations || [])];
    saveMutationCache(current, branch);
    return reservation;
  }

  if (operation.method === 'DELETE' && /^\/api\/reservations\/[^/]+$/.test(operation.path)) {
    const id = operation.path.split('/')[3];
    const reservation = (current.reservations || []).find((item) => item.id === id);
    if (!reservation || reservation.status !== 'active' || reservation.sale_id || (reservation.consumed_quantity_milesimas || 0) !== 0) {
      throw new Error('La reserva ya no está disponible para liberar offline.');
    }
    const product = requireProduct(current, reservation.product_id);
    const quantity_milesimas = reservation.quantity_milesimas - (reservation.consumed_quantity_milesimas || 0);
    if (product.stock_reserved_milesimas < quantity_milesimas) throw new Error('La reserva local no es consistente.');
    const now = new Date().toISOString();
    current.products = current.products.map((item) => item.id === product.id ? {
      ...item,
      stock_reserved_milesimas: item.stock_reserved_milesimas - quantity_milesimas,
      revision: item.revision + 1,
      updated_at: now
    } : item);
    current.reservations = (current.reservations || []).map((item) => item.id === id ? {
      ...item, status: 'released', updated_at: now
    } : item);
    saveMutationCache(current, branch);
    return undefined;
  }

  if (operation.method === 'POST' && operation.path === '/api/stock/transfers') {
    const input = operation.body as unknown as {
      product_id: string;
      to_branch_id: string;
      quantity_milesimas: number;
      expected_revision: number;
    };
    const product = requireProduct(current, input.product_id);
    const quantity_milesimas = Number(input.quantity_milesimas);
    checkRevision(product, input.expected_revision);
    if (!Number.isSafeInteger(quantity_milesimas) || quantity_milesimas <= 0 || !input.to_branch_id || input.to_branch_id === branch) {
      throw new Error('La transferencia no es válida.');
    }
    checkRevision(product, input.expected_revision);
    const available = product.stock_on_hand_milesimas - product.stock_reserved_milesimas;
    if (!Number.isSafeInteger(available) || available < quantity_milesimas) throw new Error(`Existentes insuficientes para ${product.name}.`);
    const now = new Date().toISOString();
    const transfer: StockTransfer = {
      id: operation.id,
      product_id: product.id,
      from_branch_id: branch,
      to_branch_id: input.to_branch_id,
      quantity_milesimas,
      status: 'pending',
      created_at: now,
      completed_at: null
    };
    current.transfers = [transfer, ...(current.transfers || [])];
    saveMutationCache(current, branch);
    return transfer;
  }

  if (operation.method === 'POST' && /^\/api\/stock\/transfers\/[^/]+\/complete$/.test(operation.path)) {
    const id = operation.path.split('/')[4];
    const transfer = (current.transfers || []).find((item) => item.id === id);
    if (!transfer || transfer.status !== 'pending') throw new Error('La transferencia no está disponible offline.');
    const product = requireProduct(current, transfer.product_id);
    checkRevision(product, operation.body.expected_revision);
    if (product.stock_on_hand_milesimas - product.stock_reserved_milesimas < transfer.quantity_milesimas) throw new Error(`Existentes insuficientes para ${product.name}.`);
    const now = new Date().toISOString();
    current.products = current.products.map((item) => item.id === product.id ? {
      ...item,
      stock_on_hand_milesimas: item.stock_on_hand_milesimas - transfer.quantity_milesimas,
      revision: item.revision + 1,
      updated_at: now
    } : item);
    current.transfers = (current.transfers || []).map((item) => item.id === id ? {
      ...item, status: 'completed', completed_at: now
    } : item);
    saveMutationCache(current, branch);
    return undefined;
  }

  if (operation.method === 'POST' && operation.path === '/api/sales') {
    const input = operation.body as unknown as {
      lines: SaleLineInput[];
      customer_id?: string | null;
      payment_method?: string | null;
      notes?: string | null;
      discount_cents?: number;
      tax_cents?: number;
      discount_basis_points?: number;
      tax_basis_points?: number;
    };
    if (!Array.isArray(input.lines) || !input.lines.length) throw new Error('La venta necesita líneas.');
    const quantities = new Map<string, number>();
    for (const line of input.lines) {
      if (!line || typeof line.product_id !== 'string' || !line.product_id.trim() ||
        !Number.isSafeInteger(line.quantity_milesimas) || line.quantity_milesimas <= 0 ||
        !Number.isSafeInteger(line.unit_price_cents) || line.unit_price_cents < 0) {
        throw new Error('Cantidad y precio de cada línea no son válidos.');
      }
      let requestedLineTotal: number;
      try {
        requestedLineTotal = calculateSubtotalCents(line.unit_price_cents, line.quantity_milesimas);
      } catch {
        throw new Error('La venta excede el rango numérico permitido.');
      }
      const quantity_milesimas = (quantities.get(line.product_id) || 0) + line.quantity_milesimas;
      if (!Number.isSafeInteger(requestedLineTotal) || !Number.isSafeInteger(quantity_milesimas)) {
        throw new Error('La venta excede el rango numérico permitido.');
      }
      quantities.set(line.product_id, quantity_milesimas);
    }
    for (const [id, quantity_milesimas] of quantities) {
      const product = requireProduct(current, id);
      if (!Number.isSafeInteger(product.stock_on_hand_milesimas) || product.stock_on_hand_milesimas < quantity_milesimas ||
        !Number.isSafeInteger(product.stock_reserved_milesimas) || product.stock_reserved_milesimas < 0 ||
        product.stock_reserved_milesimas > product.stock_on_hand_milesimas) {
        throw new Error(`Existentes insuficientes para ${product.name}.`);
      }
    }
    // El precio enviado por el cliente se valida por compatibilidad, pero el
    // catálogo es la fuente autoritativa, igual que en el servidor.
    const lines = input.lines.map((line, index) => {
      const product = requireProduct(current, line.product_id);
      const unitPrice = product.price_cents;
      let lineTotal: number;
      try {
        lineTotal = calculateSubtotalCents(unitPrice, line.quantity_milesimas);
      } catch {
        throw new Error('La venta excede el rango numérico permitido.');
      }
      if (!Number.isSafeInteger(unitPrice) || unitPrice < 0 || !Number.isSafeInteger(lineTotal)) {
        throw new Error('La venta excede el rango numérico permitido.');
      }
      return {
        ...line,
        id: `${operation.id}-${index}`,
        unit_price_cents: unitPrice,
        product_name: product.name,
        product_sku: product.sku,
        product_codigo_barras: product.codigo_barras ?? null,
        line_total_cents: lineTotal
      };
    });
    const subtotalCents = lines.reduce((sum, line) => sum + line.line_total_cents, 0);
    const discountCents = Number(input.discount_cents || 0);
    const taxCents = Number(input.tax_cents || 0);
    const discountBasisPoints = Number(input.discount_basis_points || 0);
    const taxBasisPoints = Number(input.tax_basis_points || 0);
    if (!Number.isSafeInteger(subtotalCents) || !Number.isSafeInteger(discountCents) || discountCents < 0 ||
      !Number.isSafeInteger(taxCents) || taxCents < 0 ||
      !Number.isSafeInteger(discountBasisPoints) || discountBasisPoints < 0 || discountBasisPoints > 10_000 ||
      !Number.isSafeInteger(taxBasisPoints) || taxBasisPoints < 0 || taxBasisPoints > 10_000) {
      throw new Error('El descuento, impuesto o porcentaje no es válido.');
    }
    const percentage = (basisPoints: number): number => {
      const value = subtotalCents * basisPoints;
      if (!Number.isSafeInteger(value)) throw new Error('La venta excede el rango numérico permitido.');
      return Math.trunc(value / 10_000);
    };
    const discount = discountBasisPoints ? percentage(discountBasisPoints) : discountCents;
    const tax = taxBasisPoints ? percentage(taxBasisPoints) : taxCents;
    const totalCents = subtotalCents + tax - discount;
    if (!Number.isSafeInteger(totalCents) || totalCents < 0) throw new Error('La venta excede el rango numérico permitido.');
    const sale: Sale = {
      id: operation.id,
      branch_id: branch,
      lines,
      total_cents: totalCents,
      revision: 1,
      created_at: new Date().toISOString()
    };
    const metadata = {
      sale_id: sale.id,
      status: 'completed',
      customer_id: input.customer_id || null,
      customer_name: current.customers?.find((contact) => contact.id === input.customer_id)?.name || null,
      payment_method: input.payment_method || null,
      notes: input.notes || null,
      discount_cents: discount,
      tax_cents: tax,
      revision: 1,
      updated_at: sale.created_at,
      cancelled_at: null,
      cancellation_reason: null
    };
    const consumption: OfflineConsumption[] = [];
    for (const [productId, quantity_milesimas] of quantities) {
      const product = requireProduct(current, productId);
      let needed = quantity_milesimas;
      let reservedConsumed = 0;
      const reservations = (current.reservations || [])
        .filter((item) => item.product_id === productId && item.status === 'active' &&
          (item.consumed_quantity_milesimas || 0) < item.quantity_milesimas)
        .sort((left, right) => left.created_at.localeCompare(right.created_at) || left.id.localeCompare(right.id));
      for (const reservation of reservations) {
        if (needed === 0) break;
        const detailedTotal = detailedConsumptionTotal(current.reservationConsumptions, reservation.id);
        const legacyRemaining = (reservation.consumed_quantity_milesimas || 0) - detailedTotal;
        if (!Number.isSafeInteger(legacyRemaining) || legacyRemaining < 0) {
          throw new Error('La reserva local no es consistente.');
        }
        const legacySaleId = legacyRemaining > 0 ? reservation.sale_id : null;
        const remaining = reservation.quantity_milesimas - (reservation.consumed_quantity_milesimas || 0);
        const take = Math.min(remaining, needed);
        if (take <= 0) continue;
        const consumed = (reservation.consumed_quantity_milesimas || 0) + take;
        const fullyConsumed = consumed === reservation.quantity_milesimas;
        current.reservations = (current.reservations || []).map((item) => item.id === reservation.id ? {
          ...item,
          consumed_quantity_milesimas: consumed,
          status: fullyConsumed ? 'consumed' : 'active',
          // Conserva la referencia legacy mientras su cantidad no tenga detalle.
          sale_id: legacySaleId || (fullyConsumed ? sale.id : null),
          updated_at: sale.created_at
        } : item);
        consumption.push({ reservation_id: reservation.id, sale_id: sale.id, quantity_milesimas: take });
        reservedConsumed += take;
        needed -= take;
      }
      const reserved = product.stock_reserved_milesimas - reservedConsumed;
      const onHand = product.stock_on_hand_milesimas - quantity_milesimas;
      if (!Number.isSafeInteger(reserved) || reserved < 0 || !Number.isSafeInteger(onHand) || onHand < 0 ||
        product.stock_on_hand_milesimas - reserved < quantity_milesimas) {
        throw new Error(`Existentes insuficientes para ${product.name}.`);
      }
      current.products = current.products.map((item) => item.id === productId ? {
        ...item,
        stock_on_hand_milesimas: onHand,
        stock_reserved_milesimas: reserved,
        revision: item.revision + 1,
        updated_at: sale.created_at
      } : item);
    }
    current.reservationConsumptions = [...current.reservationConsumptions, ...consumption];
    current.saleDetails = [
      { sale, metadata },
      ...(current.saleDetails || []).filter((detail) => detail.sale.id !== sale.id)
    ];
    current.sales = [sale, ...current.sales.filter((item) => item.id !== sale.id)];
    saveMutationCache(current, branch);
    return sale;
  }

  if (operation.method === 'POST' && /^\/api\/sales\/[^/]+\/cancel$/.test(operation.path)) {
    const id = operation.path.split('/')[3];
    const detail = current.saleDetails?.find((item) => item.sale.id === id);
    if (!detail || detail.metadata.status === 'cancelled') throw new Error('La venta no está disponible offline.');
    const expected = Number(operation.body.expected_revision);
    if (!Number.isSafeInteger(expected) || expected !== detail.metadata.revision) {
      throw new Error(`Conflicto de revisión: la versión local es ${detail.metadata.revision}.`);
    }
    const reason = String(operation.body.reason || '').trim();
    if (!reason) throw new Error('El motivo de cancelación es obligatorio.');
    const quantities = new Map<string, number>();
    for (const line of detail.sale.lines) {
      quantities.set(line.product_id, (quantities.get(line.product_id) || 0) + line.quantity_milesimas);
    }
    const now = new Date().toISOString();
    const restoredReservationIds = new Set<string>();
    for (const [productId, quantity_milesimas] of quantities) {
      const product = requireProduct(current, productId);
      const reservations = current.reservations || [];
      const related = current.reservationConsumptions.filter((item) => item.sale_id === id &&
        reservations.some((reservation) => reservation.id === item.reservation_id &&
          reservation.product_id === productId && (reservation.branch_id || 'main') === branch));
      const restorations = new Map<string, number>();
      for (const consumption of related) {
        if (!Number.isSafeInteger(consumption.quantity_milesimas) || consumption.quantity_milesimas <= 0) {
          throw new Error('La reserva local no es consistente.');
        }
        restorations.set(consumption.reservation_id,
          (restorations.get(consumption.reservation_id) || 0) + consumption.quantity_milesimas);
      }
      // El detalle por venta es autoritativo. Si sale_id identifica una venta
      // legacy y el total agregado excede las filas detalladas, solo el residuo
      // pertenece al fallback; no se vuelve a sumar el total completo.
      for (const reservation of reservations) {
        if (reservation.sale_id !== id || reservation.product_id !== productId ||
          (reservation.branch_id || 'main') !== branch || (reservation.consumed_quantity_milesimas || 0) <= 0) continue;
        const legacyQuantity = (reservation.consumed_quantity_milesimas || 0) -
          detailedConsumptionTotal(current.reservationConsumptions, reservation.id);
        if (!Number.isSafeInteger(legacyQuantity) || legacyQuantity < 0) {
          throw new Error('La reserva local no es consistente.');
        }
        if (legacyQuantity > 0) {
          restorations.set(reservation.id, (restorations.get(reservation.id) || 0) + legacyQuantity);
        }
      }
      const plans = [...restorations].map(([reservationId, consumptionQuantity]) => {
        const reservation = reservations.find((item) => item.id === reservationId);
        if (!reservation || reservation.product_id !== productId || (reservation.branch_id || 'main') !== branch) {
          throw new Error('La reserva local no es consistente.');
        }
        if (reservation.status === 'released') throw new Error('La reserva liberada ya no puede revertirse.');
        const relatedQuantity = related.filter((item) => item.reservation_id === reservationId)
          .reduce((total, item) => total + item.quantity_milesimas, 0);
        const detailedTotal = detailedConsumptionTotal(current.reservationConsumptions, reservationId);
        const consumed = (reservation.consumed_quantity_milesimas || 0) - consumptionQuantity;
        const remainingDetailed = detailedTotal - relatedQuantity;
        const remainingLegacy = consumed - remainingDetailed;
        if (!Number.isSafeInteger(consumptionQuantity) || consumptionQuantity <= 0 ||
          !Number.isSafeInteger(consumed) || consumed < 0 ||
          !Number.isSafeInteger(remainingDetailed) || remainingDetailed < 0 ||
          !Number.isSafeInteger(remainingLegacy) || remainingLegacy < 0) {
          throw new Error('La reserva local no es consistente.');
        }
        return {
          reservation, quantity_milesimas: consumptionQuantity, consumed,
          nextSaleId: remainingLegacy > 0 && reservation.sale_id && reservation.sale_id !== id
            ? reservation.sale_id : null
        };
      });
      let restoredReserved = 0;
      for (const plan of plans) {
        current.reservations = (current.reservations || []).map((item) => item.id === plan.reservation.id ? {
          ...item,
          consumed_quantity_milesimas: plan.consumed,
          status: plan.consumed === item.quantity_milesimas ? 'consumed' : 'active',
          // Conserva únicamente una referencia legacy de otra venta que aún
          // tenga cantidad sin detalle; no la uses como venta única actual.
          sale_id: plan.nextSaleId,
          updated_at: now
        } : item);
        restoredReserved += plan.quantity_milesimas;
        restoredReservationIds.add(plan.reservation.id);
      }
      const onHand = product.stock_on_hand_milesimas + quantity_milesimas;
      const reserved = product.stock_reserved_milesimas + restoredReserved;
      if (!Number.isSafeInteger(onHand) || !Number.isSafeInteger(reserved) || reserved < 0 || reserved > onHand) {
        throw new Error('La cancelación offline no es consistente.');
      }
      current.products = current.products.map((item) => item.id === productId ? {
        ...item, stock_on_hand_milesimas: onHand, stock_reserved_milesimas: reserved,
        revision: item.revision + 1, updated_at: now
      } : item);
    }
    current.reservationConsumptions = current.reservationConsumptions.filter((item) =>
      item.sale_id !== id || !restoredReservationIds.has(item.reservation_id));
    const metadata = {
      ...detail.metadata,
      status: 'cancelled',
      revision: detail.metadata.revision + 1,
      updated_at: now,
      cancelled_at: now,
      cancellation_reason: reason
    };
    current.saleDetails = (current.saleDetails || []).map((item) => item.sale.id === id ? { ...item, metadata } : item);
    current.sales = current.sales.map((item) => item.id === id ? detail.sale : item);
    saveMutationCache(current, branch);
    return { sale: detail.sale, metadata };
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
  send: (operation: PendingOperation) => Promise<void>,
  branch = getActiveBranch()
): Promise<FlushResult> {
  let synced = 0;
  // La cola y sus bajas siempre pertenecen al branch con el que se inició el
  // flush, aunque el selector cambie mientras await send está pendiente.
  for (const operation of pendingOperations(branch)) {
    try {
      await send(operation);
      removeOperation(operation.id, branch);
      synced += 1;
    } catch (error) {
      return { synced, remaining: pendingCount(branch), error };
    }
  }
  return { synced, remaining: pendingCount(branch) };
}
