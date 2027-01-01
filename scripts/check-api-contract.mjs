import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const source = fs.readFileSync(path.join(root, 'crates/vxp-server/src/handlers.rs'), 'utf8');
const document = JSON.parse(fs.readFileSync(path.join(root, 'packages/api/openapi.json'), 'utf8'));
const httpMethods = new Set(['get', 'post', 'put', 'patch', 'delete']);
const internalFallbacks = new Set(['/api', '/api/{*path}', '/healthz/{*path}']);
const publicRoutes = new Set([
  '/healthz',
  '/api/auth/status',
  '/api/auth/setup',
  '/api/auth/login',
  '/api/auth/owner-setup',
  '/api/openapi.json'
]);
const paginatedRoutes = new Set([
  '/api/products',
  '/api/sales',
  '/api/customers',
  '/api/users'
]);
// Estas operaciones POST no reciben un cuerpo JSON en el handler Rust.
const noBodyPostRoutes = new Set(['/api/auth/logout', '/api/backup']);
const roleProtected = new Set([
  'POST /api/products',
  'PUT /api/products/{id}',
  'DELETE /api/products/{id}',
  'POST /api/products/{id}/stock',
  'POST /api/products/{id}/reservations',
  'DELETE /api/reservations/{id}',
  'POST /api/stock/transfers',
  'POST /api/stock/transfers/{id}/complete',
  'POST /api/branches',
  'PUT /api/users/{id}/branches',
  'POST /api/sales',
  'POST /api/sales/{id}/cancel',
  'POST /api/customers',
  'PUT /api/customers/{id}',
  'DELETE /api/customers/{id}',
  'PUT /api/settings',
  'GET /api/audit',
  'GET /api/backup',
  'POST /api/backup',
  'POST /api/backup/restore',
  'GET /api/users',
  'POST /api/users',
  'PUT /api/users/{id}'
]);

/** Extrae rutas y métodos sin depender de una introspección que Axum no ofrece. */
function rustRoutes(input) {
  const inputWithoutTests = input.split('#[cfg(test)]')[0];
  const routes = new Map();
  let cursor = 0;
  while ((cursor = inputWithoutTests.indexOf('.route(', cursor)) !== -1) {
    const start = cursor + '.route('.length;
    const prefix = inputWithoutTests.slice(start).match(/^\s*"([^"]+)"\s*,/);
    if (!prefix) {
      cursor = start;
      continue;
    }
    const route = prefix[1];
    const bodyStart = start + prefix[0].length;
    let index = bodyStart;
    let depth = 1;
    let quoted = false;
    let escaped = false;
    for (; index < inputWithoutTests.length; index += 1) {
      const character = inputWithoutTests[index];
      if (quoted) {
        if (escaped) escaped = false;
        else if (character === '\\') escaped = true;
        else if (character === '"') quoted = false;
        continue;
      }
      if (character === '"') quoted = true;
      else if (character === '(') depth += 1;
      else if (character === ')') {
        depth -= 1;
        if (depth === 0) break;
      }
    }
    const body = inputWithoutTests.slice(bodyStart, index);
    const methods = [...body.matchAll(/\b(get|post|put|patch|delete)\s*\(/g)].map((match) => match[1]);
    if (methods.length && !internalFallbacks.has(route)) {
      routes.set(route, new Set(methods));
    }
    cursor = index + 1;
  }
  return routes;
}

function hasBearer(security) {
  return Array.isArray(security) && security.some((entry) =>
    entry && typeof entry === 'object' && Array.isArray(entry.bearerAuth)
  );
}

