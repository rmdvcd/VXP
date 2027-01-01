// Authorization model for the in-memory development API.
// Production authorization lives in vxp-server; keep this matrix in sync with
// apps/web/src/lib/authz.ts and crates/vxp-contracts/src/lib.rs.

export const CAPABILITIES = [
  'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
  'products_purge', 'stock_write', 'stock_clear', 'sales_write', 'stock_adjust',
  'movements_write', 'movements_purge', 'cash_read', 'cash_write', 'cash_reopen',
  'price_history_read', 'reports_read', 'accounting_read', 'accounting_write', 'fx_manage',
  'customers_read', 'customers_write', 'cost_sheets_read', 'cost_sheets_write', 'users_manage',
  'settings_manage', 'system_health_read', 'audit_read', 'backup_create', 'backup_restore',
  'license_manage', 'license_delete'
];
export const PERMISSIONS = ['administration', 'management', 'sales', 'monitoring'];

export const ROLE_CAPABILITIES = {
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
    'panel_read', 'inventory_read', 'movements_read', 'cash_read', 'cash_write', 'price_history_read',
    'reports_read', 'accounting_read', 'accounting_write', 'fx_manage', 'customers_read',
    'customers_write', 'cost_sheets_read', 'cost_sheets_write', 'system_health_read', 'audit_read'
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

const PERMISSION_CAPABILITIES = {
  administration: [
    'panel_read', 'users_manage', 'settings_manage', 'audit_read', 'backup_create',
    'backup_restore', 'license_manage', 'license_delete'
  ],
  management: [
    'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
    'stock_write', 'stock_adjust', 'movements_write', 'reports_read', 'customers_read',
    'customers_write'
  ],
  sales: ['panel_read', 'inventory_read', 'movements_read', 'sales_write', 'customers_read'],
  monitoring: ['panel_read', 'inventory_read', 'movements_read', 'reports_read', 'customers_read']
};

const CAPABILITY_SET = new Set(CAPABILITIES);
const PERMISSION_SET = new Set(PERMISSIONS);
const RESERVED = new Set(['cash_reopen', 'license_delete']);

function inputError(message, status = 400) {
  return Object.assign(new Error(message), { status });
}

function canonicalValues(values, allowed, label) {
  if (!Array.isArray(values) || values.some((value) => typeof value !== 'string')) {
    throw inputError(`${label} debe ser una lista de códigos`);
  }
  const result = new Set();
  for (const value of values) {
    const normalized = value.trim().toLowerCase();
    if (!allowed.has(normalized)) throw inputError(`${label} contiene un código no válido: ${value}`);
    result.add(normalized);
  }
  return [...result];
}

export function parsePermissions(values) {
  return canonicalValues(values, PERMISSION_SET, 'permissions');
}

export function parseCapabilities(values) {
  return canonicalValues(values, CAPABILITY_SET, 'capabilities');
}

function parseMixed(values) {
  if (!Array.isArray(values) || values.some((value) => typeof value !== 'string')) {
    throw inputError('El override debe ser una lista de códigos');
  }
  const result = [];
  for (const value of values) {
    const normalized = value.trim().toLowerCase();
    if (!CAPABILITY_SET.has(normalized) && !PERMISSION_SET.has(normalized)) {
      throw inputError(`Permiso de usuario desconocido: ${value}`);
    }
    result.push(normalized);
  }
  return result;
}

export function readOverrides(user) {
  const raw = user?.permissionOverrides;
  if (raw === undefined || raw === null) return null;
  let values = raw;
  if (typeof raw === 'string') {
    try { values = JSON.parse(raw); } catch { throw inputError('Los permisos del usuario no son válidos'); }
  }
  return parseMixed(values);
}

function legacyPermissions(capabilities) {
  const result = new Set();
  if (capabilities.some((capability) => [
    'products_write', 'products_trash', 'products_purge', 'stock_write', 'stock_clear',
    'stock_adjust', 'movements_write', 'movements_purge', 'customers_write', 'cost_sheets_write'
  ].includes(capability))) result.add('management');
  if (capabilities.includes('sales_write')) result.add('sales');
  if (capabilities.some((capability) => [
    'panel_read', 'inventory_read', 'movements_read', 'cash_read', 'price_history_read',
    'reports_read', 'accounting_read', 'customers_read', 'cost_sheets_read', 'system_health_read',
    'audit_read'
  ].includes(capability))) result.add('monitoring');
  return result;
}

export function effectiveCapabilities(user, role = user.role) {
  const overrides = readOverrides(user);
  const values = new Set(overrides === null ? (ROLE_CAPABILITIES[role] || []) : []);
  if (overrides !== null) {
    for (const value of overrides) {
      if (CAPABILITY_SET.has(value)) values.add(value);
      else for (const capability of PERMISSION_CAPABILITIES[value]) values.add(capability);
    }
  }
  if (role !== 'admin') for (const capability of RESERVED) values.delete(capability);
  return CAPABILITIES.filter((capability) => values.has(capability));
}

export function effectivePermissions(user, role = user.role) {
  const overrides = readOverrides(user);
  if (overrides === null) {
    if (role === 'admin') return [...PERMISSIONS];
    if (role === 'manager') return ['management', 'sales', 'monitoring'];
    if (role === 'operator') return ['sales', 'monitoring'];
    if (role === 'reader') return ['monitoring'];
    return PERMISSIONS.filter((permission) => legacyPermissions(ROLE_CAPABILITIES[role] || []).has(permission));
  }
  const direct = new Set();
  const granular = new Set();
  for (const value of overrides) {
    if (PERMISSION_SET.has(value)) direct.add(value);
    else granular.add(value);
  }
  for (const permission of legacyPermissions([...granular])) direct.add(permission);
  if (role !== 'admin') direct.delete('administration');
  return PERMISSIONS.filter((permission) => direct.has(permission));
}

export function hasCapability(user, capability) {
  try { return effectiveCapabilities(user).includes(capability); } catch { return false; }
}

export function authorizationFor(user) {
  const overridden = readOverrides(user) !== null;
  return {
    permissions: effectivePermissions(user),
    capabilities: effectiveCapabilities(user),
    permissions_overridden: overridden
  };
}

export function assertOverrideDelegation(actorRole, values) {
  const normalized = parseMixed(values);
  if (actorRole === 'admin') return normalized;
  for (const value of normalized) {
    if (CAPABILITY_SET.has(value) && RESERVED.has(value)) {
      throw inputError('Sólo Admin puede delegar cash_reopen o license_delete', 403);
    }
  }
  return normalized;
}

export function assertCapabilityDelegation(actor, capabilities) {
  if (actor.role === 'admin') return;
  const actorCapabilities = new Set(effectiveCapabilities(actor));
  for (const capability of capabilities) {
    if (!CAPABILITY_SET.has(capability) || RESERVED.has(capability) || !actorCapabilities.has(capability)) {
      throw inputError(`El actor no puede delegar la capacidad ${capability}`, 403);
    }
  }
}

export function normalizeOverrideForStorage(values, preserveExplicitReserved = false) {
  const normalized = new Set();
  for (const value of parseMixed(values)) {
    if (CAPABILITY_SET.has(value)) {
      if (preserveExplicitReserved || !RESERVED.has(value)) normalized.add(value);
    } else if (value === 'administration') {
      for (const capability of PERMISSION_CAPABILITIES.administration) {
        if (preserveExplicitReserved || !RESERVED.has(capability)) normalized.add(capability);
      }
    } else {
      normalized.add(value);
    }
  }
  return [...normalized].sort();
}
