import { browser } from '$app/environment';
import { get } from 'svelte/store';
import { writable } from 'svelte/store';
import { ApiError, clearSession, clearSessionAndOffline, getStoredUser, getToken, logout, me, saveSession } from './api';
import type { AuthResponse, User } from './types';

export const user = writable<User | null>(null);
export const sessionReady = writable(false);

export async function restoreSession(): Promise<void> {
  if (!browser) return;
  const stored = getStoredUser();
  if (stored && getToken()) {
    user.set(stored);
    try {
      user.set(await me());
    } catch (cause) {
      // Sin red se conserva la sesión local y la cola offline. Un 403 es un
      // problema de permisos, no una prueba de que la sesión haya expirado.
      if (cause instanceof ApiError && cause.status === 401) {
        clearSession();
        user.set(null);
      }
    }
  }
  sessionReady.set(true);
}

export async function signIn(session: AuthResponse): Promise<void> {
  saveSession(session);
  user.set(session.user);
  sessionReady.set(true);
}

export async function signOut(options: { discardOffline?: boolean } = {}): Promise<boolean> {
  const discardOffline = options.discardOffline === true;
  try {
    if (getToken()) await logout();
  } catch {
    // La sesión local se limpia incluso si el servidor ya no está disponible.
  } finally {
    if (discardOffline) clearSessionAndOffline();
    else clearSession();
    user.set(null);
  }
  return discardOffline;
}

export function isAuthenticated(): boolean {
  return Boolean(get(user) && getToken());
}
