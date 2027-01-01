import { CAPABILITIES, PERMISSIONS } from './types';
import type { BusinessModule, Capability, Permission, Role, User } from './types';

export type PermissionSubject = Role | User | null | undefined;

const ROLE_CAPABILITIES: Record<Role, Capability[]> = {
  admin: [...CAPABILITIES],
  jefe: [
    'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
    'products_purge', 'stock_write', 'stock_clear', 'sales_write', 'stock_adjust',
    'movements_write', 'movements_purge', 'cash_read', 'cash_write', 'price_history_read',
    'reports_read', 'accounting_read', 'accounting_write', 'fx_manage', 'customers_read',
    'customers_write', 'cost_sheets_read', 'cost_sheets_write', 'users_manage', 'settings_manage',
    'system_health_read', 'audit_read', 'backup_create', 'backup_restore', 'license_manage'
  ],
  supervisor: [
    'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
    'stock_write', 'sales_write', 'stock_adjust', 'movements_write', 'cash_read', 'cash_write',
    'price_history_read', 'reports_read', 'accounting_read', 'fx_manage', 'customers_read',
    'customers_write', 'cost_sheets_read', 'cost_sheets_write', 'system_health_read', 'audit_read'
  ],
  economico: [
    'panel_read', 'inventory_read', 'movements_read', 'cash_read', 'cash_write', 'price_history_read', 'reports_read',
    'accounting_read', 'accounting_write', 'fx_manage', 'customers_read', 'customers_write',
    'cost_sheets_read', 'cost_sheets_write', 'system_health_read', 'audit_read'
  ],
  contador: [
    'panel_read', 'inventory_read', 'movements_read', 'cash_read', 'price_history_read', 'reports_read',
    'accounting_read', 'accounting_write', 'fx_manage', 'cost_sheets_read', 'cost_sheets_write',
    'system_health_read', 'audit_read'
  ],
  auditor: [
    'panel_read', 'inventory_read', 'movements_read', 'cash_read', 'price_history_read',
    'reports_read', 'accounting_read', 'cost_sheets_read', 'system_health_read', 'audit_read'
  ],
  almacenero: [
    'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
    'stock_write', 'sales_write', 'stock_adjust', 'movements_write', 'cash_read',
    'price_history_read', 'customers_read', 'customers_write', 'cost_sheets_read'
  ],
  vendedor: [
    'panel_read', 'inventory_read', 'movements_read', 'sales_write', 'customers_read', 'customers_write'
  ],
  // Proyección de los roles legacy; no se amplían con funciones nuevas al abrir sesión.
  manager: [
    'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
    'sales_write', 'stock_adjust', 'movements_write', 'reports_read', 'customers_read', 'customers_write'
  ],
  operator: [
    'panel_read', 'inventory_read', 'movements_read', 'sales_write', 'reports_read', 'customers_read'
  ],
  reader: [
    'panel_read', 'inventory_read', 'movements_read', 'reports_read', 'customers_read'
  ]
};

const LEGACY_ROLE_PERMISSIONS: Record<Role, Permission[]> = {
  admin: [...PERMISSIONS],
  manager: ['management', 'sales', 'monitoring'],
  operator: ['sales', 'monitoring'],
  reader: ['monitoring'],
  jefe: [], supervisor: [], economico: [], contador: [], auditor: [], almacenero: [], vendedor: []
};

function legacyPermissions(capabilities: Capability[]): Permission[] {
  const permissions = new Set<Permission>();
  if (capabilities.some((capability) => [
    'products_write', 'products_trash', 'products_purge', 'stock_write', 'stock_clear',
    'stock_adjust', 'movements_write', 'movements_purge', 'customers_write', 'cost_sheets_write'
  ].includes(capability))) permissions.add('management');
  if (capabilities.includes('sales_write')) permissions.add('sales');
  if (capabilities.some((capability) => [
    'panel_read', 'inventory_read', 'movements_read', 'cash_read', 'price_history_read',
    'reports_read', 'accounting_read', 'customers_read', 'cost_sheets_read', 'system_health_read',
    'audit_read'
  ].includes(capability))) permissions.add('monitoring');
  return [...permissions];
}

for (const role of ['jefe', 'supervisor', 'economico', 'contador', 'auditor', 'almacenero', 'vendedor'] as const) {
  LEGACY_ROLE_PERMISSIONS[role] = legacyPermissions(ROLE_CAPABILITIES[role]);
}

export function capabilitiesForRole(role: Role): Capability[] {
  return [...(ROLE_CAPABILITIES[role] || [])];
}

