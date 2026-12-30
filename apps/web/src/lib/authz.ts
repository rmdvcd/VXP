import { PERMISSIONS } from './types';
import type { Permission, Role, User } from './types';

export type PermissionSubject = Role | User | null | undefined;

const ROLE_PERMISSIONS: Record<Role, Permission[]> = {
  admin: ['administration', 'management', 'sales', 'monitoring'],
  manager: ['management', 'sales', 'monitoring'],
  operator: ['sales', 'monitoring'],
  reader: ['monitoring']
};

export function permissionsForRole(role: Role): Permission[] {
  return [...(ROLE_PERMISSIONS[role] || [])];
}

function permissionsOf(subject: PermissionSubject): Permission[] {
  if (!subject) return [];
  if (typeof subject === 'string') return permissionsForRole(subject);
  // Las sesiones guardadas antes de los overrides no tienen este campo.
  // Un array vacío es explícito y no debe sustituirse por los defaults.
  const stored = subject.permissions as unknown;
  if (stored === undefined) return permissionsForRole(subject.role);
  if (!Array.isArray(stored) || stored.some((permission) =>
    typeof permission !== 'string' || !PERMISSIONS.includes(permission as Permission)
  )) return [];
  return [...new Set(stored as Permission[])];
}

export function hasPermission(subject: PermissionSubject, permission: Permission): boolean {
  return permissionsOf(subject).includes(permission);
}

export function canManageCatalog(subject: PermissionSubject): boolean {
  return hasPermission(subject, 'management');
}

export function canManageInventory(subject: PermissionSubject): boolean {
  return hasPermission(subject, 'management');
}

export function canManageSales(subject: PermissionSubject): boolean {
  return hasPermission(subject, 'sales');
}

export function canMonitor(subject: PermissionSubject): boolean {
  return hasPermission(subject, 'monitoring');
}

export function canManageUsers(subject: PermissionSubject): boolean {
  return hasPermission(subject, 'administration');
}

export function canManageSettings(subject: PermissionSubject): boolean {
  return hasPermission(subject, 'administration');
}

function isWithin(path: string, prefix: string): boolean {
  return path === prefix || path.startsWith(`${prefix}/`);
}

export function hasAnyPermission(subject: PermissionSubject): boolean {
  return PERMISSIONS.some((permission) => hasPermission(subject, permission));
}

export function canReadCommercial(subject: PermissionSubject): boolean {
  return canManageCatalog(subject) || canManageSales(subject) || canMonitor(subject);
}

/**
 * Protege también las rutas, no solo los enlaces. Desktop es la superficie de
 * gestión/administrador; la PWA conserva las operaciones comerciales.
 */
export function canAccessPath(
  path: string,
  subject: PermissionSubject,
  desktop = false
): boolean {
  if (!subject) return false;

  if (['/usuarios', '/auditoria', '/ajustes'].some((prefix) => isWithin(path, prefix))) {
    return canManageUsers(subject);
  }

  if (!desktop && (path === '/' || path === '')) {
    // Administración también puede entrar al panel sin cargar datos comerciales.
    return canReadCommercial(subject) || canManageUsers(subject);
  }

  if (desktop) {
    // El POS no forma parte de la navegación de gestión de Desktop.
    if (isWithin(path, '/ventas')) return false;
    if (isWithin(path, '/reportes')) return canMonitor(subject);
    if (['/productos', '/inventario', '/clientes'].some((prefix) => isWithin(path, prefix))) {
      return canManageCatalog(subject);
    }
    return canManageCatalog(subject) || canMonitor(subject) || canManageUsers(subject);
  }

  if (isWithin(path, '/ventas')) return canManageSales(subject);
  if (isWithin(path, '/reportes')) return canMonitor(subject);
  if (['/inventario', '/productos', '/clientes'].some((prefix) => isWithin(path, prefix))) {
    return canReadCommercial(subject);
  }
  // El panel y las rutas desconocidas requieren al menos un módulo operativo.
  return canReadCommercial(subject);
}

export function roleLabel(role: Role): string {
  return ({ admin: 'Administrador', manager: 'Gerente', operator: 'Operador', reader: 'Lector' })[role];
}

export function permissionLabel(permission: Permission): string {
  return ({
    administration: 'Administración',
    management: 'Gestión',
    sales: 'Ventas',
    monitoring: 'Monitoreo'
  })[permission];
}
