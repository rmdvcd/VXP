import type { Role } from './types';

export function canManageCatalog(role: Role | null | undefined): boolean {
  return role === 'admin' || role === 'manager';
}

export function canManageSales(role: Role | null | undefined): boolean {
  return role === 'admin' || role === 'manager' || role === 'operator';
}

export function canManageUsers(role: Role | null | undefined): boolean {
  return role === 'admin';
}

export function canManageSettings(role: Role | null | undefined): boolean {
  return role === 'admin';
}

export function canAccessPath(path: string, role: Role | null | undefined): boolean {
  if (!role) return false;
  if (path.startsWith('/usuarios') || path.startsWith('/auditoria')) return canManageUsers(role);
  return true;
}

export function roleLabel(role: Role): string {
  return ({ admin: 'Administrador', manager: 'Gerente', operator: 'Operador', reader: 'Lector' })[role];
}
