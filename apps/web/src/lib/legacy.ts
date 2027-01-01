import { subtotalCents } from './quantity';

export type UnknownRecord = Record<string, unknown>;

const FACTOR = 1_000;
const legacyKeys = new Set([
  'stock_on_hand', 'stock_reserved', 'low_stock_threshold', 'quantity',
  'quantity_delta', 'consumed_quantity', 'delta'
]);

const productFields = {
  stock_on_hand: 'stock_on_hand_milesimas',
  stock_reserved: 'stock_reserved_milesimas',
  low_stock_threshold: 'low_stock_threshold_milesimas'
} as const;
const lineFields = { quantity: 'quantity_milesimas' } as const;
const movementFields = { quantity_delta: 'quantity_delta_milesimas' } as const;
const reservationFields = {
  quantity: 'quantity_milesimas',
  consumed_quantity: 'consumed_quantity_milesimas'
} as const;

function fail(message: string): never {
  throw new Error(`Datos offline legacy no válidos: ${message}`);
}

function record(value: unknown, label: string): UnknownRecord {
  if (!value || typeof value !== 'object' || Array.isArray(value)) fail(`${label} debe ser un objeto`);
  return value as UnknownRecord;
}

function array(value: unknown, label: string): unknown[] {
  if (!Array.isArray(value)) fail(`${label} debe ser un array`);
  return value;
}

function containsLegacy(value: unknown): boolean {
  if (Array.isArray(value)) return value.some(containsLegacy);
  if (!value || typeof value !== 'object') return false;
  return Object.entries(value).some(([key, nested]) => legacyKeys.has(key) || containsLegacy(nested));
}

function integer(value: unknown, label: string): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value)) fail(`${label} debe ser un entero seguro`);
  return value;
}

function hasOwn(value: UnknownRecord, key: string): boolean {
  return Object.prototype.hasOwnProperty.call(value, key);
}

/** Normaliza un objeto sin exigir campos en operaciones parciales. */
function normalizeFields(
  input: UnknownRecord,
  mappings: Record<string, string>,
  label: string,
  required: boolean,
  defaults: Record<string, number> = {}
): UnknownRecord {
  const result = { ...input };
  const entries = Object.entries(mappings);
  const hasLegacy = entries.some(([legacy]) => hasOwn(input, legacy));
  const hasCurrent = entries.some(([, current]) => hasOwn(input, current));
  if (hasLegacy && hasCurrent) fail(`${label} mezcla nombres legacy y _milesimas`);

  for (const [legacy, current] of entries) {
    if (hasLegacy) {
      if (hasOwn(input, current)) fail(`${label} mezcla ${legacy} y ${current}`);
      if (hasOwn(input, legacy)) {
        const units = integer(input[legacy], `${label}.${legacy}`);
        const milesimas = units * FACTOR;
        if (!Number.isSafeInteger(milesimas)) fail(`${label}.${legacy} desborda la escala 3`);
        delete result[legacy];
        result[current] = milesimas;
      } else if (hasOwn(defaults, current)) {
        result[current] = defaults[current];
      } else if (required) {
        fail(`${label} falta ${legacy}`);
      }
    } else {
      if (hasOwn(input, current)) integer(input[current], `${label}.${current}`);
      else if (hasOwn(defaults, current)) result[current] = defaults[current];
      else if (required) fail(`${label} falta ${current}`);
    }
  }
  return result;
}

function normalizeProduct(input: unknown, label: string): UnknownRecord {
  return normalizeFields(record(input, label), productFields, label, true);
}

function normalizeSaleLine(input: unknown, label: string): UnknownRecord {
  const result = normalizeFields(record(input, label), lineFields, label, true);
  const quantity = integer(result.quantity_milesimas, `${label}.quantity_milesimas`);
  const price = integer(result.unit_price_cents, `${label}.unit_price_cents`);
  const total = integer(result.line_total_cents, `${label}.line_total_cents`);
  if (quantity <= 0 || price < 0 || total < 0) fail(`${label} tiene cantidad, precio o subtotal no válido`);
  if (subtotalCents(price, quantity) !== total) fail(`${label}.line_total_cents no coincide con cantidad y precio`);
  return result;
}

function normalizeSale(input: unknown, label: string): UnknownRecord {
  const result = { ...record(input, label) };
  result.lines = array(result.lines, `${label}.lines`).map((line, index) =>
    normalizeSaleLine(line, `${label}.lines[${index}]`));
  const total = integer(result.total_cents, `${label}.total_cents`);
  if (total < 0) fail(`${label}.total_cents no puede ser negativo`);
  return result;
}

