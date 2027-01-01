import { beforeEach, describe, expect, it } from 'vitest';
import { getStoredUser } from './api';
import { canAccessPath, canManageCatalog, canManageSales, canManageUsers, canMonitor, capabilitiesForSubject, hasPermission } from './authz';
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

  it('no proyecta el umbrella ni capacidades técnicas a roles no Admin', () => {
    const jefe = userWith(['administration'], 'jefe');
    expect(hasPermission(jefe, 'administration')).toBe(false);
    expect(capabilitiesForSubject(jefe)).toEqual([
      'panel_read', 'users_manage', 'settings_manage', 'audit_read',
      'backup_create', 'backup_restore', 'license_manage'
    ]);
    expect(capabilitiesForSubject(jefe)).not.toContain('license_delete');
    expect(capabilitiesForSubject(jefe)).not.toContain('cash_reopen');

    const granular: User = { ...jefe, capabilities: ['license_delete', 'cash_reopen', 'sales_write'] };
    expect(capabilitiesForSubject(granular)).toEqual(['sales_write']);

    const admin = userWith(['administration'], 'admin');
    expect(hasPermission(admin, 'administration')).toBe(true);
    expect(capabilitiesForSubject(admin)).toContain('license_delete');

    // La respuesta actual del servidor incluye ambas proyecciones. Web no debe
    // perder el umbrella Admin al recalcular los permisos legacy.
    const adminWithCapabilities: User = {
      ...admin,
      capabilities: capabilitiesForSubject(admin)
    };
    expect(hasPermission(adminWithCapabilities, 'administration')).toBe(true);
    const jefeWithCapabilities: User = { ...jefe, capabilities: capabilitiesForSubject(jefe) };
    expect(hasPermission(jefeWithCapabilities, 'administration')).toBe(false);
  });

  it('conserva la proyección legacy explícita sin inventar permisos adicionales', () => {
    const management = userWith(['management'], 'manager');
    management.capabilities = capabilitiesForSubject(management);
    expect(hasPermission(management, 'management')).toBe(true);
    expect(hasPermission(management, 'monitoring')).toBe(false);

    const sales = userWith(['sales'], 'operator');
    sales.capabilities = capabilitiesForSubject(sales);
    expect(hasPermission(sales, 'sales')).toBe(true);
    expect(hasPermission(sales, 'monitoring')).toBe(false);

    // Una caché con permisos obsoletos no reactiva acceso sin capacidades.
    expect(hasPermission({ ...management, capabilities: [] }, 'management')).toBe(false);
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
