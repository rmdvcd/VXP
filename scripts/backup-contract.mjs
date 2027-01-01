// Contrato explícito de respaldos VXP.
//
// v1/v2: cantidades físicas en unidades enteras y nombres legacy.
// v3: cantidades físicas en milésimas y nombres `_milesimas`.
// La normalización nunca adivina la escala de una clave ambigua: rechaza las
// mezclas y conserva los importes, validando los subtotales antes de importar.

export const BACKUP_FORMAT_VERSION = 3;
export const QUANTITY_FACTOR = 1_000;

const legacyPhysicalFields = {
  stock_on_hand: 'stock_on_hand_milesimas',
  stock_reserved: 'stock_reserved_milesimas',
  low_stock_threshold: 'low_stock_threshold_milesimas',
  quantity: 'quantity_milesimas',
  quantity_delta: 'quantity_delta_milesimas',
  consumed_quantity: 'consumed_quantity_milesimas',
  delta: 'delta_milesimas'
};

function fail(message) {
  throw new Error(`Respaldo no válido: ${message}`);
}

function safeInteger(value, label) {
  if (!Number.isSafeInteger(value)) fail(`${label} debe ser un entero seguro`);
  return value;
}

function subtotalCents(unitPriceCents, quantityMilesimas) {
  const product = BigInt(unitPriceCents) * BigInt(quantityMilesimas);
  const negative = product < 0n;
  const absolute = negative ? -product : product;
  const rounded = (absolute + 500n) / 1_000n;
  const result = negative ? -rounded : rounded;
  if (result > BigInt(Number.MAX_SAFE_INTEGER) || result < BigInt(Number.MIN_SAFE_INTEGER)) {
    fail('el subtotal excede el rango numérico');
  }
  return Number(result);
}

function normalizeField(record, legacyName, currentName, { required = true, defaultValue } = {}, legacy, label) {
  const hasLegacy = Object.hasOwn(record, legacyName);
  const hasCurrent = Object.hasOwn(record, currentName);
  if (legacy) {
    if (hasCurrent) fail(`${label} mezcla ${legacyName} y ${currentName}`);
    if (hasLegacy) {
      const units = safeInteger(record[legacyName], `${label}.${legacyName}`);
      const milesimas = units * QUANTITY_FACTOR;
      if (!Number.isSafeInteger(milesimas)) fail(`${label}.${legacyName} desborda la escala 3`);
      delete record[legacyName];
      record[currentName] = milesimas;
    } else if (defaultValue !== undefined) {
      record[currentName] = defaultValue;
    } else if (required) {
      fail(`${label} falta ${legacyName}`);
    }
    return;
  }

  if (hasLegacy) fail(`${label} usa ${legacyName} en un Backup v3`);
  if (!hasCurrent) {
    if (defaultValue !== undefined) record[currentName] = defaultValue;
    else if (required) fail(`${label} falta ${currentName}`);
  } else {
    safeInteger(record[currentName], `${label}.${currentName}`);
  }
}

function normalizeArray(record, key, legacy, label, normalizeItem) {
  if (!Object.hasOwn(record, key)) return;
  if (!Array.isArray(record[key])) fail(`${label}.${key} debe ser un array`);
  record[key].forEach((item, index) => {
    if (!item || typeof item !== 'object' || Array.isArray(item)) fail(`${label}.${key}[${index}] debe ser un objeto`);
    normalizeItem(item, `${label}.${key}[${index}]`);
  });
}

function normalizeProduct(product, legacy, label) {
  if (legacy && Object.hasOwn(product, 'codigo_barras')) fail(`${label} incluye codigo_barras en un Backup legacy`);
  for (const [oldName, newName] of [
    ['stock_on_hand', 'stock_on_hand_milesimas'],
    ['stock_reserved', 'stock_reserved_milesimas'],
    ['low_stock_threshold', 'low_stock_threshold_milesimas']
  ]) normalizeField(product, oldName, newName, {}, legacy, label);
}

