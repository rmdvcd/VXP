import { browser } from '$app/env';
import { writable } from 'svelte/store';

export type AppMode = 'pwa' | 'desktop';
const STORAGE_KEY = 'vxp.app.mode';

function storedMode(): AppMode {
  if (!browser) return 'pwa';
  try {
    return sessionStorage.getItem(STORAGE_KEY) === 'desktop' ? 'desktop' : 'pwa';
  } catch {
    return 'pwa';
  }
}

export const appMode = writable<AppMode>(storedMode());

export function resolveAppMode(search: string, current: AppMode): AppMode {
  const requested = new URLSearchParams(search).get('app');
  if (requested === 'desktop' || requested === 'pwa') return requested;
  return current;
}

export function setAppMode(mode: AppMode): void {
  appMode.set(mode);
  if (!browser) return;
  try { sessionStorage.setItem(STORAGE_KEY, mode); } catch { /* almacenamiento no disponible */ }
}
