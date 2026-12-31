import { beforeEach, describe, expect, it } from 'vitest';
import { configureFormatting, formatMoney } from './format';
import { convertCentsToDisplay, currencyPreference, resetCurrencyPreference, saveExchangeRates, selectDisplayCurrency, getCurrencyPreference } from './currency';
import { detailModeAllows, readDetailMode, selectDetailMode } from './detailMode';

describe('preferencias de presentación', () => {
  beforeEach(() => {
    localStorage.clear();
    resetCurrencyPreference();
    configureFormatting({ currency: 'CUP', locale: 'es-CU', time_zone: 'UTC', utc_offset_minutes: -300 });
  });

  it('guarda el nivel de detalle por pantalla', () => {
    selectDetailMode('/productos', 'simple');
    expect(readDetailMode('/productos')).toBe('simple');
    expect(readDetailMode('/ventas')).toBe('complete');
    expect(detailModeAllows('simple', 'advanced')).toBe(false);
    expect(detailModeAllows('advanced', 'advanced')).toBe(true);
    expect(detailModeAllows('advanced', 'complete')).toBe(false);
  });

  it('convierte CUP a USD y EUR con tasas manuales válidas', () => {
    expect(saveExchangeRates(300, 350)).toBe(true);
    selectDisplayCurrency('USD');
    expect(convertCentsToDisplay(30_000, 'CUP')).toBe(100);
    selectDisplayCurrency('EUR');
    expect(convertCentsToDisplay(35_000, 'CUP')).toBe(100);
    expect(formatMoney(35_000)).toContain('1.00');
    expect(formatMoney(35_000)).toContain('EUR');
    expect(getCurrencyPreference().selected).toBe('EUR');
  });

  it('no interpreta una moneda ISO no soportada como CUP', () => {
    saveExchangeRates(300, 350);
    selectDisplayCurrency('USD');
    configureFormatting({ currency: 'PEN' });
    expect(convertCentsToDisplay(10_000, 'PEN')).toBeNull();
    expect(formatMoney(10_000)).toBe('—');

    configureFormatting({ currency: ' cup ' });
    selectDisplayCurrency('CUP');
    expect(convertCentsToDisplay(30_000, 'cup')).toBe(30_000);
  });

  it('rechaza tasas vacías o negativas', () => {
    expect(saveExchangeRates(0, 350)).toBe(false);
    expect(saveExchangeRates(-1, 350)).toBe(false);
    expect(saveExchangeRates(Number.NaN, 350)).toBe(false);
  });

  it('no inventa una conversión ni activa una moneda sin tasa', () => {
    selectDisplayCurrency('USD');
    expect(getCurrencyPreference().selected).toBe('CUP');
    // es-CU puede representar CUP con el símbolo $, no con el código ISO.
    expect(formatMoney(35_000)).toContain('350');
    expect(formatMoney(35_000)).not.toContain('USD');
    saveExchangeRates(300, 350);
    selectDisplayCurrency('EUR');
    expect(formatMoney(35_000)).toContain('1.00');
    selectDisplayCurrency('USD');
    localStorage.removeItem('vxp.exchange-rates');
    resetCurrencyPreference();
    configureFormatting({ currency: 'CUP' });
    selectDisplayCurrency('EUR');
    expect(getCurrencyPreference().selected).toBe('CUP');
    currencyPreference.set({ selected: 'EUR', rates: { USD: 0, EUR: 0 } });
    expect(formatMoney(35_000)).toBe('—');
  });
});