export function permissionsForRole(role: Role): Permission[] {
  return [...(LEGACY_ROLE_PERMISSIONS[role] || [])];
}

function validPermissions(value: unknown): value is Permission[] {
  return Array.isArray(value) && value.every((permission) =>
    typeof permission === 'string' && PERMISSIONS.includes(permission as Permission)
  );
}

function validCapabilities(value: unknown): value is Capability[] {
  return Array.isArray(value) && value.every((capability) =>
    typeof capability === 'string' && CAPABILITIES.includes(capability as Capability)
  );
}

function authorizedCapabilities(role: Role, capabilities: Capability[]): Capability[] {
  return role === 'admin' ? capabilities : capabilities.filter((capability) =>
    capability !== 'cash_reopen' && capability !== 'license_delete');
}

function authorizedPermissions(role: Role, permissions: Permission[]): Permission[] {
  return role === 'admin' ? permissions : permissions.filter((permission) => permission !== 'administration');
}

function legacyCapabilities(permissions: Permission[], role: Role): Capability[] {
  const capabilities = new Set<Capability>();
  for (const permission of permissions) {
    const values: Capability[] = permission === 'administration'
      ? ['panel_read', 'users_manage', 'settings_manage', 'audit_read', 'backup_create', 'backup_restore', 'license_manage', 'license_delete']
      : permission === 'management'
        ? ['panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash', 'stock_write', 'stock_adjust', 'movements_write', 'reports_read', 'customers_read', 'customers_write']
        : permission === 'sales'
          ? ['panel_read', 'inventory_read', 'movements_read', 'sales_write', 'customers_read']
          : ['panel_read', 'inventory_read', 'movements_read', 'reports_read', 'customers_read'];
    for (const capability of values) capabilities.add(capability);
  }
  return authorizedCapabilities(role, [...capabilities]);
}

function permissionsOf(subject: PermissionSubject): Permission[] {
  if (!subject) return [];
  if (typeof subject === 'string') return authorizedPermissions(subject, permissionsForRole(subject));
  // Las capacidades granulares son la fuente autoritativa. Si el servidor ya
  // calculó los permisos legacy, conservamos esa proyección explícita: un
  // override ["management"] no debe adquirir "monitoring" sólo porque las
  // capacidades equivalentes también permiten consultas. Los permisos obsoletos
  // se filtran cuando ya no existe evidencia granular correspondiente.
  if (subject.capabilities !== undefined) {
    if (!validCapabilities(subject.capabilities)) return [];
    const effective = authorizedCapabilities(subject.role, [...new Set(subject.capabilities)]);
    const projected = legacyPermissions(effective);
    const stored = subject.permissions as unknown;
    if (stored !== undefined) {
      if (!validPermissions(stored)) return [];
      const administrative = legacyCapabilities(['administration'], 'admin');
      return authorizedPermissions(subject.role, [...new Set(stored)].filter((permission) => {
        if (permission === 'administration') {
          return subject.role === 'admin'
            && administrative.every((capability) => effective.includes(capability));
        }
        return projected.includes(permission);
      }));
    }
    return authorizedPermissions(subject.role, projected);
  }
  const stored = subject.permissions as unknown;
  if (stored !== undefined) {
    // Las sesiones guardadas antes de los overrides no tienen este campo.
    // Un array vacío es explícito y no debe sustituirse por los defaults.
    if (!validPermissions(stored)) return [];
    return authorizedPermissions(subject.role, [...new Set(stored)]);
  }
  if (subject.permissions_overridden === true) return [];
  return authorizedPermissions(subject.role, permissionsForRole(subject.role));
}

export function capabilitiesForSubject(subject: PermissionSubject): Capability[] {
  return capabilitiesOf(subject);
}

function capabilitiesOf(subject: PermissionSubject): Capability[] {
  if (!subject) return [];
  if (typeof subject === 'string') return authorizedCapabilities(subject, capabilitiesForRole(subject));
  if (subject.capabilities !== undefined) {
    return validCapabilities(subject.capabilities)
      ? authorizedCapabilities(subject.role, [...new Set(subject.capabilities)])
      : [];
  }
  const stored = subject.permissions as unknown;
  if (stored !== undefined) return validPermissions(stored) ? legacyCapabilities(stored, subject.role) : [];
  if (subject.permissions_overridden === true) return [];
  return authorizedCapabilities(subject.role, capabilitiesForRole(subject.role));
}

