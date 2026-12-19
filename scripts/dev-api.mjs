import http from 'node:http';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// Development-only in-memory API for UI/E2E preview. Production uses vxp-server.
const port = Number(process.env.PORT || 8787);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const now = () => new Date().toISOString();
const id = (prefix) => `${prefix}-${crypto.randomUUID()}`;
const token = () => crypto.randomBytes(32).toString('base64url');
const hash = (value) => crypto.createHash('sha256').update(value).digest('hex');

const users = [];
const sessions = new Map();
const devices = new Map();
const pairing = new Map();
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
  let value = '';
  for await (const chunk of request) value += chunk;
  if (!value) return {};
  try { return JSON.parse(value); } catch { throw new Error('JSON no válido'); }
}
function authorized(request) {
  const value = request.headers.authorization || '';
  const valueToken = value.startsWith('Bearer ') ? value.slice(7) : '';
  if (!valueToken || !sessions.has(valueToken)) return null;
  const session = sessions.get(valueToken);
  if (session.deviceId) {
    const device = devices.get(session.deviceId);
    if (!device || device.revoked) {
      sessions.delete(valueToken);
      return null;
    }
  }
  return session.user;
}
function requireRole(user, roles) {
  if (!user) throw Object.assign(new Error('No autenticado'), { status: 401 });
  if (!roles.includes(user.role)) throw Object.assign(new Error('No tienes permisos para realizar esta acción'), { status: 403 });
}
function publicUser(user) { return { id: user.id, username: user.username, role: user.role }; }
function summary() {
  const start = new Date(); start.setHours(0, 0, 0, 0);
  const today = sales.filter((item) => new Date(item.created_at) >= start);
  return {
    products: products.filter((item) => item.active).length,
    low_stock: products.filter((item) => item.active && item.stock_on_hand - item.stock_reserved <= item.low_stock_threshold).length,
    sales_today: today.length,
    revenue_today_cents: today.reduce((sum, item) => sum + item.total_cents, 0),
    inventory_value_cents: products.filter((item) => item.active).reduce((sum, item) => sum + item.price_cents * item.stock_on_hand, 0)
  };
}
function csvCell(value) {
  const text = String(value ?? '');
  return /[",\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

const server = http.createServer(async (request, response) => {
  const url = new URL(request.url || '/', 'http://localhost');
  const route = url.pathname;
  try {
    if (request.method === 'OPTIONS') {
      response.writeHead(204, {
        'Access-Control-Allow-Origin': '*',
        'Access-Control-Allow-Headers': 'Authorization, Content-Type',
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
      const input = await body(request);
      if (!input.username?.trim() || String(input.password || '').length < 12) return error(response, 400, 'Usuario y contraseña de al menos 12 caracteres son obligatorios');
      let deviceId = null;
      if (input.device_token) {
        const device = [...devices.values()].find((item) => item.token === input.device_token && !item.revoked);
        if (!device) return error(response, 401, 'La conexión emparejada no es válida');
        deviceId = device.id;
      }
      const user = { id: id('user'), username: input.username.trim(), passwordHash: hash(input.password), role: 'admin' };
      users.push(user);
      const sessionToken = token(); sessions.set(sessionToken, { user, deviceId });
      return json(response, 201, { token: sessionToken, user: publicUser(user) });
    }
    if (route === '/api/auth/login' && request.method === 'POST') {
      const input = await body(request);
      const user = users.find((item) => item.username === input.username);
      if (!user || user.passwordHash !== hash(input.password || '')) return error(response, 401, 'No autenticado');
      let deviceId = null;
      if (input.device_token) {
        const device = [...devices.values()].find((item) => item.token === input.device_token && !item.revoked);
        if (!device) return error(response, 401, 'La conexión emparejada no es válida');
        deviceId = device.id;
      }
      const sessionToken = token(); sessions.set(sessionToken, { user, deviceId });
      return json(response, 200, { token: sessionToken, user: publicUser(user) });
    }
    if (route === '/api/auth/logout' && request.method === 'POST') {
      const value = request.headers.authorization || '';
      sessions.delete(value.replace('Bearer ', ''));
      return json(response, 204, {});
    }

    const user = authorized(request);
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
      const input = await body(request);
      if (!input.sku?.trim() || !input.name?.trim()) return error(response, 400, 'SKU y nombre son obligatorios');
      if (products.some((item) => item.sku.toLowerCase() === input.sku.trim().toLowerCase())) return error(response, 409, 'El SKU ya existe');
      const created = product(id('prod'), input.sku.trim().toUpperCase(), input.name.trim(), input.category || null, Number(input.price_cents), Number(input.stock_on_hand), Number(input.low_stock_threshold));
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
        const input = await body(request);
        if (input.expected_revision !== item.revision) return error(response, 409, `Conflicto: la revisión actual es ${item.revision}`);
        Object.assign(item, { sku: input.sku.toUpperCase(), name: input.name, category: input.category || null, price_cents: Number(input.price_cents), low_stock_threshold: Number(input.low_stock_threshold), revision: item.revision + 1, updated_at: now() });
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
      const input = await body(request);
      if (input.expected_revision !== item.revision) return error(response, 409, 'Conflicto de revisión');
      const next = item.stock_on_hand + Number(input.delta);
      if (!Number(input.delta) || next < 0) return error(response, 400, 'El stock no puede ser negativo');
      item.stock_on_hand = next; item.revision += 1; item.updated_at = now();
      return json(response, 200, item);
    }
    if (route === '/api/sales' && request.method === 'GET') { requireRole(user, ['admin', 'manager', 'operator', 'reader']); return json(response, 200, [...sales].reverse()); }
    if (route === '/api/sales' && request.method === 'POST') {
      requireRole(user, ['admin', 'manager', 'operator']);
      const input = await body(request);
      if (!Array.isArray(input.lines) || !input.lines.length) return error(response, 400, 'La venta necesita líneas');
      const validatedLines = [];
      const quantities = new Map();
      for (const inputLine of input.lines) {
        const quantity = Number(inputLine.quantity);
        const unitPrice = Number(inputLine.unit_price_cents);
        if (!Number.isInteger(quantity) || quantity <= 0 || !Number.isInteger(unitPrice) || unitPrice < 0) {
          return error(response, 400, 'Cantidad y precio de cada línea no son válidos');
        }
        const item = products.find((entry) => entry.id === inputLine.product_id && entry.active);
        if (!item) return error(response, 404, 'Producto no encontrado');
        quantities.set(item.id, (quantities.get(item.id) || 0) + quantity);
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
    if (route === '/api/pairing/challenge' && request.method === 'POST') {
      requireRole(user, ['admin']);
      const input = await body(request); const value = token(); const expires_at = Date.now() + 300000; pairing.set(value, expires_at);
      const server = String(input.base_url || 'http://127.0.0.1:8787').replace(/\/$/, '');
      const nativeUrl = `vxp://pair?token=${encodeURIComponent(value)}&server=${encodeURIComponent(server)}`;
      return json(response, 200, { token: value, url: nativeUrl, expires_at: Math.floor(expires_at / 1000) });
    }
    if (route === '/api/pairing/complete' && request.method === 'POST') {
      const input = await body(request); if (!pairing.has(input.token) || pairing.get(input.token) < Date.now()) return error(response, 400, 'El token de emparejamiento es inválido o expiró');
      const role = input.role || 'secondary';
      if (!['primary', 'secondary'].includes(role)) return error(response, 400, 'El rol de conexión debe ser primary o secondary');
      pairing.delete(input.token); const deviceToken = token(); const device = { id: id('device'), name: input.name, role, token: deviceToken, revoked: false, created_at: Date.now() }; devices.set(device.id, device);
      return json(response, 200, { id: device.id, name: device.name, role: device.role, token: device.token });
    }
    if (route === '/api/devices' && request.method === 'GET') { requireRole(user, ['admin']); return json(response, 200, [...devices.values()].filter((item) => !item.revoked).map(({ token: _token, ...item }) => ({ ...item, created_at: Math.floor(item.created_at / 1000), last_seen_at: null }))); }
    const deviceMatch = route.match(/^\/api\/devices\/([^/]+)$/);
    if (deviceMatch && request.method === 'DELETE') {
      requireRole(user, ['admin']); const device = devices.get(deviceMatch[1]); if (!device) return error(response, 404, 'Recurso no encontrado');
      device.revoked = true;
      for (const [sessionToken, session] of sessions) if (session.deviceId === device.id) sessions.delete(sessionToken);
      return json(response, 204, {});
    }
    if (route === '/api/users' && request.method === 'GET') { requireRole(user, ['admin']); return json(response, 200, users.map(publicUser)); }
    if (route === '/api/users' && request.method === 'POST') {
      requireRole(user, ['admin']); const input = await body(request); if (String(input.password || '').length < 12) return error(response, 400, 'La contraseña debe tener al menos 12 caracteres');
      const created = { id: id('user'), username: input.username, passwordHash: hash(input.password), role: input.role }; users.push(created); return json(response, 201, publicUser(created));
    }
    return error(response, 404, 'Ruta no encontrada');
  } catch (cause) {
    return error(response, cause.status || 400, cause.message || 'Error de demostración');
  }
});

server.listen(port, '0.0.0.0', () => console.log(`VXP development API listening on 0.0.0.0:${port} (demo only)`));
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => server.close(() => process.exit(0)));
