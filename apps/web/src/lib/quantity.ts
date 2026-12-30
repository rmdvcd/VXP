/** Cantidades físicas: el contrato JSON usa enteros de milésimas. */
export const QUANTITY_FACTOR = 1_000;

const MAX_SAFE_BIGINT = BigInt(Number.MAX_SAFE_INTEGER);
const MIN_SAFE_BIGINT = -MAX_SAFE_BIGINT;
const FACTOR_BIGINT = BigInt(QUANTITY_FACTOR);
const HALF_FACTOR_BIGINT = FACTOR_BIGINT / 2n;

function asSafeNumber(value: bigint): number {
  if (value < MIN_SAFE_BIGINT || value > MAX_SAFE_BIGINT) {
    throw new Error('La cantidad excede el rango numérico permitido.');
  }
  return Number(value);
}

/**
 * Convierte una cantidad decimal de unidades a milésimas sin usar floats.
 * Acepta punto o coma y como máximo tres decimales; no redondea Fracciones.
 */
export function parseQuantity(value: string | number): number {
  const raw = String(value).trim().replaceAll('_', '').replaceAll(' ', '');
  if (!raw) throw new Error('La cantidad no es válida.');
  const normalized = raw.replaceAll(',', '.');
  const negative = normalized.startsWith('-');
  const unsigned = normalized.startsWith('-') || normalized.startsWith('+')
    ? normalized.slice(1)
    : normalized;
  const parts = unsigned.split('.');
  if (parts.length > 2 || !/^\d+$/.test(parts[0] ?? '') ||
    (parts.length === 2 && !/^\d{1,3}$/.test(parts[1]))) {
    throw new Error('Usa una cantidad con como máximo tres decimales.');
  }
  const fraction = (parts[1] ?? '').padEnd(3, '0');
  const milesimas = BigInt(parts[0]) * FACTOR_BIGINT + BigInt(fraction || '0');
  return asSafeNumber(negative ? -milesimas : milesimas);
}

/** Forma una cantidad para mostrarla al usuario sin convertirla a float. */
export function formatQuantity(milesimas: number): string {
  if (!Number.isSafeInteger(milesimas)) return '—';
  const negative = milesimas < 0;
  const absolute = BigInt(Math.abs(milesimas));
  const whole = absolute / FACTOR_BIGINT;
  const fraction = absolute % FACTOR_BIGINT;
  const sign = negative ? '-' : '';
  if (fraction === 0n) return `${sign}${whole}`;
  const decimals = fraction.toString().padStart(3, '0').replace(/0+$/, '');
  return `${sign}${whole}.${decimals}`;
}

/** Convierte milésimas a unidades solo para editar un formulario, sin floats. */
export function quantityForInput(milesimas: number): string {
  const formatted = formatQuantity(milesimas);
  return formatted === '—' ? '0' : formatted;
}

/** Subtotal monetario con el mismo redondeo half-up que el servidor. */
export function subtotalCents(unitPriceCents: number, quantityMilesimas: number): number {
  if (!Number.isSafeInteger(unitPriceCents) || !Number.isSafeInteger(quantityMilesimas)) {
    throw new Error('El precio o la cantidad no es válida.');
  }
  const product = BigInt(unitPriceCents) * BigInt(quantityMilesimas);
  const negative = product < 0n;
  const absolute = negative ? -product : product;
  const rounded = (absolute + HALF_FACTOR_BIGINT) / FACTOR_BIGINT;
  return asSafeNumber(negative ? -rounded : rounded);
}

/** Devuelve 0 para entradas incompletas mientras el usuario escribe. */
export function previewSubtotalCents(unitPriceCents: number, quantity: string | number): number {
  try {
    return subtotalCents(unitPriceCents, parseQuantity(quantity));
  } catch {
    return 0;
  }
}
