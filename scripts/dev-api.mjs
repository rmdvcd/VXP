import http from 'node:http';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

// Development-only in-memory API for UI/E2E preview. Production uses vxp-server.
const port = Number(process.env.PORT || 8787);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const now = () => new Date().toISOString();
const id = (prefix) => `${prefix}-${crypto.randomUUID()}`;
const token = () => crypto.randomBytes(32).toString('base64url');
const hash = (value) => crypto.createHash('sha256').update(value).digest('hex');

const users = [];
const sessions = new Map();
const operationReceipts = new Map();
let products = [
  product('prod-cafe', 'CAFE-001', 'Café molido', 'Bebidas', 1250, 12, 3),
  product('prod-te', 'TE-002', 'Té verde', 'Bebidas', 800, 4, 3),
  product('prod-pan', 'PAN-003', 'Pan integral', 'Alimentos', 450, 18, 5),
  product('prod-jug', 'JUG-004', 'Jugo de naranja', 'Bebidas', 1600, 2, 3)
];
let sales = [
  sale('sale-1001', [line('prod-cafe', 2, 1250), line('prod-pan', 1, 450)]),
  sale('sale-1002', [line('prod-te', 1, 800)]),
  sale('sale-1003', [line('prod-pan', 3, 450)])
];
let customers = [
  { id: 'customer-demo', name: 'Cliente de demostración', email: 'cliente@example.test', phone: null, active: true, revision: 1, updated_at: now() }
];
let suppliers = [
  { id: 'supplier-demo', name: 'Proveedor de demostración', email: 'proveedor@example.test', phone: null, active: true, revision: 1, updated_at: now() }
];
let purchaseOrders = [];
let settings = { currency: 'USD', locale: 'es-ES', time_zone: 'UTC', utc_offset_minutes: 0 };
const auditEvents = [];
const saleMetadata = new Map(sales.map((item) => [item.id, {
  sale_id: item.id, status: 'completed', customer_id: null, payment_method: null,
  notes: null, discount_cents: 0, tax_cents: 0, revision: 1, updated_at: item.created_at,
  cancelled_at: null, cancellation_reason: null
}]));