function validateOperation(route, method, operation, errors) {
  const label = `${method.toUpperCase()} ${route}`;
  if (!operation || typeof operation !== 'object') {
    errors.push(`${label}: operación no válida`);
    return;
  }
  const responses = operation.responses;
  if (!responses || typeof responses !== 'object' || Object.keys(responses).length === 0) {
    errors.push(`${label}: falta responses`);
  } else {
    for (const status of Object.keys(responses)) {
      if (!/^(?:[1-5]\d\d|default)$/.test(status)) errors.push(`${label}: respuesta ${status} no válida`);
      if (status.startsWith('2') && status !== '204') {
        const content = responses[status]?.content;
        if (!content || typeof content !== 'object' || Object.keys(content).length === 0) {
          errors.push(`${label}: respuesta ${status} sin contenido documentado`);
        } else {
          for (const [mediaType, media] of Object.entries(content)) {
            if (!media?.schema) errors.push(`${label}: respuesta ${status} (${mediaType}) sin esquema`);
          }
        }
      }
    }
    if (!Object.keys(responses).some((status) => status.startsWith('2'))) {
      errors.push(`${label}: no documenta una respuesta de éxito`);
    }
  }
  const isPublic = publicRoutes.has(route);
  if (!isPublic && !hasBearer(operation.security)) {
    errors.push(`${label}: falta security bearerAuth`);
  }
  if (isPublic && hasBearer(operation.security)) {
    errors.push(`${label}: la ruta pública no debe exigir Bearer`);
  }
  if (!isPublic && responses && !responses['401']) {
    errors.push(`${label}: falta respuesta 401`);
  }
  if (roleProtected.has(label) && responses && !responses['403']) {
    errors.push(`${label}: falta respuesta 403 para el rol requerido`);
  }
  const hasRequestBody = ['post', 'put', 'patch'].includes(method)
    && !(method === 'post' && noBodyPostRoutes.has(route));
  if (hasRequestBody) {
    const schema = operation.requestBody?.content?.['application/json']?.schema;
    if (!schema) errors.push(`${label}: requestBody sin esquema JSON`);
    if (responses && !responses['400']) errors.push(`${label}: falta respuesta 400`);
  }
  if (method === 'get' && paginatedRoutes.has(route)) {
    const parameters = Array.isArray(operation.parameters) ? operation.parameters : [];
    for (const name of ['limit', 'offset']) {
      const parameter = parameters.find((entry) => entry?.name === name && entry?.in === 'query');
      if (!parameter || parameter.schema?.type !== 'integer') {
        errors.push(`${label}: falta parámetro entero ${name}`);
      }
    }
    const headers = responses?.['200']?.headers ?? {};
    for (const name of ['X-Total-Count', 'X-Limit', 'X-Offset']) {
      if (!headers[name]?.schema) errors.push(`${label}: falta cabecera ${name}`);
    }
  }
}

function resolveReference(documentValue, reference) {
  if (!reference.startsWith('#/')) return false;
  let current = documentValue;
  for (const part of reference.slice(2).split('/')) {
    const key = part.replaceAll('~1', '/').replaceAll('~0', '~');
    if (current === null || typeof current !== 'object' || !(key in current)) return false;
    current = current[key];
  }
  return current !== undefined;
}

function validateReferences(value, documentValue, errors, location = '$') {
  if (Array.isArray(value)) {
    value.forEach((entry, index) => validateReferences(entry, documentValue, errors, `${location}[${index}]`));
    return;
  }
  if (!value || typeof value !== 'object') return;
  if (typeof value.$ref === 'string' && !resolveReference(documentValue, value.$ref)) {
    errors.push(`${location}: referencia rota ${value.$ref}`);
  }
  for (const [key, entry] of Object.entries(value)) {
    validateReferences(entry, documentValue, errors, `${location}.${key}`);
  }
}

