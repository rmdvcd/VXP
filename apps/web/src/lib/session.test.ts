import { get } from 'svelte/store';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { clearOfflineData } from './offline';
import { saveSession } from './api';
import { isAuthenticated, restoreSession, sessionReady, signIn, signOut, user } from './session';
import type { AuthResponse, User } from './types';

const account: User = { id: 'user-1', username: 'admin', role: 'admin', active: true };
const session: AuthResponse = { token: 'session-token', user: account };

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
}

describe('sesión local', () => {
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
    clearOfflineData();
    user.set(null);
    sessionReady.set(false);
    vi.stubGlobal('fetch', vi.fn());
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    clearOfflineData();
  });

  it('restaura una sesión válida y actualiza el usuario desde el servidor', async () => {
    saveSession(session);
    vi.mocked(fetch).mockResolvedValue(json(account));
    await restoreSession();
    expect(get(user)).toEqual(account);
    expect(get(sessionReady)).toBe(true);
    expect(isAuthenticated()).toBe(true);
  });

  it('conserva la sesión local ante una falla de red', async () => {
    saveSession(session);
    vi.mocked(fetch).mockRejectedValue(new TypeError('offline'));
    await restoreSession();
    expect(get(user)).toEqual(account);
    expect(getTokenForTest()).toBe('session-token');
    expect(get(sessionReady)).toBe(true);
  });

  it('limpia las credenciales ante 401 pero no ante otros errores', async () => {
    saveSession(session);
    vi.mocked(fetch).mockResolvedValue(json({ error: 'sesión expirada' }, 401));
    await restoreSession();
    expect(get(user)).toBeNull();
    expect(getTokenForTest()).toBeNull();

    saveSession(session);
    vi.mocked(fetch).mockResolvedValue(json({ error: 'error' }, 500));
    await restoreSession();
    expect(get(user)).toEqual(account);
  });

  it('inicia sesión y cierra la sesión conservando u descartando offline', async () => {
    await signIn(session);
    expect(get(user)).toEqual(account);
    expect(get(sessionReady)).toBe(true);
    vi.mocked(fetch).mockResolvedValue(new Response(null, { status: 204 }));
    await expect(signOut()).resolves.toBe(false);
    expect(get(user)).toBeNull();
    expect(getTokenForTest()).toBeNull();

    await signIn(session);
    await expect(signOut({ discardOffline: true })).resolves.toBe(true);
    expect(localStorage.getItem('vxp.offline.queue')).toBeNull();
  });
});

function getTokenForTest(): string | null {
  return sessionStorage.getItem('vxp.session.token');
}