function product(idValue, sku, name, category, price_cents, stock_on_hand, low_stock_threshold) {
  return { id: idValue, sku, name, category, price_cents, stock_on_hand, stock_reserved: 0, low_stock_threshold, active: true, revision: 1, updated_at: now() };
}
function line(product_id, quantity, unit_price_cents) {
  return { id: id('line'), product_id, quantity, unit_price_cents, line_total_cents: quantity * unit_price_cents };
}
function sale(idValue, lines) {
  return { id: idValue, lines, total_cents: lines.reduce((sum, item) => sum + item.line_total_cents, 0), revision: 1, created_at: now() };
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
      if (raw.length > 1 || (raw.length === 1 && !/^\d+$/.test(raw[0]))) {
        throw Object.assign(new Error(`${name} debe ser un entero no negativo`), { status: 400 });
      }
      if (raw.length === 1) {
        const parsed = Number(raw[0]);
        if (!Number.isSafeInteger(parsed)) throw Object.assign(new Error(`${name} es demasiado grande`), { status: 400 });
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
  try { request.vxpBody = JSON.parse(value); } catch { throw new Error('JSON no válido'); }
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
  if (!user) throw Object.assign(new Error('No autenticado'), { status: 401 });
  if (!roles.includes(user.role)) throw Object.assign(new Error('No tienes permisos para realizar esta acción'), { status: 403 });
}
function publicUser(user) { return { id: user.id, username: user.username, role: user.role, active: user.active !== false }; }
function audit(actor, action, entityType, entityId) {
  auditEvents.unshift({ id: id('audit'), actor_id: actor.id, action, entity_type: entityType, entity_id: entityId, created_at: now() });
}
function category(value) {
  if (value === undefined || value === null || value === '') return null;
  if (typeof value !== 'string') throw Object.assign(new Error('Categoría no válida'), { status: 400 });
  return value.trim() || null;
}
function checkedSum(values) {
  let total = 0;
  for (const value of values) {
    total += value;
    if (!Number.isSafeInteger(total)) {
      throw Object.assign(new Error('El resumen excede el rango numérico permitido'), { status: 400 });
    }
  }
  return total;
}
function summary() {
  const offset = Math.max(-840, Math.min(840, Number(settings.utc_offset_minutes) || 0));
  const localNow = new Date(Date.now() + offset * 60_000);
  const start = Date.UTC(localNow.getUTCFullYear(), localNow.getUTCMonth(), localNow.getUTCDate()) - offset * 60_000;
  const end = start + 86_400_000;
  const today = sales.filter((item) => {
    if (saleMetadata.get(item.id)?.status === 'cancelled') return false;
    const created = Date.parse(item.created_at);
    return created >= start && created < end;
  });
  return {
    products: products.filter((item) => item.active).length,
    low_stock: products.filter((item) => item.active && item.stock_on_hand - item.stock_reserved <= item.low_stock_threshold).length,
    sales_today: today.length,
    revenue_today_cents: checkedSum(today.map((item) => item.total_cents)),
    inventory_value_cents: checkedSum(products.filter((item) => item.active).map((item) => item.price_cents * item.stock_on_hand))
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
    route === '/api/suppliers' || route === '/api/purchase-orders' || route === '/api/backup/restore' ||
    /\/(?:stock|receive|cancel)$/.test(route)
  )) return true;
  if (method === 'PUT' && (route === '/api/settings' || /^\/api\/(?:products|customers|suppliers)\/[^/]+$/.test(route))) return true;
  if (method === 'DELETE' && /^\/api\/(?:products|customers|suppliers)\/[^/]+$/.test(route)) return true;
  return false;
}