export function hasPermission(subject: PermissionSubject, permission: Permission): boolean {
  return permissionsOf(subject).includes(permission);
}

export function hasCapability(subject: PermissionSubject, capability: Capability): boolean {
  return capabilitiesOf(subject).includes(capability);
}

export function canManageCatalog(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'products_write');
}

export function canManageInventory(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'stock_write') || hasCapability(subject, 'stock_adjust');
}

export function canManageSales(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'sales_write');
}

export function canManageCustomers(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'customers_write');
}

export function canEditMovements(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'movements_write');
}

export function canTrashProducts(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'products_trash');
}

export function canPurgeProducts(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'products_purge');
}

export function canMonitor(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'reports_read');
}

export function canManageUsers(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'users_manage');
}

/** Las cuentas Admin son exclusivamente técnicas y las gestiona el desarrollador. */
export function canManageAdmins(subject: PermissionSubject): boolean {
  const role = typeof subject === 'string' ? subject : subject?.role;
  return role === 'admin' && canManageUsers(subject);
}

export function canAssignRole(subject: PermissionSubject, role: Role): boolean {
  return role === 'admin' ? canManageAdmins(subject) : canManageUsers(subject);
}

export function canEditUser(subject: PermissionSubject, target: PermissionSubject): boolean {
  if (!canManageUsers(subject)) return false;
  const targetRole = typeof target === 'string' ? target : target?.role;
  return targetRole !== 'admin' || canManageAdmins(subject);
}

export function canManageSettings(subject: PermissionSubject): boolean {
  return hasCapability(subject, 'settings_manage');
}

function isWithin(path: string, prefix: string): boolean {
  return path === prefix || path.startsWith(`${prefix}/`);
}

export function hasAnyPermission(subject: PermissionSubject): boolean {
  return CAPABILITIES.some((capability) => hasCapability(subject, capability));
}

export function canReadCommercial(subject: PermissionSubject): boolean {
  return [
    'panel_read', 'inventory_read', 'movements_read', 'sales_write', 'cash_read',
    'price_history_read', 'reports_read', 'accounting_read', 'fx_manage', 'customers_read',
    'cost_sheets_read', 'system_health_read', 'audit_read'
  ].some((capability) => hasCapability(subject, capability as Capability));
}

const BUSINESS_READ_CAPABILITIES: Record<BusinessModule, Capability> = {
  cuadre: 'cash_read', contabilidad: 'accounting_read', monedas: 'fx_manage',
  precios: 'price_history_read', 'fichas-costo': 'cost_sheets_read', fiados: 'customers_read',
  licencia: 'license_manage', impresiones: 'audit_read'
};
const BUSINESS_WRITE_CAPABILITIES: Record<BusinessModule, Capability> = {
  cuadre: 'cash_write', contabilidad: 'accounting_write', monedas: 'fx_manage',
  precios: 'products_write', 'fichas-costo': 'cost_sheets_write', fiados: 'customers_write',
  licencia: 'license_manage', impresiones: 'audit_read'
};

export function canAccessBusinessModule(subject: PermissionSubject, module: BusinessModule): boolean {
  return hasCapability(subject, BUSINESS_READ_CAPABILITIES[module]);
}

export function canWriteBusinessModule(subject: PermissionSubject, module: BusinessModule): boolean {
  return canAccessBusinessModule(subject, module)
    && hasCapability(subject, BUSINESS_WRITE_CAPABILITIES[module]);
}

export function canPurgeBusinessModule(subject: PermissionSubject, module: BusinessModule): boolean {
  return hasCapability(subject, module === 'licencia' ? 'license_delete' : 'settings_manage');
}

export function isDeveloperOnlyCapability(capability: Capability): boolean {
  return capability === 'cash_reopen' || capability === 'license_delete';
}

