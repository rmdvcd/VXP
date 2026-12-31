import { browser } from '$app/env';
import { get, writable } from 'svelte/store';

export const DISPLAY_CURRENCIES = ['CUP', 'USD', 'EUR'] as const;
export type DisplayCurrency = (typeof DISPLAY_CURRENCIES)[number];

export interface ExchangeRates {
  /** CUP que equivalen a una unidad de USD. */
  USD: number;
  /** CUP que equivalen a una unidad de EUR. */
  EUR: number;
}

export interface CurrencyPreference {
  selected: DisplayCurrency;
  rates: ExchangeRates;
}

const CURRENCY_KEY = 'vxp.display-currency';
const RATES_KEY = 'vxp.exchange-rates';
const DEFAULT_PREFERENCE: CurrencyPreference = {
  // Coincide con el valor regional inicial de format.ts. El servidor puede
  // cambiarlo mediante configureCurrencyBase.
  selected: 'USD',
  rates: { USD: 0, EUR: 0 }
};

let explicitSelection = false;
let baseCurrency: DisplayCurrency | null = DEFAULT_PREFERENCE.selected;

function validRate(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value > 0;
}

function supportedCurrency(value: unknown): value is DisplayCurrency {
  return typeof value === 'string' && (DISPLAY_CURRENCIES as readonly string[]).includes(value);
}

function normalizeBase(value: string): DisplayCurrency | null {
  const normalized = value.trim().toUpperCase();
  return supportedCurrency(normalized) ? normalized : null;
}

function rateFor(currency: DisplayCurrency, rates: ExchangeRates): number {
  return currency === 'CUP' ? 1 : rates[currency];
}

/** ¿Existe una ruta CUP entre las dos monedas, sin inventar una tasa? */
function canConvert(from: DisplayCurrency, to: DisplayCurrency, rates: ExchangeRates): boolean {
  if (from === to) return true;
  return validRate(rateFor(from, rates)) && validRate(rateFor(to, rates));
}

function freshDefault(): CurrencyPreference {
  return { ...DEFAULT_PREFERENCE, rates: { ...DEFAULT_PREFERENCE.rates } };
}

function readPreference(): CurrencyPreference {
  if (!browser) return freshDefault();
  try {
    const stored = localStorage.getItem(CURRENCY_KEY);
    const parsedRates = JSON.parse(localStorage.getItem(RATES_KEY) || 'null') as Partial<ExchangeRates> | null;
    const rates = {
      USD: validRate(parsedRates?.USD) ? parsedRates.USD : 0,
      EUR: validRate(parsedRates?.EUR) ? parsedRates.EUR : 0
    };
    const candidate = supportedCurrency(stored) ? stored : DEFAULT_PREFERENCE.selected;
    const valid = supportedCurrency(stored) && baseCurrency !== null && canConvert(baseCurrency, candidate, rates);
    explicitSelection = valid;
    return { selected: valid ? candidate : DEFAULT_PREFERENCE.selected, rates };
  } catch {
    explicitSelection = false;
    return freshDefault();
  }
}

/** Estado reactivo para el combobox y para que las vistas vuelvan a formatear. */
export const currencyPreference = writable<CurrencyPreference>(readPreference());

export function getCurrencyPreference(): CurrencyPreference {
  return get(currencyPreference);
}

export function configureCurrencyBase(base: string): void {
  const nextBase = normalizeBase(base);
  baseCurrency = nextBase;
  const current = get(currencyPreference);
  const canKeepSelection = nextBase !== null && canConvert(nextBase, current.selected, current.rates);
  const selected = canKeepSelection ? current.selected : nextBase ?? current.selected;
  // Si se recurre a la moneda base, la selección manual anterior ya no está activa.
  explicitSelection = canKeepSelection && explicitSelection;
  currencyPreference.set({ ...current, selected });
}

export function selectDisplayCurrency(selected: DisplayCurrency): void {
  if (!supportedCurrency(selected)) return;
  const current = get(currencyPreference);
  if (baseCurrency === null || !canConvert(baseCurrency, selected, current.rates)) return;
  explicitSelection = true;
  currencyPreference.set({ ...current, selected });
  if (!browser) return;
  try { localStorage.setItem(CURRENCY_KEY, selected); } catch { /* la selección sigue activa en memoria */ }
}

export function saveExchangeRates(usd: number, eur: number): boolean {
  if (!validRate(usd) || !validRate(eur)) return false;
  const rates = { USD: usd, EUR: eur };
  currencyPreference.update((current) => ({ ...current, rates }));
  if (browser) {
    try { localStorage.setItem(RATES_KEY, JSON.stringify(rates)); } catch { /* la tasa sigue activa en memoria */ }
  }
  return true;
}

/**
 * Convierte importes en centavos desde la moneda del servidor a la moneda de
 * presentación. `null` significa que falta una tasa y no debe mostrarse un
 * importe aparentemente válido.
 */
export function convertCentsToDisplay(
  cents: number,
  base: string,
  preference: CurrencyPreference = getCurrencyPreference()
): number | null {
  if (!Number.isFinite(cents)) return null;
  const from = normalizeBase(base);
  const target = preference.selected;
  if (from === null || !canConvert(from, target, preference.rates)) return null;
  if (from === target) return cents;

  const toCup = (value: number, currency: DisplayCurrency): number =>
    value * rateFor(currency, preference.rates);
  const fromCup = (value: number, currency: DisplayCurrency): number =>
    value / rateFor(currency, preference.rates);
  return fromCup(toCup(cents, from), target);
}

/** Restablece el estado local; se usa al cambiar de sucursal o en tests. */
export function resetCurrencyPreference(): void {
  explicitSelection = false;
  baseCurrency = DEFAULT_PREFERENCE.selected;
  currencyPreference.set(freshDefault());
  if (!browser) return;
  try {
    localStorage.removeItem(CURRENCY_KEY);
    localStorage.removeItem(RATES_KEY);
  } catch { /* almacenamiento no disponible */ }
}