const server = http.createServer(async (request, response) => {
  const url = new URL(request.url || '/', 'http://localhost');
  const route = url.pathname;
  let parsedBody;
  const readBody = async () => {
    if (parsedBody === undefined) {
      const value = await body(request);
      if (!value || typeof value !== 'object' || Array.isArray(value)) {
        throw Object.assign(new Error('El cuerpo JSON debe ser un objeto'), { status: 400 });
      }
      parsedBody = value;
    }
    return parsedBody;
  };
  try {
    if (request.method === 'OPTIONS') {
      response.writeHead(204, {
        'Access-Control-Allow-Origin': '*',
        'Access-Control-Allow-Headers': 'Authorization, Content-Type, Idempotency-Key',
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
      const user = { id: id('user'), username: input.username.trim(), passwordHash: hash(input.password), role: 'admin', active: true };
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
    const idempotencyKey = request.headers['idempotency-key'];
    const idempotentMutation = isIdempotentMutation(request.method || '', route);
    if (user && idempotentMutation && idempotencyKey !== undefined &&
        (typeof idempotencyKey !== 'string' || !idempotencyKey.trim() || idempotencyKey.length > 128)) {
      return error(response, 400, 'Idempotency-Key debe tener entre 1 y 128 caracteres');
    }
    const receiptKey = user && idempotentMutation && typeof idempotencyKey === 'string'
      ? `${user.id}:${idempotencyKey.trim()}`
      : null;
    const receiptRequest = receiptKey
      ? {
          method: request.method,
          route,
          body: request.method === 'DELETE'
            ? { expected_revision: Number(url.searchParams.get('expected_revision')) }
            : await readBody()
        }
      : null;
    if (receiptKey && operationReceipts.has(receiptKey)) {
      const cached = operationReceipts.get(receiptKey);
      if (!isDeepStrictEqual(cached.request, receiptRequest)) {
        return error(response, 409, 'Idempotency-Key ya se usó con otra solicitud');
      }
      response.writeHead(cached.status, cached.headers);
      return response.end(cached.body);
    }
    if (receiptKey) {
      const end = response.end;
      response.end = function (chunk, encoding, callback) {
        if (response.statusCode >= 200 && response.statusCode < 300 && !operationReceipts.has(receiptKey)) {
          operationReceipts.set(receiptKey, {
            status: response.statusCode,
            headers: { ...response.getHeaders() },
            request: receiptRequest,
            body: typeof chunk === 'string' || Buffer.isBuffer(chunk) ? chunk : ''
          });
        }
        return end.apply(this, arguments);
      };
    }
    if (route === '/api/me') {
      if (!user) return error(response, 401, 'No autenticado');
      return json(response, 200, publicUser(user));
    }
    const contactRoute = route.match(/^\/api\/(customers|suppliers)(?:\/([^/]+))?$/);
    if (contactRoute) {
      const collection = contactRoute[1];
      const contactId = contactRoute[2];
      const list = collection === 'customers' ? customers : suppliers;
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      if (!contactId) {
        if (request.method === 'GET') {
          const includeInactive = url.searchParams.get('include_inactive') === 'true';
          const filtered = list.filter((item) => includeInactive || item.active !== false);
          filtered.sort((left, right) => left.name.localeCompare(right.name, 'es'));
          return paginatedJson(response, url, filtered);
        }
        if (request.method === 'POST') {
          requireRole(user, ['admin', 'manager']);
          const input = await readBody();
          if (!input.name?.trim()) return error(response, 400, 'El nombre es obligatorio');
          const created = { id: id(collection === 'customers' ? 'customer' : 'supplier'), name: input.name.trim(), email: input.email || null, phone: input.phone || null, active: true, revision: 1, updated_at: now() };
          list.push(created);
          audit(user, 'create', collection === 'customers' ? 'customer' : 'supplier', created.id);
          return json(response, 201, created);
        }
      } else {
        const item = list.find((entry) => entry.id === contactId);
        if (!item) return error(response, 404, 'Recurso no encontrado');
        if (request.method === 'GET') return json(response, 200, item);
        if (request.method === 'PUT') {
          requireRole(user, ['admin', 'manager']);
          const input = await readBody();
          if (!input.name?.trim()) return error(response, 400, 'El nombre es obligatorio');
          if (input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
          Object.assign(item, { name: input.name.trim(), email: input.email || null, phone: input.phone || null, revision: item.revision + 1, updated_at: now() });
          audit(user, 'update', collection === 'customers' ? 'customer' : 'supplier', item.id);
          return json(response, 200, item);
        }
        if (request.method === 'DELETE') {
          requireRole(user, ['admin', 'manager']);
          if (Number(url.searchParams.get('expected_revision')) !== item.revision) return error(response, 409, 'Conflicto de revisión');
          item.active = false; item.revision += 1; item.updated_at = now();
          audit(user, 'deactivate', collection === 'customers' ? 'customer' : 'supplier', item.id);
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
      if (!/^[A-Za-z]{3}$/.test(input.currency || '') || typeof input.locale !== 'string' || !input.locale.trim() ||
          typeof input.time_zone !== 'string' || !input.time_zone.trim() ||
          !Number.isSafeInteger(offset) || offset < -840 || offset > 840) {
        return error(response, 400, 'Configuración regional no válida');
      }
      settings = { currency: input.currency.toUpperCase(), locale: input.locale.trim(), time_zone: input.time_zone.trim(), utc_offset_minutes: offset };
      audit(user, 'update', 'settings', '1');
      return json(response, 200, settings);
    }
    if (route === '/api/purchase-orders' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      return paginatedJson(response, url, [...purchaseOrders].reverse());
    }
    if (route === '/api/purchase-orders' && request.method === 'POST') {
      requireRole(user, ['admin', 'manager']);
      const input = await readBody();
      if (!suppliers.some((item) => item.id === input.supplier_id && item.active) || !Array.isArray(input.lines) || !input.lines.length) return error(response, 400, 'Proveedor o líneas no válidos');
      const orderLines = input.lines.map((item) => {
        const product = products.find((entry) => entry.id === item.product_id && entry.active);
        if (!product || !Number.isSafeInteger(item.quantity) || item.quantity <= 0 || !Number.isSafeInteger(item.unit_price_cents) || item.unit_price_cents < 0) throw Object.assign(new Error('Línea de compra no válida'), { status: 400 });
        return { id: id('purchase-line'), product_id: item.product_id, quantity: item.quantity, unit_price_cents: item.unit_price_cents, received_quantity: 0, line_total_cents: item.quantity * item.unit_price_cents };
      });
      const created = { id: id('purchase'), supplier_id: input.supplier_id, status: 'pending', notes: input.notes || null, total_cents: checkedSum(orderLines.map((item) => item.line_total_cents)), revision: 1, created_at: now(), updated_at: now(), received_at: null, lines: orderLines };
      purchaseOrders.push(created);
      audit(user, 'create', 'purchase_order', created.id);
      return json(response, 201, created);
    }
    const purchaseMatch = route.match(/^\/api\/purchase-orders\/([^/]+)(\/receive)?$/);
    if (purchaseMatch) {
      const order = purchaseOrders.find((item) => item.id === purchaseMatch[1]);
      if (!order) return error(response, 404, 'Orden no encontrada');
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      if (!purchaseMatch[2] && request.method === 'GET') return json(response, 200, order);
      if (purchaseMatch[2] && request.method === 'POST') {
        requireRole(user, ['admin', 'manager']);
        const input = await readBody();
        if (input.expected_revision !== order.revision) return error(response, 409, 'Conflicto de revisión');
        if (order.status !== 'pending') return error(response, 409, 'La orden ya fue recibida');
        for (const line of order.lines) {
          const product = products.find((item) => item.id === line.product_id);
          if (!product) return error(response, 404, 'Producto no encontrado');
          product.stock_on_hand += line.quantity; product.revision += 1; product.updated_at = now();
          line.received_quantity = line.quantity;
        }
        order.status = 'received'; order.revision += 1; order.updated_at = now(); order.received_at = now();
        audit(user, 'receive', 'purchase_order', order.id);
        return json(response, 200, order);
      }
    }
    if (route === '/api/reports/advanced') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const to = Number(url.searchParams.get('to') || Date.now());
      const from = Number(url.searchParams.get('from') || to - 30 * 86_400_000);
      if (!Number.isSafeInteger(from) || !Number.isSafeInteger(to) || from >= to) {
        return error(response, 400, 'El rango de fechas no es válido');
      }
      const selected = sales.filter((item) => saleMetadata.get(item.id)?.status !== 'cancelled' && Date.parse(item.created_at) >= from && Date.parse(item.created_at) < to);
      const total = checkedSum(selected.map((item) => item.total_cents));
      const byProduct = new Map();
      for (const item of selected) for (const line of item.lines) {
        const current = byProduct.get(line.product_id) || { product_id: line.product_id, product_name: products.find((product) => product.id === line.product_id)?.name || line.product_id, quantity: 0, total_cents: 0 };
        current.quantity += line.quantity; current.total_cents += line.line_total_cents; byProduct.set(line.product_id, current);
      }
      const offset = Math.max(-840, Math.min(840, Number(settings.utc_offset_minutes) || 0));
      const days = new Map();
      for (const item of selected) {
        const day = new Date(Date.parse(item.created_at) + offset * 60_000).toISOString().slice(0, 10);
        const current = days.get(day) || { day, sales_count: 0, total_cents: 0 };
        current.sales_count += 1;
        current.total_cents = checkedSum([current.total_cents, item.total_cents]);
        days.set(day, current);
      }
      return json(response, 200, {
        from_ms: from, to_ms: to, sales_count: selected.length, total_cents: total,
        average_ticket_cents: selected.length ? Math.trunc(total / selected.length) : 0,
        days: [...days.values()].sort((a, b) => a.day.localeCompare(b.day)),
        top_products: [...byProduct.values()].sort((a, b) => b.total_cents - a.total_cents).slice(0, 10)
      });
    }
    if (route === '/api/audit') { requireRole(user, ['admin']); return json(response, 200, auditEvents); }
    if (route === '/api/backup' && request.method === 'GET') {
      requireRole(user, ['admin']);
      return jsonDownload(response, { format_version: 1, created_at: now(), products, sales: sales.map((item) => ({ sale: item, metadata: saleMetadata.get(item.id) })), customers, suppliers, purchase_orders: purchaseOrders, settings }, 'vxp-backup.json');
    }
    if (route === '/api/backup/restore' && request.method === 'POST') {
      requireRole(user, ['admin']);
      const input = await readBody();
      if (input.format_version !== 1 || !Array.isArray(input.products) || !Array.isArray(input.sales)) return error(response, 400, 'Respaldo no válido');
      products = input.products; sales = input.sales.map((detail) => detail.sale); customers = input.customers || []; suppliers = input.suppliers || []; purchaseOrders = input.purchase_orders || []; settings = input.settings || settings;
      saleMetadata.clear();
      for (const detail of input.sales) saleMetadata.set(detail.sale.id, detail.metadata);
      audit(user, 'restore', 'backup', '1');
      return json(response, 200, { restored: true });
    }
    if (route === '/api/products' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const search = (url.searchParams.get('search') || '').toLowerCase();
      const filtered = products.filter((item) => item.active !== false && (!search || `${item.name} ${item.sku} ${item.category}`.toLowerCase().includes(search)));
      filtered.sort((left, right) => left.name.localeCompare(right.name, 'es'));
      return paginatedJson(response, url, filtered);
    }
    if (route === '/api/products' && request.method === 'POST') {
      requireRole(user, ['admin', 'manager']);
      const input = await readBody();
      if (!input.sku?.trim() || !input.name?.trim()) return error(response, 400, 'SKU y nombre son obligatorios');
      const price = Number(input.price_cents);
      const stock = Number(input.stock_on_hand);
      const threshold = Number(input.low_stock_threshold);
      if (!Number.isSafeInteger(price) || price < 0 || !Number.isSafeInteger(stock) || stock < 0 || !Number.isSafeInteger(threshold) || threshold < 0) {
        return error(response, 400, 'Precio, existencias y alerta deben ser números enteros no negativos');
      }
      if (products.some((item) => item.sku.toLowerCase() === input.sku.trim().toLowerCase())) return error(response, 409, 'El SKU ya existe');
      const created = product(id('prod'), input.sku.trim().toUpperCase(), input.name.trim(), category(input.category), price, stock, threshold);
      products.push(created);
      return json(response, 201, created);
    }
    const productMatch = route.match(/^\/api\/products\/([^/]+)$/);
    if (productMatch) {
      const item = products.find((entry) => entry.id === productMatch[1] && entry.active);
      if (!item) return error(response, 404, 'Recurso no encontrado');
      if (request.method === 'GET') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); return json(response, 200, item); }
      if (request.method === 'PUT') {
        requireRole(user, ['admin', 'manager']);
        const input = await readBody();
        if (input.expected_revision !== item.revision) return error(response, 409, `Conflicto: la revisión actual es ${item.revision}`);
        const price = Number(input.price_cents);
        const threshold = Number(input.low_stock_threshold);
        if (!input.sku?.trim() || !input.name?.trim() || !Number.isSafeInteger(price) || price < 0 || !Number.isSafeInteger(threshold) || threshold < 0) {
          return error(response, 400, 'Nombre, SKU, precio y alerta no son válidos');
        }
        Object.assign(item, { sku: input.sku.trim().toUpperCase(), name: input.name.trim(), category: category(input.category), price_cents: price, low_stock_threshold: threshold, revision: item.revision + 1, updated_at: now() });
        return json(response, 200, item);
      }
      if (request.method === 'DELETE') {
        requireRole(user, ['admin', 'manager']);
        if (Number(url.searchParams.get('expected_revision')) !== item.revision) return error(response, 409, 'Conflicto de revisión');
        item.active = false; item.revision += 1; item.updated_at = now();
        return json(response, 204, {});
      }
    }
    const stockMatch = route.match(/^\/api\/products\/([^/]+)\/stock$/);
    if (stockMatch && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const item = products.find((entry) => entry.id === stockMatch[1] && entry.active);
      if (!item) return error(response, 404, 'Recurso no encontrado');
      const input = await readBody();
      if (input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
      const delta = Number(input.delta);
      const next = item.stock_on_hand + delta;
      if (typeof input.reason !== 'string' || !input.reason.trim() || !Number.isSafeInteger(delta) || !delta || !Number.isSafeInteger(next) || next < 0) {
        return error(response, 400, 'El motivo y la cantidad de stock no son válidos');
      }
      item.stock_on_hand = next; item.revision += 1; item.updated_at = now();
      return json(response, 200, item);
    }
    if (route === '/api/sales' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      return paginatedJson(response, url, [...sales].reverse());
    }
    if (route === '/api/sales' && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const input = await readBody();
      if (!Array.isArray(input.lines) || !input.lines.length) return error(response, 400, 'La venta necesita líneas');
      const validatedLines = [];
      const quantities = new Map();
      for (const inputLine of input.lines) {
        if (!inputLine || typeof inputLine !== 'object') return error(response, 400, 'Cada línea de venta debe ser un objeto');
        const quantity = Number(inputLine.quantity);
        const unitPrice = Number(inputLine.unit_price_cents);
        if (!Number.isSafeInteger(quantity) || quantity <= 0 || !Number.isSafeInteger(unitPrice) || unitPrice < 0) {
          return error(response, 400, 'Cantidad y precio de cada línea no son válidos');
        }
        const lineTotal = quantity * unitPrice;
        const aggregate = (quantities.get(inputLine.product_id) || 0) + quantity;
        if (!Number.isSafeInteger(lineTotal) || !Number.isSafeInteger(aggregate)) {
          return error(response, 400, 'La venta excede el rango numérico permitido');
        }
        const item = products.find((entry) => entry.id === inputLine.product_id && entry.active);
        if (!item) return error(response, 404, 'Producto no encontrado');
        quantities.set(item.id, aggregate);
        validatedLines.push({ item, quantity, unitPrice });
      }
      if (input.customer_id !== undefined && input.customer_id !== null &&
          !customers.some((item) => item.id === input.customer_id && item.active)) {
        return error(response, 400, 'El cliente no existe o está inactivo');
      }
      // Validate every line before changing any product, so a failed sale is atomic.
      for (const [productId, quantity] of quantities) {
        const item = products.find((entry) => entry.id === productId && entry.active);
        if (!item || item.stock_on_hand - item.stock_reserved < quantity) {
          return error(response, 400, `Existentes insuficientes para ${item?.name || productId}`);
        }
      }
      const newLines = validatedLines.map(({ item, quantity, unitPrice }) => line(item.id, quantity, unitPrice));
      const total = newLines.reduce((sum, item) => sum + item.line_total_cents, 0);
      const discount = Number(input.discount_cents || 0);
      const tax = Number(input.tax_cents || 0);
      const withTax = total + tax;
      const finalTotal = withTax - discount;
      if (!Number.isSafeInteger(total) || !Number.isSafeInteger(discount) || discount < 0 ||
          !Number.isSafeInteger(tax) || tax < 0 || !Number.isSafeInteger(withTax) ||
          !Number.isSafeInteger(finalTotal) || finalTotal < 0) {
        return error(response, 400, 'La venta excede el rango numérico permitido');
      }
      for (const [productId, quantity] of quantities) {
        const item = products.find((entry) => entry.id === productId);
        item.stock_on_hand -= quantity;
        item.revision += 1;
        item.updated_at = now();
      }
      const created = sale(id('sale'), newLines);
      created.total_cents = finalTotal;
      sales.push(created);
      saleMetadata.set(created.id, {
        sale_id: created.id, status: 'completed', customer_id: input.customer_id || null,
        payment_method: input.payment_method || null, notes: input.notes || null,
        discount_cents: Number(input.discount_cents || 0), tax_cents: Number(input.tax_cents || 0),
        revision: 1, updated_at: created.created_at, cancelled_at: null, cancellation_reason: null
      });
      audit(user, 'create', 'sale', created.id);
      return json(response, 201, created);
    }
    const saleDetailMatch = route.match(/^\/api\/sales\/([^/]+)$/);
    if (saleDetailMatch && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const item = sales.find((entry) => entry.id === saleDetailMatch[1]);
      if (!item) return error(response, 404, 'Venta no encontrada');
      return json(response, 200, { sale: item, metadata: saleMetadata.get(item.id) });
    }
    const cancelSaleMatch = route.match(/^\/api\/sales\/([^/]+)\/cancel$/);
    if (cancelSaleMatch && request.method === 'POST') {
      requireRole(user, ['admin', 'manager']);
      const item = sales.find((entry) => entry.id === cancelSaleMatch[1]);
      if (!item) return error(response, 404, 'Venta no encontrada');
      const metadata = saleMetadata.get(item.id);
      const input = await readBody();
      if (metadata.status === 'cancelled') return error(response, 409, 'La venta ya está cancelada');
      if (input.expected_revision !== metadata.revision) return error(response, 409, 'Conflicto de revisión');
      if (!input.reason?.trim()) return error(response, 400, 'El motivo es obligatorio');
      const quantities = new Map();
      for (const line of item.lines) quantities.set(line.product_id, (quantities.get(line.product_id) || 0) + line.quantity);
      for (const [productId, quantity] of quantities) {
        const product = products.find((entry) => entry.id === productId);
        if (!product) return error(response, 404, 'Producto no encontrado');
        product.stock_on_hand += quantity; product.revision += 1; product.updated_at = now();
      }
      Object.assign(metadata, { status: 'cancelled', revision: metadata.revision + 1, updated_at: now(), cancelled_at: now(), cancellation_reason: input.reason.trim() });
      audit(user, 'cancel', 'sale', item.id);
      return json(response, 200, { sale: item, metadata });
    }
    if (route === '/api/reports/summary') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); return json(response, 200, summary()); }
    if (route === '/api/reports/low-stock') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); return json(response, 200, products.filter((item) => item.active && item.stock_on_hand - item.stock_reserved <= item.low_stock_threshold)); }
    if (route === '/api/export/products.json' || route === '/api/export/sales.json') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const isProducts = route.endsWith('products.json');
      const value = isProducts ? products.filter((item) => item.active) : sales;
      return jsonDownload(response, value, `vxp-${isProducts ? 'productos' : 'ventas'}.json`);
    }
    if (route === '/api/export/products.csv' || route === '/api/export/sales.csv') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const isProducts = route.endsWith('products.csv');
      const rows = isProducts ? products.filter((item) => item.active).map((item) => [item.id, item.sku, item.name, item.category, item.price_cents, item.stock_on_hand, item.stock_reserved, item.revision]) : sales.map((item) => [item.id, item.created_at, item.total_cents, item.lines.length]);
      const header = isProducts ? 'id,sku,nombre,categoria,precio_centavos,existencias,reservadas,revision' : 'id,fecha,total_centavos,lineas';
      response.writeHead(200, { 'Content-Type': 'text/csv; charset=utf-8', 'Content-Disposition': `attachment; filename="vxp-${isProducts ? 'productos' : 'ventas'}.csv"` });
      return response.end([header, ...rows.map((row) => row.map(csvCell).join(','))].join('\n'));
    }
    if (route === '/api/sync/changes') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const allNow = url.searchParams.get('all_now') === 'true';
      const since = allNow ? -Infinity : Number(url.searchParams.get('since') || 0);
      return json(response, 200, {
        products: products.filter((item) => Date.parse(item.updated_at) > since),
        sales: sales.filter((item) => Date.parse(item.created_at) > since || Date.parse(saleMetadata.get(item.id)?.updated_at || item.created_at) > since),
        customers: customers.filter((item) => Date.parse(item.updated_at) > since),
        suppliers: suppliers.filter((item) => Date.parse(item.updated_at) > since),
        purchase_orders: purchaseOrders.filter((item) => Date.parse(item.updated_at) > since),
        sale_details: sales.filter((item) => Date.parse(item.created_at) > since || Date.parse(saleMetadata.get(item.id)?.updated_at || item.created_at) > since).map((item) => ({ sale: item, metadata: saleMetadata.get(item.id) })),
        settings,
        tombstones: [
          ...products.filter((item) => !item.active && Date.parse(item.updated_at) > since).map((item) => ({ entity_type: 'product', entity_id: item.id })),
          ...customers.filter((item) => !item.active && Date.parse(item.updated_at) > since).map((item) => ({ entity_type: 'customer', entity_id: item.id })),
          ...suppliers.filter((item) => !item.active && Date.parse(item.updated_at) > since).map((item) => ({ entity_type: 'supplier', entity_id: item.id }))
        ],
        server_time_ms: Date.now()
      });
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
      if (!username || username.length > 64 || password.length < 12 || password.length > 128 ||
          !['admin', 'manager', 'operator', 'reader'].includes(input.role)) {
        return error(response, 400, 'Usuario, contraseña y rol no son válidos');
      }
      if (users.some((item) => item.username === username)) return error(response, 409, 'El usuario ya existe');
      const created = { id: id('user'), username, passwordHash: hash(password), role: input.role, active: true };
      users.push(created);
      audit(user, 'create_user', 'user', created.id);
      return json(response, 201, publicUser(created));
    }
    const userMatch = route.match(/^\/api\/users\/([^/]+)$/);
    if (userMatch && request.method === 'PUT') {
      requireRole(user, ['admin']);
      const target = users.find((item) => item.id === userMatch[1]);
      if (!target) return error(response, 404, 'Usuario no encontrado');
      const input = await readBody();
      if (input.role == null && input.active == null && input.password == null) {
        return error(response, 400, 'Indica role, active o password para actualizar');
      }
      const role = input.role == null ? target.role : input.role;
      const active = input.active == null ? target.active !== false : input.active;
      const password = input.password == null ? undefined : input.password;
      if (!['admin', 'manager', 'operator', 'reader'].includes(role) || typeof active !== 'boolean' ||
          (password !== undefined && (typeof password !== 'string' || password.length < 12 || password.length > 128))) {
        return error(response, 400, 'Rol, estado o contraseña no son válidos');
      }
      if (target.id === user.id && !active) return error(response, 409, 'No puedes desactivar tu propio usuario');
      const removesAdmin = target.role === 'admin' && target.active !== false && (role !== 'admin' || !active);
      if (removesAdmin && users.filter((item) => item.role === 'admin' && item.active !== false).length <= 1) {
        return error(response, 409, 'Debe quedar al menos un administrador activo');
      }
      if (password !== undefined) target.passwordHash = hash(password);
      target.role = role;
      target.active = active;
      if (!active || password !== undefined) {
        for (const [key, session] of sessions) if (session.user.id === target.id) sessions.delete(key);
      }
      audit(user, 'update_user', 'user', target.id);
      return json(response, 200, publicUser(target));
    }
    return error(response, 404, 'Ruta no encontrada');
  } catch (cause) {
    return error(response, cause.status || 400, cause.message || 'Error de demostración');
  }
});

server.listen(port, '0.0.0.0', () => console.log(`VXP development API listening on 0.0.0.0:${port} (demo only)`));
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => server.close(() => process.exit(0)));
