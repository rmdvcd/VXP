import { browser } from '$app/env';
import { get, writable } from 'svelte/store';

/** Niveles de detalle disponibles en Web/PWA y en las apps móviles. */
export const DETAIL_MODES = ['simple', 'advanced', 'complete'] as const;
export type DetailMode = (typeof DETAIL_MODES)[number];
export type DetailRequirement = 'basic' | 'advanced' | 'complete';

const STORAGE_PREFIX = 'vxp.detail-mode.';
const DEFAULT_MODE: DetailMode = 'complete';

/** El modo completo conserva el comportamiento histórico al abrir una pantalla. */
export const detailMode = writable<DetailMode>(DEFAULT_MODE);

export function isDetailMode(value: unknown): value is DetailMode {
  return typeof value === 'string' && (DETAIL_MODES as readonly string[]).includes(value);
}

function storageKey(path: string): string {
  const normalized = path.split(/[?#]/, 1)[0].replace(/^\/+|\/+$/g, '') || 'inicio';
  return `${STORAGE_PREFIX}${normalized.replace(/[^a-zA-Z0-9_-]/g, '-')}`;
}

export function readDetailMode(path: string): DetailMode {
  if (!browser) return DEFAULT_MODE;
  try {
    const saved = localStorage.getItem(storageKey(path));
    return isDetailMode(saved) ? saved : DEFAULT_MODE;
  } catch {
    return DEFAULT_MODE;
  }
}

export function syncDetailMode(path: string): DetailMode {
  const mode = readDetailMode(path);
  if (get(detailMode) !== mode) detailMode.set(mode);
  return mode;
}

export function selectDetailMode(path: string, mode: DetailMode): void {
  if (!isDetailMode(mode)) return;
  detailMode.set(mode);
  if (!browser) return;
  try { localStorage.setItem(storageKey(path), mode); } catch { /* el selector sigue activo sin persistencia */ }
}

/** Un nivel básico siempre está disponible; los demás se ocultan según el modo. */
export function detailModeAllows(mode: DetailMode, requirement: DetailRequirement = 'basic'): boolean {
  if (requirement === 'basic') return true;
  if (requirement === 'advanced') return mode === 'advanced' || mode === 'complete';
  return mode === 'complete';
}

export function detailModeLabel(mode: DetailMode): string {
  return ({ simple: 'Simple', advanced: 'Avanzado', complete: 'Completo' })[mode];
}
