import { describe, expect, it } from 'vitest';
import { availableStock, errorMessage, formatDate, formatMoney, isLowStock } from './format';

describe('formatters and inventory rules', () => {
  it('calculates available stock without hiding reserved units', () => {
    expect(availableStock({ stock_on_hand: 10, stock_reserved: 3 })).toBe(7);
    expect(isLowStock({ stock_on_hand: 5, stock_reserved: 3, low_stock_threshold: 2 })).toBe(true);
  });

  it('formats cents as money', () => {
    expect(formatMoney(1250)).toContain('12,50');
  });

  it('marks stock at or below the threshold as low', () => {
    expect(isLowStock({ stock_on_hand: 5, stock_reserved: 0, low_stock_threshold: 5 })).toBe(true);
    expect(isLowStock({ stock_on_hand: 8, stock_reserved: 0, low_stock_threshold: 5 })).toBe(false);
  });

  it('formats valid dates and marks invalid dates', () => {
    expect(formatDate('2026-12-18T12:00:00Z')).not.toBe('—');
    expect(formatDate('not-a-date')).toBe('—');
    expect(formatDate(0)).not.toBe('—');
  });

  it('provides a useful error message', () => {
    expect(errorMessage(new Error('Error de prueba'))).toBe('Error de prueba');
    expect(errorMessage(null)).toBe('Ocurrió un error inesperado');
  });
});