function validateSaleDetailTotal(result: UnknownRecord, label: string): void {
  const sale = record(result.sale, `${label}.sale`);
  const metadata = record(result.metadata, `${label}.metadata`);
  const total = integer(sale.total_cents, `${label}.sale.total_cents`);
  const discount = integer(metadata.discount_cents, `${label}.metadata.discount_cents`);
  const tax = integer(metadata.tax_cents, `${label}.metadata.tax_cents`);
  if (discount < 0 || tax < 0) fail(`${label}.metadata descuento e impuesto no pueden ser negativos`);
  let subtotal = 0n;
  for (const [index, line] of (sale.lines as UnknownRecord[]).entries()) {
    subtotal += BigInt(integer(line.line_total_cents, `${label}.sale.lines[${index}].line_total_cents`));
  }
  if (subtotal > BigInt(Number.MAX_SAFE_INTEGER)) fail(`${label}.sale desborda el subtotal`);
  const expected = subtotal + BigInt(tax) - BigInt(discount);
  if (expected < 0n || expected > BigInt(Number.MAX_SAFE_INTEGER) || Number(expected) !== total) {
    fail(`${label}.sale.total_cents no coincide con líneas, descuento e impuesto`);
  }
}

function normalizeSaleDetail(input: unknown, label: string): UnknownRecord {
  const result = { ...record(input, label) };
  result.sale = normalizeSale(result.sale, `${label}.sale`);
  const metadata = { ...record(result.metadata, `${label}.metadata`) };
  // Los metadatos legacy anteriores a los ajustes no incluyen estas columnas.
  // Se materializan a cero antes de validar el total y guardar el detalle v3.
  if (!hasOwn(metadata, 'discount_cents')) metadata.discount_cents = 0;
  if (!hasOwn(metadata, 'tax_cents')) metadata.tax_cents = 0;
  result.metadata = metadata;
  validateSaleDetailTotal(result, label);
  return result;
}

function normalizeMovement(input: unknown, label: string): UnknownRecord {
  return normalizeFields(record(input, label), movementFields, label, true);
}

function normalizeReservation(input: unknown, label: string): UnknownRecord {
  return normalizeFields(record(input, label), reservationFields, label, true, {
    consumed_quantity_milesimas: 0
  });
}

function normalizeTransfer(input: unknown, label: string): UnknownRecord {
  return normalizeFields(record(input, label), lineFields, label, true);
}

function normalizeConsumption(input: unknown, label: string): UnknownRecord {
  return normalizeFields(record(input, label), lineFields, label, true);
}

function normalizeProducts(value: unknown, label: string): UnknownRecord[] {
  return array(value, label).map((item, index) => normalizeProduct(item, `${label}[${index}]`));
}

function normalizeSales(value: unknown, label: string): UnknownRecord[] {
  return array(value, label).map((item, index) => normalizeSale(item, `${label}[${index}]`));
}

function normalizeMovements(value: unknown, label: string): UnknownRecord[] {
  return array(value, label).map((item, index) => normalizeMovement(item, `${label}[${index}]`));
}

function normalizeReservations(value: unknown, label: string): UnknownRecord[] {
  return array(value, label).map((item, index) => normalizeReservation(item, `${label}[${index}]`));
}

function normalizeTransfers(value: unknown, label: string): UnknownRecord[] {
  return array(value, label).map((item, index) => normalizeTransfer(item, `${label}[${index}]`));
}

function normalizeConsumptions(value: unknown, label: string): UnknownRecord[] {
  return array(value, label).map((item, index) => normalizeConsumption(item, `${label}[${index}]`));
}

function normalizeSaleDetails(value: unknown, label: string): UnknownRecord[] {
  return array(value, label).map((item, index) => normalizeSaleDetail(item, `${label}[${index}]`));
}

/** Normaliza una respuesta de API legacy sin tocar las demás rutas. */
export function normalizeApiValue(path: string, value: unknown): unknown {
  if (!containsLegacy(value)) return value;
  const base = path.split('?')[0];
  if (base === '/api/products') return normalizeProducts(value, 'products');
  if (base.startsWith('/api/products/')) return normalizeProduct(value, 'product');
  if (base === '/api/sales') return normalizeSales(value, 'sales');
  if (base.startsWith('/api/sales/')) return normalizeSaleDetail(value, 'saleDetail');
  if (base === '/api/reports/low-stock') return normalizeProducts(value, 'lowStock');
  if (base === '/api/movements') return normalizeMovements(value, 'movements');
  if (base.startsWith('/api/movements/')) return normalizeMovement(value, 'movement');
  if (base === '/api/reservations') return normalizeReservations(value, 'reservations');
  if (base === '/api/stock/transfers') return normalizeTransfers(value, 'transfers');
  return value;
}

