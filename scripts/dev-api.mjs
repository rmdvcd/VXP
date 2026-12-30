import http from 'node:http';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';
import { BACKUP_FORMAT_VERSION, normalizeBackup } from './backup-contract.mjs';

// Development-only in-memory API for UI/E2E preview. Production uses vxp-server.
const port = Number(process.env.PORT || 8787);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const now = () => new Date().toISOString();
const id = (prefix) => `${prefix}-${crypto.randomUUID()}`;
const token = () => crypto.randomBytes(32).toString('base64url');
const hash = (value) => crypto.createHash('sha256').update(value).digest('hex');
const DEFAULT_BRANCH = 'main';

let users = [];
const sessions = new Map();
const operationReceipts = new Map();
let branches = [
  { id: 'main', name: 'Sucursal principal', active: true, created_at: now() },
  { id: 'branch-2', name: 'Sucursal secundaria', active: true, created_at: now() }
];
let products = [
  product('prod-cafe', 'CAFE-001', 'Café molido', 'Bebidas', 1250, 12_000, 3_000),
  product('prod-te', 'TE-002', 'Té verde', 'Bebidas', 800, 4_000, 3_000),
  product('prod-pan', 'PAN-003', 'Pan integral', 'Alimentos', 450, 18_000, 5_000),
  product('prod-jug', 'JUG-004', 'Jugo de naranja', 'Bebidas', 1600, 2_000, 3_000)
];
let sales = [
  sale('sale-1001', [line('prod-cafe', 2_000, 1250), line('prod-pan', 1_000, 450)]),
  sale('sale-1002', [line('prod-te', 1_000, 800)]),
  sale('sale-1003', [line('prod-pan', 3_000, 450)])
];
let customers = [
  { id: 'customer-demo', branch_id: DEFAULT_BRANCH, name: 'Cliente de demostración', email: 'cliente@example.test', phone: null, active: true, revision: 1, updated_at: now() }
];
let reservations = [];
let transfers = [];
let stockMovements = [];
let reservationConsumptions = [];
let settings = { currency: 'USD', locale: 'es-ES', time_zone: 'UTC', utc_offset_minutes: 0 };
const auditEvents = [];
let saleMetadata = new Map(sales.map((item) => [item.id, {
  sale_id: item.id, status: 'completed', customer_id: null, customer_name: null,
  payment_method: null, notes: null, discount_cents: 0, tax_cents: 0, revision: 1,
  updated_at: item.created_at, cancelled_at: null, cancellation_reason: null
}]));

function product(idValue, sku, name, category, price_cents, stock_on_hand_milesimas, low_stock_threshold_milesimas, branch_id = DEFAULT_BRANCH) {
  return {
    id: idValue, branch_id, sku, codigo_barras: null, name, category, price_cents,
    standard_cost_cents: Math.max(1, Math.round(price_cents * 0.65)),
    stock_on_hand_milesimas, stock_reserved_milesimas: 0, low_stock_threshold_milesimas, active: true,
    revision: 1, updated_at: now()
  };
}
function line(product_id, quantity_milesimas, unit_price_cents) {
  const item = products.find((entry) => entry.id === product_id);
  return {
    id: id('line'), product_id, product_name: item?.name || null, product_sku: item?.sku || null,
    product_codigo_barras: item?.codigo_barras || null,
    quantity_milesimas, unit_price_cents, line_total_cents: subtotalCents(unit_price_cents, quantity_milesimas)
  };
}
function sale(idValue, lines, branch_id = DEFAULT_BRANCH) {
  return {
    id: idValue, branch_id, lines,
    total_cents: lines.reduce((sum, item) => sum + item.line_total_cents, 0),
    revision: 1, created_at: now()
  };
}
function fail(status, message) {
  throw Object.assign(new Error(message), { status });
}
function json(response, status, value, headers = {}) {
  if (status === 204) {
    response.writeHead(status, { 'Access-Control-Allow-Origin': '*' });
    response.end();
    return;
  }
  response.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Expose-Headers': 'X-Total-Count, X-Limit, X-Offset',
    ...headers
  });
  response.end(JSON.stringify(value));
}
function paginatedJson(response, url, value) {
  const requested = url.searchParams.has('limit') || url.searchParams.has('offset');
  const total = value.length;
  let limit = 50;
  let offset = 0;
  if (requested) {
    for (const name of ['limit', 'offset']) {
      const raw = url.searchParams.getAll(name);
      if (raw.length > 1 || (raw.length === 1 && !/^\d+$/.test(raw[0]))) fail(400, `${name} debe ser un entero no negativo`);
      if (raw.length === 1) {
        const parsed = Number(raw[0]);
        if (!Number.isSafeInteger(parsed)) fail(400, `${name} es demasiado grande`);
        if (name === 'limit') limit = Math.min(100, Math.max(1, parsed));
        else offset = parsed;
      }
    }
  }
  const items = requested ? value.slice(offset, offset + limit) : value;
  return json(response, 200, items, {
    'X-Total-Count': String(total),
    ...(requested ? { 'X-Limit': String(limit), 'X-Offset': String(offset) } : {})
  });
}
function jsonDownload(response, value, filename) {
  response.writeHead(200, {
    'Content-Type': 'application/json; charset=utf-8',
    'Content-Disposition': `attachment; filename="${filename}"`,
    'Access-Control-Allow-Origin': '*'
  });
  response.end(JSON.stringify(value));
}
function error(response, status, message) {
  json(response, status, { error: message });
}
async function body(request) {
  if (request.vxpBody !== undefined) return request.vxpBody;
  let value = '';
  for await (const chunk of request) value += chunk;
  if (!value) {
    request.vxpBody = {};
    return request.vxpBody;
  }
  try { request.vxpBody = JSON.parse(value); } catch { fail(400, 'JSON no válido'); }
  return request.vxpBody;
}
function bearerToken(value) {
  const match = /^Bearer ([A-Za-z0-9_-]{1,256})$/i.exec(value || '');
  return match?.[1] || null;
}
function authorized(request) {
  const valueToken = bearerToken(request.headers.authorization);
  if (!valueToken || !sessions.has(valueToken)) return null;
  const session = sessions.get(valueToken);
  return session.user.active === false ? null : session.user;
}
function requireRole(user, roles) {
  if (!user) fail(401, 'No autenticado');
  if (!roles.includes(user.role)) fail(403, 'No tienes permisos para realizar esta acción');
}
function publicUser(user) {
  return {
    id: user.id, username: user.username, role: user.role,
    active: user.active !== false, branch_ids: [...(user.branchIds || [DEFAULT_BRANCH])]
  };
}
function visibleBranches(user) {
  return branches.filter((branch) => branch.active &&
    (user.role === 'admin' || (user.branchIds || []).includes(branch.id)));
}
function activeBranch(request, user) {
  const requested = String(request.headers['x-branch-id'] || '').trim();
  const available = visibleBranches(user);
  const branch = requested || user.branchIds?.[0] || available[0]?.id || DEFAULT_BRANCH;
  const selected = branches.find((item) => item.id === branch && item.active);
  if (!selected || !available.some((item) => item.id === branch)) fail(403, 'Sucursal no autorizada');
  return branch;
}
function audit(actor, action, entityType, entityId) {
  auditEvents.unshift({ id: id('audit'), actor_id: actor.id, action, entity_type: entityType, entity_id: entityId, created_at: now() });
}
function category(value) {
  if (value === undefined || value === null || value === '') return null;
  if (typeof value !== 'string') fail(400, 'Categoría no válida');
  return value.trim() || null;
}
function checkedSum(values) {
  let total = 0;
  for (const value of values) {
    total += value;
    if (!Number.isSafeInteger(total)) fail(400, 'El resumen excede el rango numérico permitido');
  }
  return total;
}

