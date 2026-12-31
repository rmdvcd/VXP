import { writable } from 'svelte/store';

/**
 * Compatibilidad tipada para imports legacy. Desktop ya no selecciona una
 * superficie distinta: todas las URLs usan la aplicación y los permisos comunes.
 */
export type AppMode = 'pwa' | 'desktop';

export const appMode = writable<AppMode>('pwa');

export function resolveAppMode(_search: string, _current: AppMode): AppMode {
  return 'pwa';
}

export function setAppMode(_mode: AppMode): void {
  // No guardar ni reactivar el modo Desktop heredado.
  appMode.set('pwa');
}
