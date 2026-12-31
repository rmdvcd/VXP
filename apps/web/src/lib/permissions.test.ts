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

  it('aplica los mismos permisos comerciales y administrativos en PWA y Desktop', () => {
    const sales = userWith(['sales'], 'operator');
    const management = userWith(['management'], 'manager');
    const monitoring = userWith(['monitoring'], 'reader');
    const administrator = userWith(['administration'], 'admin');

    for (const desktop of [false, true]) {
      expect(canAccessPath('/ventas', sales, desktop)).toBe(true);
      expect(canAccessPath('/reportes', sales, desktop)).toBe(false);
      expect(canAccessPath('/productos', sales, desktop)).toBe(true);
      expect(canAccessPath('/', sales, desktop)).toBe(true);

      expect(canAccessPath('/ventas', management, desktop)).toBe(true);
      expect(canAccessPath('/reportes', monitoring, desktop)).toBe(true);
      expect(canAccessPath('/ventas', monitoring, desktop)).toBe(true);
      expect(canAccessPath('/usuarios', administrator, desktop)).toBe(true);
      expect(canAccessPath('/ventas', administrator, desktop)).toBe(false);
    }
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