/** Protege rutas y enlaces con las mismas capacidades que validan las APIs. */
export function canAccessPath(path: string, subject: PermissionSubject, _desktop = false): boolean {
  if (!subject) return false;
  if (isWithin(path, '/usuarios')) return canManageUsers(subject);
  if (isWithin(path, '/auditoria')) return hasCapability(subject, 'audit_read');
  if (isWithin(path, '/ajustes')) return canManageSettings(subject);
  if (isWithin(path, '/cuadre')) return hasCapability(subject, 'cash_read');
  if (isWithin(path, '/contabilidad')) return hasCapability(subject, 'accounting_read');
  if (isWithin(path, '/monedas')) return hasCapability(subject, 'fx_manage');
  if (isWithin(path, '/precios')) return hasCapability(subject, 'price_history_read');
  if (isWithin(path, '/fichas-costo')) return hasCapability(subject, 'cost_sheets_read');
  if (isWithin(path, '/fiados')) return hasCapability(subject, 'customers_read');
  if (isWithin(path, '/impresiones')) return hasCapability(subject, 'audit_read');
  if (isWithin(path, '/operaciones')) {
    return (['cuadre', 'contabilidad', 'monedas', 'precios', 'fichas-costo', 'fiados', 'licencia', 'impresiones'] as BusinessModule[])
      .some((module) => canAccessBusinessModule(subject, module));
  }
  if (isWithin(path, '/papelera')) {
    return ['products_trash', 'products_purge', 'movements_write', 'movements_purge', 'settings_manage', 'license_delete']
      .some((capability) => hasCapability(subject, capability as Capability));
  }
  if (isWithin(path, '/licencia')) return hasCapability(subject, 'license_manage') || hasCapability(subject, 'license_delete');
  if (isWithin(path, '/sistema')) {
    return ['system_health_read', 'audit_read', 'backup_create', 'backup_restore', 'settings_manage']
      .some((capability) => hasCapability(subject, capability as Capability));
  }
  if (path === '/' || path === '') return hasAnyPermission(subject);
  if (isWithin(path, '/ventas')) {
    return hasCapability(subject, 'sales_write') || hasCapability(subject, 'movements_read');
  }
  if (isWithin(path, '/reportes')) return canMonitor(subject);
  if (['/inventario', '/productos'].some((prefix) => isWithin(path, prefix))) {
    return hasCapability(subject, 'inventory_read');
  }
  if (isWithin(path, '/clientes')) return hasCapability(subject, 'customers_read');
  return canReadCommercial(subject);
}

export function roleLabel(role: Role): string {
  return ({
    admin: 'Administrador', jefe: 'Jefe', supervisor: 'Supervisor', economico: 'Económico',
    contador: 'Contador', auditor: 'Auditor', almacenero: 'Almacenero', vendedor: 'Vendedor',
    manager: 'Gerente', operator: 'Operador', reader: 'Lector'
  })[role];
}

export function permissionLabel(permission: Permission): string {
  return ({
    administration: 'Administración', management: 'Gestión', sales: 'Ventas', monitoring: 'Monitoreo'
  })[permission];
}

export const CAPABILITY_LABELS: Record<Capability, string> = {
  panel_read: 'Panel y consulta general', inventory_read: 'Ver almacenes y existencias',
  movements_read: 'Ver movimientos', products_write: 'Crear y editar productos',
  products_trash: 'Enviar productos a la papelera', products_purge: 'Papelera: borrado definitivo',
  stock_write: 'Editar almacenes, trasladar e importar', stock_clear: 'Limpiar un almacén o entidad',
  sales_write: 'Vender y registrar movimientos', stock_adjust: 'Registrar entradas y salidas manuales',
  movements_write: 'Editar movimientos y enviarlos a la papelera',
  movements_purge: 'Movimientos: borrado definitivo', cash_read: 'Cuadre diario (consulta)',
  cash_write: 'Editar y cerrar el cuadre', cash_reopen: 'Reabrir un día cerrado',
  price_history_read: 'Historial de precios', reports_read: 'Informes, comprobación y finanzas',
  accounting_read: 'Contabilidad NCIF/NIIF (consulta)', accounting_write: 'Contabilidad NCIF/NIIF y asientos',
  fx_manage: 'Tasas de cambio (Monedas)', customers_read: 'Clientes y fiados (consulta)',
  customers_write: 'Clientes y fiados (gestión)', cost_sheets_read: 'Fichas de costo e IPV (consulta)',
  cost_sheets_write: 'Fichas de costo e IPV (gestión)', users_manage: 'Usuarios',
  settings_manage: 'Ajustes del negocio y datos legales', system_health_read: 'Salud del sistema (métricas)',
  audit_read: 'Auditoría, seguridad e impresiones', backup_create: 'Copias de seguridad (crear)',
  backup_restore: 'Restaurar, descargar y restablecer datos', license_manage: 'Licencia de uso (ver y generar)',
  license_delete: 'Licencia: eliminar'
};

export function pinLengthForRole(role: Role): number {
  return role === 'admin' || role === 'jefe' ? 6 : 4;
}

export function validPinForRole(role: Role, value: string): boolean {
  return new RegExp(`^\\d{${pinLengthForRole(role)}}$`).test(value);
}
