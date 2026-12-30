import { describe, expect, it } from 'vitest';

import {
  formatQuantity,
  parseQuantity,
  previewSubtotalCents,
  quantityForInput,
  subtotalCents
} from './quantity';

describe('cantidades físicas de escala 3', () => {
  it('convierte texto decimal a milésimas sin redondear fracciones', () => {
    expect(parseQuantity('1')).toBe(1000);
    expect(parseQuantity('1.001')).toBe(1001);
    expect(parseQuantity('0,125')).toBe(125);
    expect(parseQuantity('-2.5')).toBe(-2500);
    expect(parseQuantity('1_000.25')).toBe(1000250);
  });

  it('rechaza decimales excesivos y valores no seguros', () => {
    expect(() => parseQuantity('1.0001')).toThrow('tres decimales');
    expect(() => parseQuantity('')).toThrow('no es válida');
    expect(() => parseQuantity(Number.MAX_SAFE_INTEGER)).toThrow('rango numérico');
  });

  it('formatea y reabre cantidades sin pasar por un float', () => {
    expect(formatQuantity(1000)).toBe('1');
    expect(formatQuantity(1001)).toBe('1.001');
    expect(formatQuantity(1250)).toBe('1.25');
    expect(formatQuantity(-5)).toBe('-0.005');
    expect(formatQuantity(Number.NaN)).toBe('—');
    expect(quantityForInput(1001)).toBe('1.001');
    expect(parseQuantity(quantityForInput(1001))).toBe(1001);
  });

  it('redondea el subtotal half-up una sola vez, también con signo negativo', () => {
    expect(subtotalCents(1000, 1000)).toBe(1000);
    expect(subtotalCents(1000, 1)).toBe(1);
    expect(subtotalCents(1, 3)).toBe(0);
    expect(subtotalCents(1, 500)).toBe(1);
    expect(subtotalCents(1, -500)).toBe(-1);
    expect(subtotalCents(100, 1250)).toBe(125);
    expect(previewSubtotalCents(100, '1.25')).toBe(125);
    expect(previewSubtotalCents(100, '1.2500')).toBe(0);
  });

  it('rechaza desbordes antes de convertir el resultado a Number', () => {
    expect(() => subtotalCents(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER)).toThrow('rango numérico');
  });
});
