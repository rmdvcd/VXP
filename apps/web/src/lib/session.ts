import { browser } from '$app/environment';
import { get } from 'svelte/store';
import { writable } from 'svelte/store';
import { ApiError, clearSession, getStoredUser, getToken, logout, me, saveSession } from './api';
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
      // Sin red se conserva la sesión local y la cola offline. Solo una
      // respuesta de autorización inequívoca debe cerrar la sesión.
      if (cause instanceof ApiError && (cause.status === 401 || cause.status === 403)) {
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

export async function signOut(): Promise<void> {
  try {
    if (getToken()) await logout();
  } catch {
    // La sesión local se limpia incluso si el servidor ya no está disponible.
  } finally {
    clearSession();
    user.set(null);
  }
}

export function isAuthenticated(): boolean {
  return Boolean(get(user) && getToken());
}
