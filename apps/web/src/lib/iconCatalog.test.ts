import { describe, expect, it } from 'vitest';
import { iconAliases, iconPaths, iconStrokeWidth, resolveIconName } from './iconCatalog.ts';

describe('catálogo de iconos compartido', () => {
  it('resuelve cada alias legacy a la geometría canónica', () => {
    for (const [alias, canonical] of Object.entries(iconAliases)) {
      expect(resolveIconName(alias)).toBe(canonical);
      expect(iconPaths[resolveIconName(alias)]).toBe(iconPaths[canonical]);
    }
  });

  it('conserva los glifos nuevos y el fallback seguro', () => {
    expect(iconPaths.grafico).toBeTypeOf('string');
    expect(iconPaths.editar).toBeTypeOf('string');
    expect(iconPaths.salir).toBeTypeOf('string');
    expect(resolveIconName('desconocido')).toBe('caja');
    expect(iconPaths[resolveIconName('desconocido')]).toBe(iconPaths.caja);
    expect(resolveIconName('__proto__')).toBe('caja');
    expect(resolveIconName('constructor')).toBe('caja');
  });

  it('usa la rejilla y el trazo del catálogo móvil', () => {
    expect(iconStrokeWidth).toBe(1.8);
    expect(iconPaths.inicio).toContain('M3 10.5');
  });
});
