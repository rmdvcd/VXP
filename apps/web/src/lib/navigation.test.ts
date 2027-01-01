import { describe, expect, it } from 'vitest';
import { adjacentPath, classifySwipe } from './navigation';

describe('navegación por swipe', () => {
  it('abre desde el borde y cierra el menú en horizontal', () => {
    expect(classifySwipe({ startX: 20, startY: 100, endX: 120, endY: 105 }, false, true)).toBe('open-menu');
    expect(classifySwipe({ startX: 200, startY: 100, endX: 80, endY: 105 }, true, true)).toBe('close-menu');
  });

  it('cambia de pantalla sólo con un gesto horizontal suficiente', () => {
    expect(classifySwipe({ startX: 300, startY: 100, endX: 180, endY: 105 }, false, true)).toBe('next');
    expect(classifySwipe({ startX: 180, startY: 100, endX: 300, endY: 105 }, false, true)).toBe('previous');
    expect(classifySwipe({ startX: 300, startY: 100, endX: 290, endY: 220 }, false, true)).toBe('none');
    expect(classifySwipe({ startX: 20, startY: 100, endX: 120, endY: 105 }, false, false)).toBe('none');
    expect(classifySwipe({ startX: 200, startY: 100, endX: 300, endY: 105 }, true, true)).toBe('none');
  });

  it('no sale de los destinos disponibles', () => {
    const paths = ['/', '/productos', '/ventas'];
    expect(adjacentPath(paths, '/', 'next')).toBe('/productos');
    expect(adjacentPath(paths, '/productos', 'previous')).toBe('/');
    expect(adjacentPath(paths, '/', 'previous')).toBeNull();
    expect(adjacentPath(paths, '/ventas', 'next')).toBeNull();
    expect(adjacentPath(paths, '/ajustes', 'next')).toBeNull();
    expect(adjacentPath(['/'], '/', 'next')).toBeNull();
  });
});