function validateSemanticContract(documentValue, errors) {
  const schemas = documentValue.components?.schemas ?? {};
  const checkRequired = (name, expected) => {
    const schema = schemas[name];
    if (!schema || !Array.isArray(schema.required)) {
      errors.push(`schema ${name}: falta la lista required`);
      return;
    }
    const actual = new Set(schema.required);
    for (const field of expected) {
      if (!actual.has(field)) errors.push(`schema ${name}: falta required.${field}`);
    }
    for (const field of actual) {
      if (!expected.includes(field)) errors.push(`schema ${name}: required.${field} no corresponde al DTO`);
    }
  };

  // Serde default afecta a la deserialización, no a la serialización: las
  // instantáneas Backup/Sync completas conservan todos sus campos.
  checkRequired('AuthStatus', ['needs_setup', 'needs_owner_setup']);
  checkRequired('OwnerSetupInput', [
    'admin_username', 'admin_password', 'username', 'password'
  ]);
  for (const field of ['password', 'password_confirmation']) {
    if (schemas.OwnerSetupInput?.properties?.[field]?.pattern !== '^[0-9]{6}$') {
      errors.push(`schema OwnerSetupInput.${field}: debe exigir un PIN de 6 dígitos`);
    }
  }
  if (documentValue.paths?.['/api/auth/owner-setup']?.post?.requestBody?.content?.['application/json']?.schema?.$ref !== '#/components/schemas/OwnerSetupInput') {
    errors.push('POST /api/auth/owner-setup: debe documentar OwnerSetupInput');
  }
  checkRequired('SyncChanges', ['products', 'sales', 'server_time_ms']);
  checkRequired('ExtendedSyncChanges', [
    'products', 'sales', 'server_time_ms', 'customers', 'branches', 'reservations',
    'transfers', 'reservation_consumptions', 'sale_details', 'stock_movements',
    'business_records', 'settings', 'tombstones'
  ]);
  for (const [field, reference] of Object.entries({
    stock_movements: '#/components/schemas/StockMovement',
    business_records: '#/components/schemas/BusinessRecord'
  })) {
    if (schemas.ExtendedSyncChanges?.properties?.[field]?.items?.$ref !== reference) {
      errors.push(`schema ExtendedSyncChanges.${field}: referencia incorrecta`);
    }
  }
  checkRequired('Backup', [
    'format_version', 'created_at', 'products', 'sales', 'customers', 'settings',
    'branches', 'stock_movements', 'reservations', 'transfers', 'reservation_consumptions',
    'users', 'audit_events', 'operation_receipts', 'business_records'
  ]);
  checkRequired('BusinessRecordInput', [
    'module', 'id', 'branch_id', 'data', 'revision', 'created_at', 'updated_at'
  ]);
  for (const name of ['BackupV3Input', 'LegacyBackupInput']) {
    const reference = schemas[name]?.properties?.business_records?.items?.$ref;
    if (reference !== '#/components/schemas/BusinessRecordInput') {
      errors.push(`schema ${name}.business_records: debe usar BusinessRecordInput`);
    }
  }
  if (schemas.Backup?.properties?.business_records?.items?.$ref !== '#/components/schemas/BusinessRecord') {
    errors.push('schema Backup.business_records: debe conservar el DTO de respuesta');
  }
  const backupRequired = ['format_version', 'created_at', 'products', 'sales', 'customers', 'settings'];
  checkRequired('BackupV3Input', backupRequired);
  checkRequired('LegacyBackupInput', backupRequired);
  checkRequired('SaleMetadataBackupInput', ['sale_id', 'status', 'revision', 'updated_at']);
  for (const name of ['UserInput', 'UserUpdateInput']) {
    if (schemas[name]?.properties?.password?.pattern !== '^(?:[0-9]{4}|[0-9]{6})$') {
      errors.push(`schema ${name}.password: debe admitir exactamente PIN de 4 o 6 dígitos`);
    }
  }
  if (schemas.UserUpdateInput?.properties?.role?.$ref !== '#/components/schemas/Role') {
    errors.push('schema UserUpdateInput.role: debe conservar los roles legacy existentes');
  }
  const backupInputVariants = schemas.BackupInput?.oneOf?.map((entry) => entry?.$ref);
  if (JSON.stringify(backupInputVariants) !== JSON.stringify([
    '#/components/schemas/BackupV3Input', '#/components/schemas/LegacyBackupInput'
  ])) {
    errors.push('BackupInput: debe ser oneOf de BackupV3Input y LegacyBackupInput');
  }
  for (const [name, versions] of [
    ['Backup', [3]], ['BackupV3Input', [3]], ['LegacyBackupInput', [1, 2]]
  ]) {
    const actual = schemas[name]?.properties?.format_version?.enum;
    if (JSON.stringify(actual) !== JSON.stringify(versions)) {
      errors.push(`schema ${name}.format_version: versiones ${JSON.stringify(versions)} requeridas`);
    }
  }

  const syncSchema = documentValue.paths?.['/api/sync/changes']?.get?.responses?.['200']
    ?.content?.['application/json']?.schema;
  if (syncSchema?.$ref !== '#/components/schemas/ExtendedSyncChanges') {
    errors.push('GET /api/sync/changes: debe documentar ExtendedSyncChanges');
  }
  const backupSchema = documentValue.paths?.['/api/backup']?.get?.responses?.['200']
    ?.content?.['application/json']?.schema;
  if (backupSchema?.$ref !== '#/components/schemas/Backup') {
    errors.push('GET /api/backup: debe documentar Backup');
  }
  const restoreSchema = documentValue.paths?.['/api/backup/restore']?.post?.requestBody
    ?.content?.['application/json']?.schema;
  if (restoreSchema?.$ref !== '#/components/schemas/BackupInput') {
    errors.push('POST /api/backup/restore: debe documentar BackupInput');
  }

  const nullableFields = [
    ['Product', 'codigo_barras'], ['Product', 'category'],
    ['SaleLine', 'product_name'], ['SaleLine', 'product_sku'], ['SaleLine', 'product_codigo_barras'],
    ['SaleMetadata', 'customer_id'], ['SaleMetadata', 'customer_name'], ['SaleMetadata', 'payment_method'],
    ['SaleMetadata', 'notes'], ['SaleMetadata', 'cancelled_at'], ['SaleMetadata', 'cancellation_reason'],
    ['Contact', 'email'], ['Contact', 'phone'], ['StockReservation', 'sale_id'],
    ['StockTransfer', 'completed_at'], ['BackupUser', 'permission_overrides'],
    ['OperationReceipt', 'request_body'], ['OperationReceipt', 'response_body']
  ];
  for (const [name, field] of nullableFields) {
    const property = schemas[name]?.properties?.[field];
    const types = Array.isArray(property?.type) ? property.type : [property?.type];
    if (!types.includes('null') && property?.nullable !== true) {
      errors.push(`schema ${name}.${field}: debe admitir null`);
    }
  }
}

