import { describe, expect, it } from 'vitest';
import { canAssignRole, canEditUser, canManageAdmins, canManageUsers, capabilitiesForRole, isDeveloperOnlyCapability, pinLengthForRole, validPinForRole } from './authz.ts';
import { CANONICAL_ROLES } from './types.ts';
import type { Capability, CanonicalRole, Role, User } from './types.ts';

const all: CanonicalRole[] = [...CANONICAL_ROLES];
const rows: [Capability, CanonicalRole[]][] = [
  ['panel_read', all],
  ['inventory_read', all],
  ['movements_read', all],
  ['products_write', ['admin', 'jefe', 'supervisor', 'almacenero']],
  ['products_trash', ['admin', 'jefe', 'supervisor', 'almacenero']],
  ['products_purge', ['admin', 'jefe']],
  ['stock_write', ['admin', 'jefe', 'supervisor', 'almacenero']],
  ['stock_clear', ['admin', 'jefe']],
  ['sales_write', ['admin', 'jefe', 'supervisor', 'almacenero', 'vendedor']],
  ['stock_adjust', ['admin', 'jefe', 'supervisor', 'almacenero']],
  ['movements_write', ['admin', 'jefe', 'supervisor', 'almacenero']],
  ['movements_purge', ['admin', 'jefe']],
  ['cash_read', ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor', 'almacenero']],
  ['cash_write', ['admin', 'jefe', 'supervisor', 'economico']],
  ['cash_reopen', ['admin']],
  ['price_history_read', ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor', 'almacenero']],
  ['reports_read', ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor']],
  ['accounting_read', ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor']],
  ['accounting_write', ['admin', 'jefe', 'economico', 'contador']],
  ['fx_manage', ['admin', 'jefe', 'supervisor', 'economico', 'contador']],
  ['customers_read', ['admin', 'jefe', 'supervisor', 'economico', 'almacenero', 'vendedor']],
  ['customers_write', ['admin', 'jefe', 'supervisor', 'economico', 'almacenero', 'vendedor']],
  ['cost_sheets_read', ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor', 'almacenero']],
  ['cost_sheets_write', ['admin', 'jefe', 'supervisor', 'economico', 'contador']],
  ['users_manage', ['admin', 'jefe']],
  ['settings_manage', ['admin', 'jefe']],
  ['system_health_read', ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor']],
  ['audit_read', ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor']],
  ['backup_create', ['admin', 'jefe']],
  ['backup_restore', ['admin', 'jefe']],
  ['license_manage', ['admin', 'jefe']],
  ['license_delete', ['admin']]
];

describe('matriz de roles de la imagen', () => {
  it('concede exactamente las capacidades de cada rol', () => {
    for (const role of CANONICAL_ROLES) {
      const expected = rows.filter(([, roles]) => roles.includes(role)).map(([capability]) => capability);
      expect(new Set(capabilitiesForRole(role)), role).toEqual(new Set(expected));
    }
  });

  it('reserva las cuentas Admin y las capacidades técnicas al desarrollador', () => {
    const admin: User = { id: 'admin-1', username: 'admin', role: 'admin', active: true, capabilities: capabilitiesForRole('admin') };
    const jefe: User = { id: 'jefe-1', username: 'jefe', role: 'jefe', active: true, capabilities: capabilitiesForRole('jefe') };
    expect(canAssignRole(jefe, 'admin')).toBe(false);
    expect(canAssignRole(jefe, 'vendedor')).toBe(true);
    expect(canAssignRole(admin, 'admin')).toBe(true);
    expect(canEditUser(jefe, admin)).toBe(false);
    expect(canEditUser(admin, admin)).toBe(true);
    expect(canManageUsers(jefe)).toBe(true);
    expect(canManageAdmins(jefe)).toBe(false);
    expect(canManageAdmins(admin)).toBe(true);
    expect(canManageAdmins({ ...admin, capabilities: ['users_manage'] as Capability[] })).toBe(true);
    expect(canManageAdmins({ ...jefe, capabilities: ['users_manage'] as Capability[] })).toBe(false);
    expect(canManageAdmins({ ...admin, capabilities: [] })).toBe(false);
    expect(isDeveloperOnlyCapability('cash_reopen')).toBe(true);
    expect(isDeveloperOnlyCapability('license_delete')).toBe(true);
    expect(isDeveloperOnlyCapability('sales_write')).toBe(false);
  });

  it('aplica PIN de seis dígitos sólo a Administrador y Jefe', () => {
    const roles: Role[] = [...CANONICAL_ROLES, 'manager', 'operator', 'reader'];
    for (const role of roles) {
      const digits = role === 'admin' || role === 'jefe' ? 6 : 4;
      expect(pinLengthForRole(role)).toBe(digits);
      expect(validPinForRole(role, '1'.repeat(digits))).toBe(true);
      expect(validPinForRole(role, '1'.repeat(digits === 6 ? 4 : 6))).toBe(false);
      expect(validPinForRole(role, `${'1'.repeat(digits)}a`)).toBe(false);
    }
  });
});