// El API de desarrollo reproduce el redondeo half-up del servidor para que las
// pruebas E2E no oculten diferencias con fracciones de escala 3.
function subtotalCents(unitPriceCents, quantityMilesimas) {
  if (!Number.isSafeInteger(unitPriceCents) || !Number.isSafeInteger(quantityMilesimas)) {
    fail(400, 'El precio o la cantidad no es válida');
  }
  const product = BigInt(unitPriceCents) * BigInt(quantityMilesimas);
  const negative = product < 0n;
  const absolute = negative ? -product : product;
  const rounded = (absolute + 500n) / 1_000n;
  const result = negative ? -rounded : rounded;
  if (result > BigInt(Number.MAX_SAFE_INTEGER) || result < BigInt(Number.MIN_SAFE_INTEGER)) {
    fail(400, 'El subtotal excede el rango numérico permitido');
  }
  return Number(result);
}
function scopedProducts(branch, includeInactive = false) {
  return products.filter((item) => item.branch_id === branch && (includeInactive || item.active !== false));
}
function scopedSales(branch) {
  return sales.filter((item) => item.branch_id === branch);
}
function scopedCustomers(branch, includeInactive = false) {
  return customers.filter((item) => item.branch_id === branch && (includeInactive || item.active !== false));
}
function findProduct(productId, branch, includeInactive = false) {
  const item = products.find((entry) => entry.id === productId);
  if (!item || (!includeInactive && !item.active)) fail(404, 'Producto no encontrado');
  if (item.branch_id !== branch) fail(403, 'Producto de otra sucursal');
  return item;
}
function findSale(saleId, branch) {
  const item = sales.find((entry) => entry.id === saleId);
  if (!item) fail(404, 'Venta no encontrada');
  if (item.branch_id !== branch) fail(403, 'Venta de otra sucursal');
  return item;
}
function summary(branch) {
  const offset = Math.max(-840, Math.min(840, Number(settings.utc_offset_minutes) || 0));
  const localNow = new Date(Date.now() + offset * 60_000);
  const start = Date.UTC(localNow.getUTCFullYear(), localNow.getUTCMonth(), localNow.getUTCDate()) - offset * 60_000;
  const end = start + 86_400_000;
  const today = scopedSales(branch).filter((item) => {
    if (saleMetadata.get(item.id)?.status === 'cancelled') return false;
    const created = Date.parse(item.created_at);
    return created >= start && created < end;
  });
  const active = scopedProducts(branch);
  return {
    products: active.length,
    low_stock: active.filter((item) => item.stock_on_hand_milesimas - item.stock_reserved_milesimas <= item.low_stock_threshold_milesimas).length,
    sales_today: today.length,
    revenue_today_cents: checkedSum(today.map((item) => item.total_cents)),
    inventory_value_cents: checkedSum(active.map((item) => subtotalCents(item.price_cents, item.stock_on_hand_milesimas)))
  };
}
function csvCell(value) {
  const text = String(value ?? '');
  const safe = /^[=+\-@\t\r]/.test(text) ? `'${text}` : text;
  return /[",\n\r]/.test(safe) ? `"${safe.replaceAll('"', '""')}"` : safe;
}
function isIdempotentMutation(method, route) {
  if (method === 'POST' && (
    route === '/api/products' || route === '/api/sales' || route === '/api/customers' ||
    route === '/api/branches' || route === '/api/backup/restore' || route === '/api/stock/transfers' ||
    /\/(?:stock|cancel|reservations|complete)$/.test(route)
  )) return true;
  if (method === 'PUT' && (route === '/api/settings' || /^\/api\/(?:products|customers|users)\/[^/]+$/.test(route) || /\/branches$/.test(route))) return true;
  if (method === 'DELETE' && /^\/api\/(?:products|customers|reservations)\/[^/]+$/.test(route)) return true;
  return false;
}
function touch(item) {
  item.revision += 1;
  item.updated_at = now();
}
function changeStock(item, delta_milesimas) {
  const next = item.stock_on_hand_milesimas + delta_milesimas;
  if (!Number.isSafeInteger(next) || next < 0 || next < item.stock_reserved_milesimas) fail(400, 'Existentes insuficientes');
  item.stock_on_hand_milesimas = next;
  touch(item);
}
function addMovement(item, delta_milesimas, reason) {
  stockMovements.push({
    id: id('movement'), product_id: item.id, branch_id: item.branch_id,
    quantity_delta_milesimas: delta_milesimas, reason, created_at: now()
  });
}
function detailedConsumptionTotal(reservationId) {
  let total = 0;
  for (const consumption of reservationConsumptions) {
    if (consumption.reservation_id !== reservationId) continue;
    if (!Number.isSafeInteger(consumption.quantity_milesimas) || consumption.quantity_milesimas <= 0) {
      fail(409, 'Consumo de reserva inconsistente');
    }
    total += consumption.quantity_milesimas;
    if (!Number.isSafeInteger(total)) fail(409, 'Consumo de reserva inconsistente');
  }
  return total;
}
function normalizeRestoredConsumptions(reservationItems, consumptionItems) {
  const normalized = consumptionItems.map((item) => ({ ...item }));
  for (const reservation of reservationItems) {
    const consumed = reservation.consumed_quantity_milesimas ?? 0;
    let detailedTotal = 0;
    for (const consumption of normalized) {
      if (consumption.reservation_id !== reservation.id) continue;
      if (!Number.isSafeInteger(consumption.quantity_milesimas) || consumption.quantity_milesimas <= 0) {
        fail(400, 'Respaldo con consumo de reserva inconsistente');
      }
      detailedTotal += consumption.quantity_milesimas;
    }
    const legacyQuantity = consumed - detailedTotal;
    if (!Number.isSafeInteger(consumed) || !Number.isSafeInteger(detailedTotal) ||
        !Number.isSafeInteger(legacyQuantity) || legacyQuantity < 0) {
      fail(400, 'Respaldo con consumo de reserva inconsistente');
    }
    if (legacyQuantity > 0 && reservation.sale_id) {
      const existing = normalized.find((item) => item.reservation_id === reservation.id && item.sale_id === reservation.sale_id);
      if (existing) existing.quantity_milesimas += legacyQuantity;
      else normalized.push({ reservation_id: reservation.id, sale_id: reservation.sale_id, quantity_milesimas: legacyQuantity });
    }
  }
  return normalized;
}
function reservationForSale(productId, branch, saleId, quantity_milesimas) {
  let needed = quantity_milesimas;
  const eligible = reservations
    .filter((item) => item.branch_id === branch && item.product_id === productId && item.status === 'active' && item.consumed_quantity_milesimas < item.quantity_milesimas)
    .sort((a, b) => a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id));
  for (const reservation of eligible) {
    if (!needed) break;
    const detailedTotal = detailedConsumptionTotal(reservation.id);
    const legacyRemaining = reservation.consumed_quantity_milesimas - detailedTotal;
    if (!Number.isSafeInteger(legacyRemaining) || legacyRemaining < 0) {
      fail(409, 'Consumo de reserva inconsistente');
    }
    // Si el total agregado todavía contiene consumo legacy, conserva su
    // sale_id. Las ventas nuevas reciben su propia fila detallada y no
    // sustituyen la única referencia que permite revertir esa parte legacy.
    const legacySaleId = legacyRemaining > 0 ? reservation.sale_id : null;
    const take = Math.min(needed, reservation.quantity_milesimas - reservation.consumed_quantity_milesimas);
    reservation.consumed_quantity_milesimas += take;
    reservation.status = reservation.consumed_quantity_milesimas === reservation.quantity_milesimas ? 'consumed' : 'active';
    reservation.sale_id = legacySaleId || (reservation.status === 'consumed' ? saleId : null);
    reservation.updated_at = now();
    const existing = reservationConsumptions.find((item) => item.reservation_id === reservation.id && item.sale_id === saleId);
    if (existing) existing.quantity_milesimas += take;
    else reservationConsumptions.push({ reservation_id: reservation.id, sale_id: saleId, quantity_milesimas: take });
    needed -= take;
  }
}
function restoreReservationConsumption(productId, branch, saleId) {
  const related = reservationConsumptions.filter((item) => item.sale_id === saleId &&
    reservations.some((reservation) => reservation.id === item.reservation_id && reservation.product_id === productId && reservation.branch_id === branch));
  const restorations = new Map();
  for (const consumption of related) {
    if (!Number.isSafeInteger(consumption.quantity_milesimas) || consumption.quantity_milesimas <= 0) {
      fail(409, 'Consumo de reserva inconsistente');
    }
    restorations.set(consumption.reservation_id,
      (restorations.get(consumption.reservation_id) || 0) + consumption.quantity_milesimas);
  }
  // El detalle por venta es autoritativo. Si sale_id identifica una venta
  // legacy y el total agregado excede las filas detalladas, solo el residuo
  // pertenece al fallback; no se vuelve a sumar el total completo.
  for (const reservation of reservations) {
    if (reservation.sale_id !== saleId || reservation.product_id !== productId ||
        reservation.branch_id !== branch || reservation.consumed_quantity_milesimas <= 0) continue;
    const legacyQuantity = reservation.consumed_quantity_milesimas - detailedConsumptionTotal(reservation.id);
    if (!Number.isSafeInteger(legacyQuantity) || legacyQuantity < 0) {
      fail(409, 'Consumo de reserva inconsistente');
    }
    if (legacyQuantity > 0) {
      restorations.set(reservation.id, (restorations.get(reservation.id) || 0) + legacyQuantity);
    }
  }
  const plans = [];
  for (const [reservationId, quantity_milesimas] of restorations) {
    const reservation = reservations.find((item) => item.id === reservationId);
    if (!reservation) fail(409, 'Consumo de reserva inconsistente');
    const relatedQuantity = related.filter((item) => item.reservation_id === reservationId)
      .reduce((total, item) => total + item.quantity_milesimas, 0);
    const detailedTotal = detailedConsumptionTotal(reservationId);
    const consumed = reservation.consumed_quantity_milesimas - quantity_milesimas;
    const remainingDetailed = detailedTotal - relatedQuantity;
    const remainingLegacy = consumed - remainingDetailed;
    if (reservation.status === 'released' ||
        !Number.isSafeInteger(quantity_milesimas) || quantity_milesimas <= 0 || !Number.isSafeInteger(consumed) || consumed < 0 ||
        !Number.isSafeInteger(remainingDetailed) || remainingDetailed < 0 ||
        !Number.isSafeInteger(remainingLegacy) || remainingLegacy < 0) {
      fail(409, 'Consumo de reserva inconsistente');
    }
    plans.push({ reservation, quantity_milesimas, consumed, remainingLegacy });
  }
  let restored = 0;
  for (const plan of plans) {
    const { reservation, quantity_milesimas, consumed, remainingLegacy } = plan;
    reservation.consumed_quantity_milesimas = consumed;
    reservation.status = consumed === reservation.quantity_milesimas ? 'consumed' : 'active';
    // Si queda una parte legacy de OTRA venta, conserva su referencia. En
    // caso contrario sale_id queda vacío aunque aún haya detalle de otras
    // ventas: ya no identifica de forma única la reserva.
    reservation.sale_id = remainingLegacy > 0 && reservation.sale_id && reservation.sale_id !== saleId
      ? reservation.sale_id : null;
    reservation.updated_at = now();
    reservationConsumptions = reservationConsumptions.filter((item) =>
      item.reservation_id !== reservation.id || item.sale_id !== saleId);
    restored += quantity_milesimas;
  }
  return restored;
}

