import { beforeEach, describe, expect, it } from 'vitest';
import { getStoredUser } from './api';
import { canAccessPath, canManageCatalog, canManageSales, canManageUsers, canMonitor } from './authz';
import type { User } from './types';

function userWith(permissions: User['permissions'], role: User['role'] = 'admin'): User {
  return {
    id: 'user-1',
    username: 'usuario',
    role,
    active: true,
    permissions,
    permissions_overridden: true
  };
}

describe('permisos granulares', () => {
  beforeEach(() => {
    sessionStorage.clear();
    localStorage.clear();
  });

  it('respeta una lista vacía aunque el rol heredado sea administrador', () => {
    const user = userWith([]);
    expect(canManageUsers(user)).toBe(false);
    expect(canManageCatalog(user)).toBe(false);
    expect(canManageSales(user)).toBe(false);
    expect(canMonitor(user)).toBe(false);
    expect(canAccessPath('/usuarios', user)).toBe(false);
    expect(canAccessPath('/', user)).toBe(false);
  });

  it('separa Ventas, Gestión y Monitoreo en PWA y Desktop', () => {
    const sales = userWith(['sales'], 'operator');
    expect(canAccessPath('/ventas', sales)).toBe(true);
    expect(canAccessPath('/reportes', sales)).toBe(false);
    expect(canAccessPath('/productos', sales)).toBe(true);
    expect(canAccessPath('/ventas', sales, true)).toBe(false);
    expect(canAccessPath('/productos', sales, true)).toBe(false);
    expect(canAccessPath('/', sales, true)).toBe(false);

    const monitoring = userWith(['monitoring'], 'reader');
    expect(canAccessPath('/reportes', monitoring, true)).toBe(true);
    expect(canAccessPath('/productos', monitoring, true)).toBe(false);
    expect(canAccessPath('/', monitoring, true)).toBe(true);
  });

  it('descarta una sesión con permisos malformed y conserva un override vacío válido', () => {
    const base = { id: 'user-1', username: 'usuario', role: 'admin', active: true };
    sessionStorage.setItem('vxp.session.user', JSON.stringify({ ...base, permissions: 'sales' }));
    expect(getStoredUser()).toBeNull();

    sessionStorage.setItem('vxp.session.user', JSON.stringify({ ...base, permissions: ['unknown'] }));
    expect(getStoredUser()).toBeNull();

    sessionStorage.setItem('vxp.session.user', JSON.stringify({ ...base, permissions: [], permissions_overridden: true }));
    expect(getStoredUser()?.permissions).toEqual([]);
    expect(getStoredUser()?.permissions_overridden).toBe(true);
  });
});
