import type { Settings } from './types';
import {
  configureCurrencyBase,
  convertCentsToDisplay,
  getCurrencyPreference
} from './currency';

let regional: Settings = {
  currency: 'USD',
  locale: 'es-ES',
  time_zone: 'UTC',
  utc_offset_minutes: 0
};
let moneyFormatter: Intl.NumberFormat | null = null;
let dateFormatter: Intl.DateTimeFormat | null = null;

export function configureFormatting(input: Partial<Settings>): void {
  regional = { ...regional, ...input };
  configureCurrencyBase(regional.currency);
  moneyFormatter = null;
  dateFormatter = null;
}

export function getFormattingSettings(): Settings {
  return { ...regional };
}

function money(currency: string): Intl.NumberFormat {
  if (!moneyFormatter || moneyFormatter.resolvedOptions().currency !== currency) {
    try {
      moneyFormatter = new Intl.NumberFormat(regional.locale, {
        style: 'currency',
        currency,
        minimumFractionDigits: 2,
        maximumFractionDigits: 2
      });
    } catch {
      moneyFormatter = new Intl.NumberFormat('es-ES', { style: 'currency', currency: 'USD' });
    }
  }
  return moneyFormatter;
}

function date(): Intl.DateTimeFormat {
  if (!dateFormatter) {
    try {
      dateFormatter = new Intl.DateTimeFormat(regional.locale, {
        dateStyle: 'medium',
        timeStyle: 'short',
        timeZone: regional.time_zone
      });
    } catch {
      dateFormatter = new Intl.DateTimeFormat('es-ES', {
        dateStyle: 'medium', timeStyle: 'short', timeZone: 'UTC'
      });
    }
  }
  return dateFormatter;
}

export function formatMoney(cents: number): string {
  if (!Number.isFinite(cents)) return '—';
  const preference = getCurrencyPreference();
  const converted = convertCentsToDisplay(cents, regional.currency, preference);
  if (converted === null) {
    // No cambiamos de moneda ni estimamos una tasa: el importe queda oculto
    // hasta que el usuario proporcione una conversión válida.
    return '—';
  }
  return money(preference.selected).format(converted / 100);
}

export function formatDate(value: string | number): string {
  const parsed = typeof value === 'number' ? value : Date.parse(value);
  const dateValue = new Date(parsed);
  // Date también rechaza números finitos fuera de su rango; no dejar que una
  // fecha corrupta de la API rompa el renderizado de una pantalla completa.
  return Number.isNaN(dateValue.getTime()) ? '—' : date().format(dateValue);
}

export function formatDay(value: string): string {
  const parsed = Date.parse(`${value}T00:00:00Z`);
  if (Number.isNaN(parsed)) return value;
  try {
    return new Intl.DateTimeFormat(regional.locale, { weekday: 'short', timeZone: 'UTC' }).format(new Date(parsed));
  } catch {
    return value;
  }
}

export function availableStock(product: { stock_on_hand_milesimas: number; stock_reserved_milesimas: number }): number {
  return product.stock_on_hand_milesimas - product.stock_reserved_milesimas;
}

export function isLowStock(product: { stock_on_hand_milesimas: number; stock_reserved_milesimas: number; low_stock_threshold_milesimas: number }): boolean {
  return availableStock(product) <= product.low_stock_threshold_milesimas;
}

export { formatQuantity } from './quantity';

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : 'Ocurrió un error inesperado';
}