function validateContract(documentValue, routes) {
  const errors = [];
  const paths = documentValue.paths ?? {};
  for (const route of routes.keys()) {
    if (!paths[route]) errors.push(`Ruta Rust sin documentar: ${route}`);
  }
  for (const route of Object.keys(paths)) {
    if (!routes.has(route)) errors.push(`Ruta OpenAPI sin handler Rust: ${route}`);
  }
  for (const [route, expectedMethods] of routes) {
    const pathItem = paths[route];
    if (!pathItem) continue;
    const actualMethods = new Set(Object.keys(pathItem).filter((method) => httpMethods.has(method)));
    for (const method of expectedMethods) {
      if (!actualMethods.has(method)) errors.push(`Falta ${method.toUpperCase()} ${route}`);
    }
    for (const method of actualMethods) {
      if (!expectedMethods.has(method)) errors.push(`Método sobrante ${method.toUpperCase()} ${route}`);
    }
    for (const method of expectedMethods) {
      if (actualMethods.has(method)) validateOperation(route, method, pathItem[method], errors);
    }
  }
  const bearer = documentValue.components?.securitySchemes?.bearerAuth;
  if (!bearer || bearer.type !== 'http' || bearer.scheme !== 'bearer') {
    errors.push('Falta el esquema securitySchemes.bearerAuth HTTP Bearer');
  }
  validateReferences(documentValue, documentValue, errors);
  validateSemanticContract(documentValue, errors);
  const legacyPhysicalFields = new Set([
    'stock_on_hand', 'stock_reserved', 'low_stock_threshold', 'quantity',
    'quantity_delta', 'consumed_quantity', 'delta'
  ]);
  for (const [name, schema] of Object.entries(documentValue.components?.schemas ?? {})) {
    // Los esquemas Legacy* documentan deliberadamente el contrato v1/v2;
    // los DTO actuales no pueden contener esos nombres ambiguos.
    if (name.startsWith('Legacy')) continue;
    for (const field of Object.keys(schema?.properties ?? {})) {
      if (legacyPhysicalFields.has(field)) {
        errors.push(`schema ${name}: campo físico legacy ${field}; usar su equivalente _milesimas`);
      }
    }
  }
  return errors;
}

