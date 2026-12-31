import { browser } from '$app/env';
import { writable } from 'svelte/store';
import { themeColors } from './designTokens.ts';

export type Theme = 'light' | 'dark';

/**
 * El tema nunca se guarda como una preferencia de la aplicación. La PWA/Web
 * sigue `prefers-color-scheme`, incluyendo cambios mientras está abierta.
 */
export const theme = writable<Theme>('dark');

interface DesktopWindow extends Window {
  __TAURI__?: { core?: { invoke?: unknown } };
  __TAURI_INTERNALS__?: unknown;
}

/** Detecta el host nativo sin convertir una URL o un modo legacy en Desktop. */
export function isDesktopHost(): boolean {
  if (!browser) return false;
  const host = window as DesktopWindow;
  return Boolean(host.__TAURI__?.core?.invoke || host.__TAURI_INTERNALS__);
}

function applyTheme(value: Theme): void {
  theme.set(value);
  if (!browser) return;
  document.documentElement.dataset.theme = value;
  document.documentElement.style.colorScheme = value;
  document.querySelector('meta[name="theme-color"]')?.setAttribute(
    'content', value === 'dark' ? themeColors.dark : themeColors.light
  );
}

/** Aplica el tema del sistema y devuelve la función para quitar el listener. */
export function initTheme(): () => void {
  if (!browser || typeof window.matchMedia !== 'function') {
    applyTheme('dark');
    return () => undefined;
  }
  const query = window.matchMedia('(prefers-color-scheme: dark)');
  const update = (): void => applyTheme(query.matches ? 'dark' : 'light');
  update();
  if (typeof query.addEventListener === 'function') {
    query.addEventListener('change', update);
    return () => query.removeEventListener('change', update);
  }
  // Safari antiguo: se conserva compatibilidad sin crear una preferencia manual.
  query.addListener(update);
  return () => query.removeListener(update);
}

/** Útil para el host Desktop, que puede solicitar explícitamente un tema. */
export function setTheme(value: Theme): void {
  if (value === 'light' || value === 'dark') applyTheme(value);
}
