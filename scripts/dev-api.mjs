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

function product(idValue, sku, name, category, price_cents, stock_on_hand, low_stock_threshold) {
  return { id: idValue, sku, name, category, price_cents, stock_on_hand, stock_reserved: 0, low_stock_threshold, active: true, revision: 1, updated_at: now() };
}
function line(product_id, quantity, unit_price_cents) {
  return { id: id('line'), product_id, quantity, unit_price_cents, line_total_cents: quantity * unit_price_cents };
}
function sale(idValue, lines) {
  return { id: idValue, lines, total_cents: lines.reduce((sum, item) => sum + item.line_total_cents, 0), revision: 1, created_at: now() };
}

function json(response, status, value) {
  if (status === 204) {
    response.writeHead(status, { 'Access-Control-Allow-Origin': '*' });
    response.end();
    return;
  }
  response.writeHead(status, { 'Content-Type': 'application/json; charset=utf-8', 'Access-Control-Allow-Origin': '*' });
  response.end(JSON.stringify(value));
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
function authorized(request) {
  const value = request.headers.authorization || '';
  const valueToken = value.startsWith('Bearer ') ? value.slice(7) : '';
  if (!valueToken || !sessions.has(valueToken)) return null;
  const session = sessions.get(valueToken);
  return session.user;
}
function requireRole(user, roles) {
  if (!user) throw Object.assign(new Error('No autenticado'), { status: 401 });
  if (!roles.includes(user.role)) throw Object.assign(new Error('No tienes permisos para realizar esta acción'), { status: 403 });
}
function publicUser(user) { return { id: user.id, username: user.username, role: user.role }; }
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
  const start = new Date(); start.setUTCHours(0, 0, 0, 0);
  const end = new Date(start); end.setUTCDate(end.getUTCDate() + 1);
  const today = sales.filter((item) => {
    const created = new Date(item.created_at);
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
  return (method === 'POST' && (route === '/api/products' || route === '/api/sales' || /\/stock$/.test(route))) ||
    ((method === 'PUT' || method === 'DELETE') && /^\/api\/products\/[^/]+$/.test(route));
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
      const user = { id: id('user'), username: input.username.trim(), passwordHash: hash(input.password), role: 'admin' };
      users.push(user);
      const sessionToken = token(); sessions.set(sessionToken, { user });
      return json(response, 201, { token: sessionToken, user: publicUser(user) });
    }
    if (route === '/api/auth/login' && request.method === 'POST') {
      const input = await readBody();
      const user = users.find((item) => item.username === input.username);
      if (!user || user.passwordHash !== hash(input.password || '')) return error(response, 401, 'No autenticado');
      const sessionToken = token(); sessions.set(sessionToken, { user });
      return json(response, 200, { token: sessionToken, user: publicUser(user) });
    }
    if (route === '/api/auth/logout' && request.method === 'POST') {
      const value = request.headers.authorization || '';
      sessions.delete(value.replace('Bearer ', ''));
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
    if (route === '/api/products' && request.method === 'GET') {
      requireRole(user, ['admin', 'manager', 'operator', 'reader']);
      const search = (url.searchParams.get('search') || '').toLowerCase();
      return json(response, 200, products.filter((item) => item.active && (!search || `${item.name} ${item.sku} ${item.category}`.toLowerCase().includes(search))));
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
    if (route === '/api/sales' && request.method === 'GET') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); return json(response, 200, [...sales].reverse()); }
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
      // Validate every line before changing any product, so a failed sale is atomic.
      for (const [productId, quantity] of quantities) {
        const item = products.find((entry) => entry.id === productId && entry.active);
        if (!item || item.stock_on_hand - item.stock_reserved < quantity) {
          return error(response, 400, `Existentes insuficientes para ${item?.name || productId}`);
        }
      }
      const newLines = validatedLines.map(({ item, quantity, unitPrice }) => line(item.id, quantity, unitPrice));
      const total = newLines.reduce((sum, item) => sum + item.line_total_cents, 0);
      if (!Number.isSafeInteger(total)) return error(response, 400, 'La venta excede el rango numérico permitido');
      for (const [productId, quantity] of quantities) {
        const item = products.find((entry) => entry.id === productId);
        item.stock_on_hand -= quantity;
        item.revision += 1;
        item.updated_at = now();
      }
      const created = sale(id('sale'), newLines);
      sales.push(created);
      return json(response, 201, created);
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
    if (route === '/api/sync/changes') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); const since = Number(url.searchParams.get('since') || 0); return json(response, 200, { products: products.filter((item) => Date.parse(item.updated_at) > since), sales: sales.filter((item) => Date.parse(item.created_at) > since), server_time_ms: Date.now() }); }
    if (route === '/api/users' && request.method === 'GET') { requireRole(user, ['admin']); return json(response, 200, users.map(publicUser)); }
    if (route === '/api/users' && request.method === 'POST') {
      requireRole(user, ['admin']);
      const input = await readBody();
      if (!input.username?.trim() || String(input.password || '').length < 12 || !['admin', 'manager', 'operator', 'reader'].includes(input.role)) {
        return error(response, 400, 'Usuario, contraseña y rol no son válidos');
      }
      if (users.some((item) => item.username === input.username.trim())) return error(response, 409, 'El usuario ya existe');
      const created = { id: id('user'), username: input.username.trim(), passwordHash: hash(input.password), role: input.role };
      users.push(created);
      return json(response, 201, publicUser(created));
    }
    return error(response, 404, 'Ruta no encontrada');
  } catch (cause) {
    return error(response, cause.status || 400, cause.message || 'Error de demostración');
  }
});

server.listen(port, '0.0.0.0', () => console.log(`VXP development API listening on 0.0.0.0:${port} (demo only)`));
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => server.close(() => process.exit(0)));