const server = http.createServer(async (request, response) => {
  const url = new URL(request.url || '/', 'http://localhost');
  const route = url.pathname;
  let parsedBody;
  const readBody = async () => {
    if (parsedBody === undefined) {
      const value = await body(request);
      if (!value || typeof value !== 'object' || Array.isArray(value)) fail(400, 'El cuerpo JSON debe ser un objeto');
      parsedBody = value;
    }
    return parsedBody;
  };
  try {
    if (request.method === 'OPTIONS') {
      response.writeHead(204, {
        'Access-Control-Allow-Origin': '*',
        'Access-Control-Allow-Headers': 'Authorization, Content-Type, Idempotency-Key, X-Branch-Id',
        'Access-Control-Allow-Methods': 'GET, POST, PUT, DELETE, OPTIONS'
      });
      return response.end();
    }
    if (route === '/healthz') return json(response, 200, { status: 'ok', database: 'ok (demo)', time: now() });
    if (route === '/api/openapi.json') {
      response.writeHead(200, { 'Content-Type': 'application/json', 'Access-Control-Allow-Origin': '*' });
      return response.end(fs.readFileSync(path.join(root, 'packages/api/openapi.json')));
    }
    if (route === '/api/auth/status') return json(response, 200, { needs_setup: users.length === 0 });
    if (route === '/api/auth/setup' && request.method === 'POST') {
      if (users.length) return error(response, 409, 'Ya existe una instalación configurada');
      const input = await readBody();
      if (!input.username?.trim() || String(input.password || '').length < 12) return error(response, 400, 'Usuario y contraseña de al menos 12 caracteres son obligatorios');
      const user = { id: id('user'), username: input.username.trim(), passwordHash: hash(input.password), role: 'admin', active: true, branchIds: [DEFAULT_BRANCH] };
      users.push(user);
      const sessionToken = token(); sessions.set(sessionToken, { user });
      return json(response, 201, { token: sessionToken, user: publicUser(user) });
    }
    if (route === '/api/auth/login' && request.method === 'POST') {
      const input = await readBody();
      const user = users.find((item) => item.username === input.username);
      if (!user || user.active === false || user.passwordHash !== hash(input.password || '')) return error(response, 401, 'No autenticado');
      const sessionToken = token(); sessions.set(sessionToken, { user });
      return json(response, 200, { token: sessionToken, user: publicUser(user) });
    }
    if (route === '/api/auth/logout' && request.method === 'POST') {
      const valueToken = bearerToken(request.headers.authorization);
      if (valueToken) sessions.delete(valueToken);
      return json(response, 204, {});
    }

    const user = authorized(request);
    if (user) request.vxpBranch = activeBranch(request, user);
    const branch = request.vxpBranch;
    const idempotencyKey = request.headers['idempotency-key'];
    const idempotentMutation = isIdempotentMutation(request.method || '', route);
    if (user && idempotentMutation && idempotencyKey !== undefined &&
        (typeof idempotencyKey !== 'string' || !idempotencyKey.trim() || idempotencyKey.length > 128)) {
      return error(response, 400, 'Idempotency-Key debe tener entre 1 y 128 caracteres');
    }
    const receiptKey = user && idempotentMutation && typeof idempotencyKey === 'string'
      ? `${user.id}:${branch}:${idempotencyKey.trim()}`
      : null;
    const receiptRequest = receiptKey ? {
      method: request.method, route, branch, body: await readBody()
    } : null;
    if (receiptKey && operationReceipts.has(receiptKey)) {
      const cached = operationReceipts.get(receiptKey);
      if (!isDeepStrictEqual(cached.request, receiptRequest)) return error(response, 409, 'Idempotency-Key ya se usó con otra solicitud');
      response.writeHead(cached.status, cached.headers);
      return response.end(cached.body);
    }
    if (receiptKey) {
      const end = response.end;
      response.end = function (chunk, encoding, callback) {
        if (response.statusCode >= 200 && response.statusCode < 300 && !operationReceipts.has(receiptKey)) {
          operationReceipts.set(receiptKey, {
            status: response.statusCode, headers: { ...response.getHeaders() },
            request: receiptRequest,
            body: typeof chunk === 'string' || Buffer.isBuffer(chunk) ? chunk : ''
          });
        }
        return end.apply(this, arguments);
      };
    }
    if (!user) return error(response, 401, 'No autenticado');

    if (route === '/api/me') return json(response, 200, publicUser(user));
    if (route === '/api/branches' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      return json(response, 200, { branches: visibleBranches(user), active_branch_id: branch });
    }
    if (route === '/api/branches' && request.method === 'POST') {
      requireRole(user, ['admin']);
      const input = await readBody();
      if (!input.name?.trim() || input.name.trim().length > 120) return error(response, 400, 'Nombre de sucursal no válido');
      if (branches.some((item) => item.name.toLowerCase() === input.name.trim().toLowerCase())) return error(response, 409, 'La sucursal ya existe');
      const created = { id: id('branch'), name: input.name.trim(), active: true, created_at: now() };
      branches.push(created);
      user.branchIds = [...new Set([...(user.branchIds || []), created.id])];
      audit(user, 'create', 'branch', created.id);
      return json(response, 201, created);
    }

    if (route === '/api/users' && request.method === 'GET') {
      requireRole(user, ['admin']);
      const ordered = [...users].sort((left, right) => left.username.localeCompare(right.username, 'es'));
      return paginatedJson(response, url, ordered.map(publicUser));
    }
    if (route === '/api/users' && request.method === 'POST') {
      requireRole(user, ['admin']);
      const input = await readBody();
      const username = typeof input.username === 'string' ? input.username.trim() : '';
      const password = typeof input.password === 'string' ? input.password : '';
      if (!username || username.length > 64 || password.length < 12 || password.length > 128 || !['admin', 'manager', 'operator', 'reader'].includes(input.role)) return error(response, 400, 'Usuario, contraseña y rol no son válidos');
      if (users.some((item) => item.username === username)) return error(response, 409, 'El usuario ya existe');
      const created = { id: id('user'), username, passwordHash: hash(password), role: input.role, active: true, branchIds: [DEFAULT_BRANCH] };
      users.push(created);
      audit(user, 'create_user', 'user', created.id);
      return json(response, 201, publicUser(created));
    }
    const userBranchesMatch = route.match(/^\/api\/users\/([^/]+)\/branches$/);
    if (userBranchesMatch && request.method === 'PUT') {
      requireRole(user, ['admin']);
      const target = users.find((item) => item.id === userBranchesMatch[1]);
      if (!target) return error(response, 404, 'Usuario no encontrado');
      const input = await readBody();
      if (!Array.isArray(input.branch_ids) || !input.branch_ids.length || input.branch_ids.some((branchId) => !branches.some((branch) => branch.id === branchId && branch.active))) return error(response, 400, 'Asignaciones de sucursal no válidas');
      target.branchIds = [...new Set(input.branch_ids)];
      audit(user, 'assign_branches', 'user', target.id);
      return json(response, 204, {});
    }
    const userMatch = route.match(/^\/api\/users\/([^/]+)$/);
    if (userMatch && request.method === 'PUT') {
      requireRole(user, ['admin']);
      const target = users.find((item) => item.id === userMatch[1]);
      if (!target) return error(response, 404, 'Usuario no encontrado');
      const input = await readBody();
      if (input.role == null && input.active == null && input.password == null) return error(response, 400, 'Indica role, active o password para actualizar');
      const role = input.role == null ? target.role : input.role;
      const active = input.active == null ? target.active !== false : input.active;
      const password = input.password == null ? undefined : input.password;
      if (!['admin', 'manager', 'operator', 'reader'].includes(role) || typeof active !== 'boolean' || (password !== undefined && (typeof password !== 'string' || password.length < 12 || password.length > 128))) return error(response, 400, 'Rol, estado o contraseña no son válidos');
      if (target.id === user.id && !active) return error(response, 409, 'No puedes desactivar tu propio usuario');
      const removesAdmin = target.role === 'admin' && target.active !== false && (role !== 'admin' || !active);
      if (removesAdmin && users.filter((item) => item.role === 'admin' && item.active !== false).length <= 1) return error(response, 409, 'Debe quedar al menos un administrador activo');
      if (password !== undefined) target.passwordHash = hash(password);
      target.role = role; target.active = active;
      if (!active || password !== undefined) for (const [key, session] of sessions) if (session.user.id === target.id) sessions.delete(key);
      audit(user, 'update_user', 'user', target.id);
      return json(response, 200, publicUser(target));
    }

    const contactRoute = route.match(/^\/api\/customers(?:\/([^/]+))?$/);
    if (contactRoute) {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const customerId = contactRoute[1];
      if (!customerId) {
        if (request.method === 'GET') {
          const includeInactive = url.searchParams.get('include_inactive') === 'true';
          const filtered = scopedCustomers(branch, includeInactive).sort((left, right) => left.name.localeCompare(right.name, 'es'));
          return paginatedJson(response, url, filtered);
        }
        if (request.method === 'POST') {
          requireRole(user, ['admin', 'manager']);
          const input = await readBody();
          if (!input.name?.trim()) return error(response, 400, 'El nombre es obligatorio');
          const created = { id: id('customer'), branch_id: branch, name: input.name.trim(), email: input.email || null, phone: input.phone || null, active: true, revision: 1, updated_at: now() };
          customers.push(created);
          audit(user, 'create', 'customer', created.id);
          return json(response, 201, created);
        }
      } else {
        const item = customers.find((entry) => entry.id === customerId);
        if (!item) return error(response, 404, 'Cliente no encontrado');
        if (item.branch_id !== branch) return error(response, 403, 'Cliente de otra sucursal');
        if (request.method === 'GET') return json(response, 200, item);
        if (request.method === 'PUT') {
          requireRole(user, ['admin', 'manager']);
          const input = await readBody();
          if (!input.name?.trim()) return error(response, 400, 'El nombre es obligatorio');
          if (input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
          Object.assign(item, { name: input.name.trim(), email: input.email || null, phone: input.phone || null });
          touch(item);
          audit(user, 'update', 'customer', item.id);
          return json(response, 200, item);
        }
        if (request.method === 'DELETE') {
          requireRole(user, ['admin', 'manager']);
          if (Number(url.searchParams.get('expected_revision')) !== item.revision) return error(response, 409, 'Conflicto de revisión');
          item.active = false; touch(item);
          audit(user, 'deactivate', 'customer', item.id);
          return json(response, 204, {});
        }
      }
    }

    if (route === '/api/settings' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      return json(response, 200, settings);
    }
    if (route === '/api/settings' && request.method === 'PUT') {
      requireRole(user, ['admin']);
      const input = await readBody();
      const offset = Number(input.utc_offset_minutes);
      if (!/^[A-Za-z]{3}$/.test(input.currency || '') || typeof input.locale !== 'string' || !input.locale.trim() || typeof input.time_zone !== 'string' || !input.time_zone.trim() || !Number.isSafeInteger(offset) || offset < -840 || offset > 840) return error(response, 400, 'Configuración regional no válida');
      settings = { currency: input.currency.toUpperCase(), locale: input.locale.trim(), time_zone: input.time_zone.trim(), utc_offset_minutes: offset };
      audit(user, 'update', 'settings', '1');
      return json(response, 200, settings);
    }

    if (route === '/api/products' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const search = (url.searchParams.get('search') || '').toLowerCase();
      const filtered = scopedProducts(branch).filter((item) => !search || `${item.name} ${item.sku} ${item.codigo_barras || ''} ${item.category}`.toLowerCase().includes(search));
      filtered.sort((left, right) => left.name.localeCompare(right.name, 'es'));
      return paginatedJson(response, url, filtered);
    }
    if (route === '/api/products' && request.method === 'POST') {
      requireRole(user, ['admin', 'manager']);
      const input = await readBody();
      const price = Number(input.price_cents); const stock = Number(input.stock_on_hand_milesimas);
      const threshold = Number(input.low_stock_threshold_milesimas); const standardCost = input.standard_cost_cents == null ? undefined : Number(input.standard_cost_cents);
      const barcode = input.codigo_barras == null ? null : input.codigo_barras;
      if (!input.sku?.trim() || !input.name?.trim() || (barcode !== null && typeof barcode !== 'string') || ![price, stock, threshold].every((value) => Number.isSafeInteger(value) && value >= 0) || (standardCost !== undefined && (!Number.isSafeInteger(standardCost) || standardCost < 0))) return error(response, 400, 'Datos de producto no válidos');
      if (products.some((item) => item.branch_id === branch && item.sku.toLowerCase() === input.sku.trim().toLowerCase())) return error(response, 409, 'El SKU ya existe en esta sucursal');
      const created = product(id('prod'), input.sku.trim().toUpperCase(), input.name.trim(), category(input.category), price, stock, threshold, branch);
      created.codigo_barras = typeof barcode === 'string' && barcode.trim() ? barcode.trim() : null;
      if (standardCost !== undefined) created.standard_cost_cents = standardCost;
      products.push(created);
      audit(user, 'create', 'product', created.id);
      return json(response, 201, created);
    }
    const productMatch = route.match(/^\/api\/products\/([^/]+)$/);
    if (productMatch) {
      const item = findProduct(productMatch[1], branch);
      if (request.method === 'GET') return json(response, 200, item);
      if (request.method === 'PUT') {
        requireRole(user, ['admin', 'manager']);
        const input = await readBody();
        const price = Number(input.price_cents); const threshold = Number(input.low_stock_threshold_milesimas); const standardCost = Number(input.standard_cost_cents || 0);
        const barcode = input.codigo_barras == null ? null : input.codigo_barras;
        if (!input.sku?.trim() || !input.name?.trim() || (barcode !== null && typeof barcode !== 'string') || ![price, threshold, standardCost].every((value) => Number.isSafeInteger(value) && value >= 0)) return error(response, 400, 'Datos de producto no válidos');
        if (input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
        Object.assign(item, { sku: input.sku.trim().toUpperCase(), codigo_barras: typeof barcode === 'string' && barcode.trim() ? barcode.trim() : null, name: input.name.trim(), category: category(input.category), price_cents: price, standard_cost_cents: standardCost, low_stock_threshold_milesimas: threshold });
        touch(item);
        return json(response, 200, item);
      }
      if (request.method === 'DELETE') {
        requireRole(user, ['admin', 'manager']);
        if (Number(url.searchParams.get('expected_revision')) !== item.revision) return error(response, 409, 'Conflicto de revisión');
        item.active = false; touch(item);
        return json(response, 204, {});
      }
    }
    const stockMatch = route.match(/^\/api\/products\/([^/]+)\/stock$/);
    if (stockMatch && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const item = findProduct(stockMatch[1], branch);
      const input = await readBody(); const delta_milesimas = Number(input.delta_milesimas);
      if (input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
      if (typeof input.reason !== 'string' || !input.reason.trim() || !Number.isSafeInteger(delta_milesimas) || !delta_milesimas) return error(response, 400, 'El motivo y la cantidad no son válidos');
      changeStock(item, delta_milesimas); addMovement(item, delta_milesimas, input.reason.trim());
      return json(response, 200, item);
    }
    const reservationMatch = route.match(/^\/api\/products\/([^/]+)\/reservations$/);
    if (reservationMatch && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const item = findProduct(reservationMatch[1], branch);
      const input = await readBody(); const quantity_milesimas = Number(input.quantity_milesimas);
      if (!Number.isSafeInteger(quantity_milesimas) || quantity_milesimas <= 0) return error(response, 400, 'Cantidad de reserva no válida');
      if (input.expected_revision != null && input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
      if (quantity_milesimas > item.stock_on_hand_milesimas - item.stock_reserved_milesimas) return error(response, 400, 'Existentes insuficientes');
      item.stock_reserved_milesimas += quantity_milesimas; touch(item);
      const created = { id: id('reservation'), product_id: item.id, branch_id: branch, quantity_milesimas, consumed_quantity_milesimas: 0, status: 'active', sale_id: null, created_at: now(), updated_at: now() };
      reservations.push(created); audit(user, 'reserve', 'product', item.id);
      return json(response, 201, created);
    }
    if (route === '/api/reservations' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      return json(response, 200, reservations.filter((item) => item.branch_id === branch));
    }
    const releaseMatch = route.match(/^\/api\/reservations\/([^/]+)$/);
    if (releaseMatch && request.method === 'DELETE') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const reservation = reservations.find((item) => item.id === releaseMatch[1]);
      if (!reservation) return error(response, 404, 'Reserva no encontrada');
      if (reservation.branch_id !== branch) return error(response, 403, 'Reserva de otra sucursal');
      if (reservation.status !== 'active' || reservation.sale_id || reservation.consumed_quantity_milesimas !== 0) return error(response, 409, 'La reserva ya no está disponible');
      const item = findProduct(reservation.product_id, branch, true);
      item.stock_reserved_milesimas -= reservation.quantity_milesimas; touch(item);
      reservation.status = 'released'; reservation.updated_at = now();
      return json(response, 200, reservation);
    }
    if (route === '/api/stock/transfers' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      return json(response, 200, transfers.filter((item) => item.from_branch_id === branch || item.to_branch_id === branch));
    }
    if (route === '/api/stock/transfers' && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const input = await readBody(); const quantity_milesimas = Number(input.quantity_milesimas);
      const destination = branches.find((item) => item.id === input.to_branch_id && item.active);
      if (!destination || destination.id === branch || !Number.isSafeInteger(quantity_milesimas) || quantity_milesimas <= 0) return error(response, 400, 'Transferencia no válida');
      if (user.role !== 'admin' && !user.branchIds?.includes(destination.id)) return error(response, 403, 'Sucursal destino no autorizada');
      const item = findProduct(input.product_id, branch);
      if (input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
      if (quantity_milesimas > item.stock_on_hand_milesimas - item.stock_reserved_milesimas) return error(response, 400, 'Existentes insuficientes');
      const created = { id: id('transfer'), product_id: item.id, from_branch_id: branch, to_branch_id: destination.id, quantity_milesimas, status: 'pending', created_at: now(), completed_at: null };
      transfers.push(created); audit(user, 'create_transfer', 'transfer', created.id);
      return json(response, 201, created);
    }
    const completeMatch = route.match(/^\/api\/stock\/transfers\/([^/]+)\/complete$/);
    if (completeMatch && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const transfer = transfers.find((item) => item.id === completeMatch[1]);
      if (!transfer) return error(response, 404, 'Transferencia no encontrada');
      if (transfer.from_branch_id !== branch) return error(response, 403, 'Transferencia de otra sucursal');
      if (transfer.status !== 'pending') return error(response, 409, 'La transferencia ya fue completada');
      const input = await readBody(); const source = findProduct(transfer.product_id, branch);
      if (input.expected_revision !== source.revision) return error(response, 409, 'Conflicto de revisión');
      if (transfer.quantity_milesimas > source.stock_on_hand_milesimas - source.stock_reserved_milesimas) return error(response, 400, 'Existentes insuficientes');
      let destination = products.find((item) => item.branch_id === transfer.to_branch_id && item.sku === source.sku);
      const isNew = !destination;
      if (!destination) {
        destination = product(id('prod'), source.sku, source.name, source.category, source.price_cents, 0, source.low_stock_threshold_milesimas, transfer.to_branch_id);
        destination.codigo_barras = source.codigo_barras;
        destination.standard_cost_cents = source.standard_cost_cents;
        products.push(destination);
      }
      if (!destination.active) return error(response, 400, 'El producto destino está inactivo');
      changeStock(source, -transfer.quantity_milesimas); changeStock(destination, transfer.quantity_milesimas);
      addMovement(source, -transfer.quantity_milesimas, `Transferencia ${transfer.id}`);
      addMovement(destination, transfer.quantity_milesimas, `Transferencia ${transfer.id}`);
      transfer.status = 'completed'; transfer.completed_at = now();
      audit(user, 'complete_transfer', 'transfer', transfer.id);
      return json(response, 200, transfer);
    }

    if (route === '/api/sales' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      return paginatedJson(response, url, [...scopedSales(branch)].reverse());
    }
    if (route === '/api/sales' && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const input = await readBody();
      if (!Array.isArray(input.lines) || !input.lines.length) return error(response, 400, 'La venta necesita líneas');
      const quantities = new Map(); const validated = [];
      for (const inputLine of input.lines) {
        const quantity_milesimas = Number(inputLine?.quantity_milesimas); const unitPrice = Number(inputLine?.unit_price_cents);
        if (!Number.isSafeInteger(quantity_milesimas) || quantity_milesimas <= 0 || !Number.isSafeInteger(unitPrice) || unitPrice < 0) return error(response, 400, 'Cantidad y precio no válidos');
        const item = findProduct(inputLine.product_id, branch);
        quantities.set(item.id, (quantities.get(item.id) || 0) + quantity_milesimas);
        validated.push({ item, quantity_milesimas });
      }
      for (const [productId, quantity_milesimas] of quantities) {
        const item = products.find((entry) => entry.id === productId);
        if (quantity_milesimas > item.stock_on_hand_milesimas) return error(response, 400, `Existentes insuficientes para ${item.name}`);
      }
      let customer = null;
      if (input.customer_id != null) {
        customer = customers.find((item) => item.id === input.customer_id && item.active && item.branch_id === branch);
        if (!customer) return error(response, 400, 'El cliente no existe o está inactivo');
      }
      const newLines = validated.map(({ item, quantity_milesimas }) => {
        const createdLine = line(item.id, quantity_milesimas, item.price_cents);
        createdLine.product_name = item.name; createdLine.product_sku = item.sku;
        createdLine.product_codigo_barras = item.codigo_barras || null;
        return createdLine;
      });
      const subtotal = checkedSum(newLines.map((item) => item.line_total_cents));
      const discount = Number(input.discount_cents || 0); const tax = Number(input.tax_cents || 0);
      const total = subtotal + tax - discount;
      if (![discount, tax, total].every(Number.isSafeInteger) || discount < 0 || tax < 0 || total < 0) return error(response, 400, 'Totales no válidos');
      const createdSaleId = id('sale');
      // Todo se valida antes de mutar; cada consumo recibe el ID definitivo.
      for (const [productId, quantity_milesimas] of quantities) {
        const item = products.find((entry) => entry.id === productId);
        reservationForSale(productId, branch, createdSaleId, quantity_milesimas);
        item.stock_reserved_milesimas -= Math.min(quantity_milesimas, item.stock_reserved_milesimas);
        changeStock(item, -quantity_milesimas); addMovement(item, -quantity_milesimas, `Venta ${createdSaleId}`);
      }
      const created = sale(createdSaleId, newLines, branch);
      created.total_cents = total; sales.push(created);
      saleMetadata.set(created.id, {
        sale_id: created.id, status: 'completed', customer_id: customer?.id || null,
        customer_name: customer?.name || null, payment_method: input.payment_method || null,
        notes: input.notes || null, discount_cents: discount, tax_cents: tax, revision: 1,
        updated_at: created.created_at, cancelled_at: null, cancellation_reason: null
      });
      audit(user, 'create', 'sale', created.id);
      return json(response, 201, created);
    }
    const saleDetailMatch = route.match(/^\/api\/sales\/([^/]+)$/);
    if (saleDetailMatch && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const item = findSale(saleDetailMatch[1], branch);
      return json(response, 200, { sale: item, metadata: saleMetadata.get(item.id) });
    }
    const cancelSaleMatch = route.match(/^\/api\/sales\/([^/]+)\/cancel$/);
    if (cancelSaleMatch && request.method === 'POST') {
      requireRole(user, ['admin', 'manager']);
      const item = findSale(cancelSaleMatch[1], branch); const metadata = saleMetadata.get(item.id);
      const input = await readBody();
      if (metadata.status === 'cancelled') return error(response, 409, 'La venta ya está cancelada');
      if (input.expected_revision !== metadata.revision) return error(response, 409, 'Conflicto de revisión');
      if (!input.reason?.trim()) return error(response, 400, 'El motivo es obligatorio');
      const quantities = new Map();
      for (const saleLine of item.lines) quantities.set(saleLine.product_id, (quantities.get(saleLine.product_id) || 0) + saleLine.quantity_milesimas);
      for (const [productId, quantity_milesimas] of quantities) {
        const productItem = findProduct(productId, branch, true);
        const restoredReserved = restoreReservationConsumption(productId, branch, item.id);
        productItem.stock_reserved_milesimas += restoredReserved;
        changeStock(productItem, quantity_milesimas);
        addMovement(productItem, quantity_milesimas, `Cancelación de venta ${item.id}`);
      }
      Object.assign(metadata, { status: 'cancelled', cancelled_at: now(), cancellation_reason: input.reason.trim() });
      touch(metadata);
      audit(user, 'cancel', 'sale', item.id);
      return json(response, 200, { sale: item, metadata });
    }

    if (route === '/api/reports/summary') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); return json(response, 200, summary(branch)); }
    if (route === '/api/reports/low-stock') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); return json(response, 200, scopedProducts(branch).filter((item) => item.stock_on_hand_milesimas - item.stock_reserved_milesimas <= item.low_stock_threshold_milesimas)); }
    if (route === '/api/reports/advanced') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const to = Number(url.searchParams.get('to') || Date.now()); const from = Number(url.searchParams.get('from') || to - 30 * 86_400_000);
      if (!Number.isSafeInteger(from) || !Number.isSafeInteger(to) || from >= to) return error(response, 400, 'El rango de fechas no es válido');
      const selected = scopedSales(branch).filter((item) => saleMetadata.get(item.id)?.status !== 'cancelled' && Date.parse(item.created_at) >= from && Date.parse(item.created_at) < to);
      const total = checkedSum(selected.map((item) => item.total_cents)); const byProduct = new Map(); const days = new Map();
      for (const item of selected) {
        const day = new Date(item.created_at).toISOString().slice(0, 10);
        const currentDay = days.get(day) || { day, sales_count: 0, total_cents: 0 };
        currentDay.sales_count += 1; currentDay.total_cents += item.total_cents; days.set(day, currentDay);
        for (const saleLine of item.lines) {
          const current = byProduct.get(saleLine.product_id) || { product_id: saleLine.product_id, product_name: saleLine.product_name || saleLine.product_id, quantity_milesimas: 0, total_cents: 0 };
          current.quantity_milesimas += saleLine.quantity_milesimas; current.total_cents += saleLine.line_total_cents; byProduct.set(saleLine.product_id, current);
        }
      }
      return json(response, 200, { from_ms: from, to_ms: to, sales_count: selected.length, total_cents: total, average_ticket_cents: selected.length ? Math.trunc(total / selected.length) : 0, days: [...days.values()], top_products: [...byProduct.values()].sort((a, b) => b.total_cents - a.total_cents).slice(0, 10) });
    }
    if (route === '/api/audit') { requireRole(user, ['admin']); return json(response, 200, auditEvents); }
    if (route === '/api/backup' && request.method === 'GET') {
      requireRole(user, ['admin']);
      return jsonDownload(response, {
        format_version: BACKUP_FORMAT_VERSION, created_at: now(), products, sales: sales.map((item) => ({ sale: item, metadata: saleMetadata.get(item.id) })),
        customers, settings, branches, stock_movements: stockMovements, reservations, transfers,
        reservation_consumptions: reservationConsumptions, users: users.map(publicUser).map((user) => ({ ...user, password_hash: users.find((item) => item.id === user.id).passwordHash, created_at: now() })),
        audit_events: auditEvents, operation_receipts: [...operationReceipts.values()].map((receipt) => ({ operation_key: receipt.request?.route || id('receipt'), request_body: JSON.stringify(receipt.request?.body || null), response_body: receipt.body, created_at: now() }))
      }, 'vxp-backup.json');
    }
    if (route === '/api/backup/restore' && request.method === 'POST') {
      requireRole(user, ['admin']);
      const rawInput = await readBody();
      let input;
      try {
        input = normalizeBackup(rawInput);
      } catch (error) {
        return error(response, 400, error instanceof Error ? error.message : 'Respaldo no válido');
      }
      if (!Array.isArray(input.products) || !Array.isArray(input.sales)) return error(response, 400, 'Respaldo no válido');
      const restoredConsumptions = normalizeRestoredConsumptions(input.reservations || [], input.reservation_consumptions || []);
      branches = input.branches?.length ? input.branches : [{ id: DEFAULT_BRANCH, name: 'Sucursal principal', active: true, created_at: input.created_at || now() }];
      if (!branches.some((item) => item.id === DEFAULT_BRANCH)) branches.unshift({ id: DEFAULT_BRANCH, name: 'Sucursal principal', active: true, created_at: input.created_at || now() });
      products = input.products.map((item) => ({ ...item, branch_id: item.branch_id || DEFAULT_BRANCH, standard_cost_cents: item.standard_cost_cents || 0 }));
      customers = (input.customers || []).map((item) => ({ ...item, branch_id: item.branch_id || DEFAULT_BRANCH }));
      sales = input.sales.map((detail) => ({ ...detail.sale, branch_id: detail.sale.branch_id || DEFAULT_BRANCH }));
      saleMetadata = new Map(input.sales.map((detail) => [detail.sale.id, { ...detail.metadata, customer_name: detail.metadata.customer_name || null }]));
      reservations = input.reservations || []; transfers = input.transfers || []; stockMovements = input.stock_movements || []; reservationConsumptions = restoredConsumptions;
      settings = input.settings || settings;
      if (input.users?.length) {
        users = input.users.map((item) => ({ id: item.id, username: item.username, passwordHash: item.password_hash, role: item.role, active: item.active, branchIds: item.branch_ids?.length ? item.branch_ids : [DEFAULT_BRANCH] }));
        sessions.clear();
      }
      audit(user, 'restore', 'backup', '1');
      return json(response, 200, { restored: true });
    }
    if (route === '/api/export/products.json' || route === '/api/export/sales.json') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const isProducts = route.endsWith('products.json');
      return jsonDownload(response, isProducts ? scopedProducts(branch) : scopedSales(branch), `vxp-${isProducts ? 'productos' : 'ventas'}.json`);
    }
    if (route === '/api/export/products.csv' || route === '/api/export/sales.csv') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const isProducts = route.endsWith('products.csv');
      const rows = isProducts ? scopedProducts(branch).map((item) => [item.id, item.sku, item.codigo_barras || '', item.name, item.category, item.price_cents, item.stock_on_hand_milesimas, item.stock_reserved_milesimas, item.revision]) : scopedSales(branch).map((item) => [item.id, item.created_at, item.total_cents, item.lines.length]);
      const header = isProducts ? 'id,sku,codigo_barras,nombre,categoria,precio_centavos,existencias_milesimas,reservadas_milesimas,revision' : 'id,fecha,total_centavos,lineas';
      response.writeHead(200, { 'Content-Type': 'text/csv; charset=utf-8', 'Content-Disposition': `attachment; filename="vxp-${isProducts ? 'productos' : 'ventas'}.csv"` });
      return response.end([header, ...rows.map((row) => row.map(csvCell).join(','))].join('\n'));
    }
    if (route === '/api/sync/changes') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const allNow = url.searchParams.get('all_now') === 'true'; const since = allNow ? -Infinity : Number(url.searchParams.get('since') || 0);
      const changed = (value) => Date.parse(value) > since;
      const saleDetails = scopedSales(branch).filter((item) => changed(item.created_at) || changed(saleMetadata.get(item.id)?.updated_at || item.created_at)).map((item) => ({ sale: item, metadata: saleMetadata.get(item.id) }));
      return json(response, 200, {
        products: scopedProducts(branch, true).filter((item) => changed(item.updated_at)), sales: saleDetails.map((detail) => detail.sale),
        customers: scopedCustomers(branch, true).filter((item) => changed(item.updated_at)), branches: visibleBranches(user),
        reservations: reservations.filter((item) => item.branch_id === branch), transfers: transfers.filter((item) => item.from_branch_id === branch || item.to_branch_id === branch),
        reservation_consumptions: reservationConsumptions.filter((item) => reservations.some((reservation) => reservation.id === item.reservation_id && reservation.branch_id === branch)),
        sale_details: saleDetails, settings,
        tombstones: [
          ...scopedProducts(branch, true).filter((item) => !item.active && changed(item.updated_at)).map((item) => ({ entity_type: 'product', entity_id: item.id })),
          ...scopedCustomers(branch, true).filter((item) => !item.active && changed(item.updated_at)).map((item) => ({ entity_type: 'customer', entity_id: item.id }))
        ], server_time_ms: Date.now()
      });
    }
    return error(response, 404, 'Ruta no encontrada');
  } catch (cause) {
    return error(response, cause.status || 400, cause.message || 'Error de demostración');
  }
});

server.listen(port, '0.0.0.0', () => console.log(`VXP development API listening on 0.0.0.0:${port} (demo only)`));
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => server.close(() => process.exit(0)));