function selfTest(documentValue, routes) {
  const cases = [
    ['método faltante', (value) => { delete value.paths['/api/products'].get; }],
    ['security faltante', (value) => { delete value.paths['/api/me'].get.security; }],
    ['referencia rota', (value) => {
      value.paths['/api/products'].post.requestBody.content['application/json'].schema.$ref = '#/components/schemas/NoExiste';
    }],
    ['paginación faltante', (value) => {
      value.paths['/api/sales'].get.parameters = value.paths['/api/sales'].get.parameters.filter((entry) => entry.name !== 'limit');
    }],
    ['respuesta sin esquema', (value) => {
      delete value.paths['/api/products'].get.responses['200'].content['application/json'].schema;
    }],
    ['campo físico legacy', (value) => {
      value.components.schemas.Product.properties.stock_on_hand = { type: 'integer' };
    }],
    ['default de metadatos como requerido', (value) => {
      value.components.schemas.SaleMetadataBackupInput.required.push('discount_cents');
    }],
    ['sync básico en el endpoint ampliado', (value) => {
      value.paths['/api/sync/changes'].get.responses['200'].content['application/json'].schema.$ref = '#/components/schemas/SyncChanges';
    }],
    ['sync sin colecciones operativas', (value) => {
      value.components.schemas.ExtendedSyncChanges.required = value.components.schemas.ExtendedSyncChanges.required
        .filter((field) => field !== 'stock_movements' && field !== 'business_records');
    }],
    ['campo extendido requerido en restore legacy', (value) => {
      value.components.schemas.LegacyBackupInput.required.push('branches');
    }],
    ['nullable perdido', (value) => {
      value.components.schemas.Product.properties.codigo_barras.type = 'string';
    }],
    ['backup sin registros operativos', (value) => {
      value.components.schemas.Backup.required = value.components.schemas.Backup.required
        .filter((field) => field !== 'business_records');
    }],
    ['deleted_at obligatorio en backup operativo', (value) => {
      value.components.schemas.BusinessRecordInput.required.push('deleted_at');
    }],
    ['PIN con longitud ambigua', (value) => {
      value.components.schemas.UserInput.properties.password.pattern = '^[0-9]{4,6}$';
    }],
    ['rol legacy retirado de actualización', (value) => {
      value.components.schemas.UserUpdateInput.properties.role.$ref = '#/components/schemas/CanonicalRole';
    }],
    ['estado sin configuración del Jefe', (value) => {
      value.components.schemas.AuthStatus.required = value.components.schemas.AuthStatus.required
        .filter((field) => field !== 'needs_owner_setup');
    }],
    ['confirmación del PIN con longitud ambigua', (value) => {
      value.components.schemas.OwnerSetupInput.properties.password_confirmation.pattern = '^[0-9]{4}$';
    }]
  ];
  for (const [name, mutate] of cases) {
    const copy = structuredClone(documentValue);
    mutate(copy);
    if (validateContract(copy, routes).length === 0) {
      throw new Error(`El self-test no detectó: ${name}`);
    }
  }
  console.log(`OpenAPI self-test OK: ${cases.length} casos detectados.`);
}

const routes = rustRoutes(source);
const errors = validateContract(document, routes);
if (process.argv.includes('--self-test')) {
  if (errors.length) {
    console.error(errors.join('\n'));
    process.exit(1);
  }
  selfTest(document, routes);
} else if (errors.length) {
  console.error('API contract mismatch');
  for (const error of errors) console.error(error);
  process.exit(1);
} else {
  console.log(`API contract OK: ${routes.size} rutas Rust y ${Object.keys(document.paths).length} paths OpenAPI.`);
}