/** Normaliza todos los arrays físicos de una respuesta ExtendedSyncChanges. */
export function normalizeSyncChanges(value: unknown): unknown {
  if (!containsLegacy(value)) return value;
  const source = record(value, 'sync');
  const result = { ...source };
  if (hasOwn(source, 'products')) result.products = normalizeApiValue('/api/products', source.products);
  if (hasOwn(source, 'sales')) result.sales = normalizeApiValue('/api/sales', source.sales);
  if (hasOwn(source, 'reservations')) result.reservations = normalizeApiValue('/api/reservations', source.reservations);
  if (hasOwn(source, 'transfers')) result.transfers = normalizeApiValue('/api/stock/transfers', source.transfers);
  if (hasOwn(source, 'stock_movements')) {
    result.stock_movements = normalizeMovements(source.stock_movements, 'stockMovements');
  }
  if (hasOwn(source, 'reservation_consumptions')) {
    result.reservation_consumptions = normalizeConsumptions(source.reservation_consumptions, 'reservationConsumptions');
  }
  if (hasOwn(source, 'sale_details')) result.sale_details = normalizeSaleDetails(source.sale_details, 'saleDetails');
  return result;
}

function normalizePage(path: string, value: unknown): UnknownRecord {
  const result = { ...record(value, `page ${path}`) };
  if (!hasOwn(result, 'items')) return result;
  const base = path.split('?')[0];
  if (base === '/api/products') result.items = normalizeProducts(result.items, `page ${path}`);
  else if (base === '/api/sales') result.items = normalizeSales(result.items, `page ${path}`);
  else if (base === '/api/reservations') result.items = normalizeReservations(result.items, `page ${path}`);
  else if (base === '/api/stock/transfers') result.items = normalizeTransfers(result.items, `page ${path}`);
  return result;
}

/** Migra una caché completa, incluidas las páginas paginadas, sin mezclar branches. */
export function normalizeOfflineCache(value: unknown): { value: UnknownRecord; changed: boolean } {
  const source = record(value, 'cache');
  if (!containsLegacy(source)) return { value: source, changed: false };
  const result = { ...source };
  if (hasOwn(source, 'products') && source.products != null) result.products = normalizeProducts(source.products, 'cache.products');
  if (hasOwn(source, 'lowStock') && source.lowStock != null) result.lowStock = normalizeProducts(source.lowStock, 'cache.lowStock');
  if (hasOwn(source, 'sales') && source.sales != null) result.sales = normalizeSales(source.sales, 'cache.sales');
  if (hasOwn(source, 'saleDetails') && source.saleDetails != null) result.saleDetails = normalizeSaleDetails(source.saleDetails, 'cache.saleDetails');
  if (hasOwn(source, 'stockMovements') && source.stockMovements != null) result.stockMovements = normalizeMovements(source.stockMovements, 'cache.stockMovements');
  if (hasOwn(source, 'reservations') && source.reservations != null) result.reservations = normalizeReservations(source.reservations, 'cache.reservations');
  if (hasOwn(source, 'transfers') && source.transfers != null) result.transfers = normalizeTransfers(source.transfers, 'cache.transfers');
  if (hasOwn(source, 'reservationConsumptions') && source.reservationConsumptions != null) {
    result.reservationConsumptions = normalizeConsumptions(source.reservationConsumptions, 'cache.reservationConsumptions');
  }
  if (hasOwn(source, 'pages') && source.pages && typeof source.pages === 'object' && !Array.isArray(source.pages)) {
    result.pages = Object.fromEntries(Object.entries(source.pages).map(([path, page]) => [path, normalizePage(path, page)]));
  }
  return { value: result, changed: true };
}

function normalizeOperationBody(method: string, path: string, input: UnknownRecord): UnknownRecord {
  const result = { ...input };
  const base = path.split('?')[0];
  if (method === 'POST' && base.endsWith('/stock')) {
    return normalizeFields(result, { delta: 'delta_milesimas' }, 'operation stock', false);
  }
  if (method === 'POST' && /^\/api\/products\/[^/]+\/reservations$/.test(base)) {
    return normalizeFields(result, lineFields, 'operation reservation', false);
  }
  if ((method === 'POST' || method === 'PUT') && (base === '/api/products' || base.startsWith('/api/products/'))) {
    return normalizeFields(result, productFields, 'operation product', false);
  }
  if (method === 'POST' && base === '/api/stock/transfers') {
    return normalizeFields(result, lineFields, 'operation transfer', false);
  }
  if (method === 'POST' && base === '/api/sales') {
    if (hasOwn(result, 'lines')) {
      result.lines = array(result.lines, 'operation sales.lines').map((line, index) =>
        normalizeFields(record(line, `operation sales.lines[${index}]`), lineFields, `operation sales.lines[${index}]`, false));
    }
  }
  return result;
}

/** Normaliza una operación y fija la sucursal de la cola que la contiene. */
export function normalizePendingOperation(value: unknown, branch: string): UnknownRecord {
  const source = record(value, 'operation');
  const result = { ...source };
  const operationBranch = typeof source.branchId === 'string' && source.branchId
    ? source.branchId : branch;
  if (operationBranch !== branch) fail(`la operación pertenece a ${operationBranch}, no a ${branch}`);
  result.branchId = operationBranch;
  result.body = normalizeOperationBody(String(source.method || ''), String(source.path || ''), record(source.body, 'operation.body'));
  return result;
}