function normalizeSaleLine(line, legacy, label) {
  if (legacy && Object.hasOwn(line, 'product_codigo_barras')) fail(`${label} incluye product_codigo_barras en un Backup legacy`);
  normalizeField(line, 'quantity', 'quantity_milesimas', {}, legacy, label);
  const quantity = safeInteger(line.quantity_milesimas, `${label}.quantity_milesimas`);
  const price = safeInteger(line.unit_price_cents, `${label}.unit_price_cents`);
  const total = safeInteger(line.line_total_cents, `${label}.line_total_cents`);
  if (quantity <= 0 || price < 0 || total < 0) {
    fail(`${label} tiene cantidad, precio o subtotal no válido`);
  }
  // En v1/v2 la cantidad original era entera; al multiplicarla por 1000 el
  // subtotal no cambia. En v3 se aplica el redondeo half-up del dominio.
  const expected = legacy
    ? safeInteger((quantity / QUANTITY_FACTOR) * price, `${label}.line_total_cents`)
    : subtotalCents(price, quantity);
  if (expected !== total) fail(`${label}.line_total_cents no coincide con cantidad y precio`);
}

function normalizeSaleDetail(detail, legacy, label) {
  if (!detail.sale || typeof detail.sale !== 'object' || Array.isArray(detail.sale)) fail(`${label}.sale debe ser un objeto`);
  normalizeArray(detail.sale, 'lines', legacy, `${label}.sale`, (line, lineLabel) => normalizeSaleLine(line, legacy, lineLabel));

  // El total persistido no es un campo independiente: debe coincidir con las
  // líneas y con los ajustes monetarios guardados en los metadatos.
  const sale = detail.sale;
  if (!Array.isArray(sale.lines)) fail(`${label}.sale.lines debe ser un array`);
  const metadata = { ...recordObject(detail.metadata, `${label}.metadata`) };
  // Los respaldos legacy anteriores a los ajustes no tienen estas columnas.
  // Materializamos el default antes de validar para que el DTO v3 reciba campos
  // completos; un ajuste presente pero inconsistent no se descarta.
  if (!Object.hasOwn(metadata, 'discount_cents')) metadata.discount_cents = 0;
  if (!Object.hasOwn(metadata, 'tax_cents')) metadata.tax_cents = 0;
  detail.metadata = metadata;
  const total = safeInteger(sale.total_cents, `${label}.sale.total_cents`);
  const discount = safeInteger(metadata.discount_cents, `${label}.metadata.discount_cents`);
  const tax = safeInteger(metadata.tax_cents, `${label}.metadata.tax_cents`);
  if (discount < 0 || tax < 0) fail(`${label}.metadata descuento e impuesto no pueden ser negativos`);
  let subtotal = 0n;
  for (const [index, line] of sale.lines.entries()) {
    subtotal += BigInt(safeInteger(line.line_total_cents, `${label}.sale.lines[${index}].line_total_cents`));
  }
  if (subtotal > BigInt(Number.MAX_SAFE_INTEGER)) fail(`${label}.sale desborda el subtotal`);
  const expected = subtotal + BigInt(tax) - BigInt(discount);
  if (expected < 0n || expected > BigInt(Number.MAX_SAFE_INTEGER) || Number(expected) !== total) {
    fail(`${label}.sale.total_cents no coincide con líneas, descuento e impuesto`);
  }
}

function recordObject(value, label) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) fail(`${label} debe ser un objeto`);
  return value;
}

function normalizeMovement(movement, legacy, label) {
  normalizeField(movement, 'quantity_delta', 'quantity_delta_milesimas', {}, legacy, label);
}

function normalizeReservation(reservation, legacy, label) {
  normalizeField(reservation, 'quantity', 'quantity_milesimas', {}, legacy, label);
  normalizeField(reservation, 'consumed_quantity', 'consumed_quantity_milesimas', { required: false, defaultValue: 0 }, legacy, label);
}

function normalizeConsumption(consumption, legacy, label) {
  normalizeField(consumption, 'quantity', 'quantity_milesimas', {}, legacy, label);
}

function normalizeTransfer(transfer, legacy, label) {
  normalizeField(transfer, 'quantity', 'quantity_milesimas', {}, legacy, label);
}

