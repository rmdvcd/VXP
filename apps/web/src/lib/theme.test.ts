import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { get } from 'svelte/store';
import { initTheme, isDesktopHost, setTheme, theme } from './theme.ts';
import { themeColors } from './designTokens.ts';

type MediaListener = (event: { matches: boolean }) => void;

function mediaQuery(matches: boolean, modern = true) {
  const listeners = new Set<MediaListener>();
  return {
    matches,
    media: '(prefers-color-scheme: dark)',
    addEventListener: modern ? vi.fn((_: string, listener: MediaListener) => listeners.add(listener)) : undefined,
    removeEventListener: modern ? vi.fn((_: string, listener: MediaListener) => listeners.delete(listener)) : undefined,
    addListener: modern ? undefined : vi.fn((listener: MediaListener) => listeners.add(listener)),
    removeListener: modern ? undefined : vi.fn((listener: MediaListener) => listeners.delete(listener)),
    emit(value: boolean) {
      this.matches = value;
      listeners.forEach((listener) => listener({ matches: value }));
    }
  };
}

beforeEach(() => {
  document.documentElement.removeAttribute('data-theme');
  document.documentElement.style.colorScheme = '';
  document.head.innerHTML = '<meta name="theme-color" content="">';
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  Reflect.deleteProperty(window, '__TAURI__');
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
});

describe('tema del sistema', () => {
  it('aplica claro/oscuro y actualiza el meta theme-color', () => {
    const query = mediaQuery(true);
    vi.stubGlobal('matchMedia', vi.fn(() => query));

    const stop = initTheme();
    expect(get(theme)).toBe('dark');
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(document.documentElement.style.colorScheme).toBe('dark');
    expect(document.querySelector('meta[name="theme-color"]')).toHaveAttribute('content', themeColors.dark);

    query.emit(false);
    expect(get(theme)).toBe('light');
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(document.querySelector('meta[name="theme-color"]')).toHaveAttribute('content', themeColors.light);

    stop();
    expect(query.removeEventListener).toHaveBeenCalledWith('change', expect.any(Function));
  });

  it('conserva compatibilidad con MediaQueryList antiguo', () => {
    const query = mediaQuery(false, false);
    vi.stubGlobal('matchMedia', vi.fn(() => query));

    const stop = initTheme();
    expect(get(theme)).toBe('light');
    expect(query.addListener).toHaveBeenCalledOnce();
    query.emit(true);
    expect(get(theme)).toBe('dark');
    stop();
    expect(query.removeListener).toHaveBeenCalledOnce();
  });

  it('usa oscuro y un cleanup seguro si matchMedia no existe', () => {
    vi.stubGlobal('matchMedia', undefined);
    const stop = initTheme();
    expect(get(theme)).toBe('dark');
    expect(stop()).toBeUndefined();
  });

  it('permite establecer solo temas válidos', () => {
    setTheme('light');
    expect(get(theme)).toBe('light');
    setTheme('blue' as 'light');
    expect(get(theme)).toBe('light');
    setTheme('dark');
    expect(get(theme)).toBe('dark');
  });
});

describe('detección del host Desktop', () => {
  it('no se activa por URLs ni por un objeto Tauri vacío', () => {
    expect(isDesktopHost()).toBe(false);
    Reflect.set(window, '__TAURI__', {});
    expect(isDesktopHost()).toBe(false);
  });

  it('reconoce core.invoke e __TAURI_INTERNALS__', () => {
    Reflect.set(window, '__TAURI__', { core: { invoke: () => undefined } });
    expect(isDesktopHost()).toBe(true);
    Reflect.set(window, '__TAURI__', undefined);
    Reflect.set(window, '__TAURI_INTERNALS__', {});
    expect(isDesktopHost()).toBe(true);
  });
});
