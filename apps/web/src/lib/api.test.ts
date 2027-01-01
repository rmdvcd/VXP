import { describe, expect, it } from 'vitest';
import { availableStock, errorMessage, formatDate, formatMoney, isLowStock } from './format';

describe('formatters and inventory rules', () => {
  it('calculates available stock without hiding reserved units', () => {
    expect(availableStock({ stock_on_hand_milesimas: 10000, stock_reserved_milesimas: 3000 })).toBe(7000);
    expect(isLowStock({ stock_on_hand_milesimas: 5000, stock_reserved_milesimas: 3000, low_stock_threshold_milesimas: 2000 })).toBe(true);
  });

  it('formats cents as money', () => {
    expect(formatMoney(1250)).toContain('12,50');
  });

  it('marks stock at or below the threshold as low', () => {
    expect(isLowStock({ stock_on_hand_milesimas: 5000, stock_reserved_milesimas: 0, low_stock_threshold_milesimas: 5000 })).toBe(true);
    expect(isLowStock({ stock_on_hand_milesimas: 8000, stock_reserved_milesimas: 0, low_stock_threshold_milesimas: 5000 })).toBe(false);
  });

  it('formats valid dates and marks invalid dates', () => {
    expect(formatDate('2026-12-18T12:00:00Z')).not.toBe('—');
    expect(formatDate('not-a-date')).toBe('—');
    expect(formatDate(Number.POSITIVE_INFINITY)).toBe('—');
    expect(formatDate(1e20)).toBe('—');
    expect(formatDate(0)).not.toBe('—');
  });

  it('provides a useful error message', () => {
    expect(errorMessage(new Error('Error de prueba'))).toBe('Error de prueba');
    expect(errorMessage(null)).toBe('Ocurrió un error inesperado');
  });
});