const BUSINESS_MODULE_ALIASES = new Map([
  ['cuadre', 'cuadre'], ['caja', 'cuadre'],
  ['contabilidad', 'contabilidad'], ['contable', 'contabilidad'],
  ['monedas', 'monedas'], ['tasas-cambio', 'monedas'], ['tasas_de_cambio', 'monedas'],
  ['precios', 'precios'], ['historial-precios', 'precios'], ['historial_de_precios', 'precios'],
  ['fichas-costo', 'fichas-costo'], ['fichas_costo', 'fichas-costo'], ['costo', 'fichas-costo'], ['ipv', 'fichas-costo'],
  ['fiados', 'fiados'], ['fiado', 'fiados'], ['cuentas-por-cobrar', 'fiados'],
  ['licencia', 'licencia'], ['license', 'licencia'],
  ['impresiones', 'impresiones'], ['impresion', 'impresiones'], ['prints', 'impresiones']
]);

function normalizeBusinessRecord(record, label) {
  for (const field of ['module', 'id', 'branch_id']) {
    if (typeof record[field] !== 'string' || !record[field].trim()) {
      fail(`${label}.${field} debe ser una cadena no vacía`);
    }
  }
  const module = BUSINESS_MODULE_ALIASES.get(record.module.trim().toLowerCase());
  if (!module) fail(`${label}.module no compatible`);
  record.module = module;
  if (!Number.isSafeInteger(record.revision) || record.revision < 0) {
    fail(`${label}.revision debe ser un entero no negativo`);
  }
  for (const field of ['created_at', 'updated_at']) {
    if (typeof record[field] !== 'string' || !Number.isFinite(Date.parse(record[field]))) {
      fail(`${label}.${field} debe ser una fecha ISO`);
    }
  }
  if (record.deleted_at !== undefined && record.deleted_at !== null &&
      (typeof record.deleted_at !== 'string' || !Number.isFinite(Date.parse(record.deleted_at)))) {
    fail(`${label}.deleted_at debe ser una fecha ISO o null`);
  }
  if (!record.data || typeof record.data !== 'object' || Array.isArray(record.data)) {
    fail(`${label}.data debe ser un objeto JSON`);
  }
}

/**
 * Devuelve una copia normalizada a v3. No muta el respaldo recibido.
 * v1/v2 se convierten de unidades a milésimas; v3 solo acepta su forma actual.
 */
export function normalizeBackup(backup) {
  if (!backup || typeof backup !== 'object' || Array.isArray(backup)) fail('el cuerpo debe ser un objeto');
  const version = backup.format_version;
  if (![1, 2, BACKUP_FORMAT_VERSION].includes(version)) fail(`formato ${String(version)} no compatible`);
  const legacy = version !== BACKUP_FORMAT_VERSION;
  const normalized = structuredClone(backup);

  normalizeArray(normalized, 'products', legacy, 'backup', (product, label) => normalizeProduct(product, legacy, label));
  normalizeArray(normalized, 'sales', legacy, 'backup', (detail, label) => normalizeSaleDetail(detail, legacy, label));
  normalizeArray(normalized, 'stock_movements', legacy, 'backup', (movement, label) => normalizeMovement(movement, legacy, label));
  normalizeArray(normalized, 'reservations', legacy, 'backup', (reservation, label) => normalizeReservation(reservation, legacy, label));
  normalizeArray(normalized, 'reservation_consumptions', legacy, 'backup', (consumption, label) => normalizeConsumption(consumption, legacy, label));
  normalizeArray(normalized, 'transfers', legacy, 'backup', (transfer, legacyLabel) => normalizeTransfer(transfer, legacy, legacyLabel));
  normalizeArray(normalized, 'business_records', legacy, 'backup', normalizeBusinessRecord);

  normalized.format_version = BACKUP_FORMAT_VERSION;
  return normalized;
}

// Exportado para pruebas del contrato y para evitar que otros importadores
// acepten accidentalmente una clave física legacy sin declaring su escala.
export const LEGACY_PHYSICAL_FIELDS = Object.freeze({ ...legacyPhysicalFields });
