#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
BIN=${VXP_DESKTOP_BIN:-"$ROOT/target/release/vxp-desktop"}
PRIMARY_PORT=${PRIMARY_PORT:-18787}
SECONDARY_PORT=${SECONDARY_PORT:-15174}
ARTIFACTS="$ROOT/artifacts"
ISOLATED=$(mktemp -d "${TMPDIR:-/tmp}/vxp-desktop-linux-XXXXXX")
PRIMARY_PID=""
SECONDARY_PID=""
STARTED_PID=""

if [[ ! -x "$BIN" ]]; then
  echo "No existe el ejecutable portable: $BIN" >&2
  exit 1
fi
mkdir -p "$ARTIFACTS"

start_desktop() {
  local log=$1
  shift
  if [[ ${VXP_APPIMAGE:-0} == 1 ]]; then
    setsid dbus-run-session -- xvfb-run -a "$BIN" --appimage-extract-and-run "$@" >"$log" 2>&1 &
  elif [[ ${VXP_USE_XVFB:-0} == 1 ]]; then
    setsid dbus-run-session -- xvfb-run -a "$BIN" "$@" >"$log" 2>&1 &
  else
    setsid "$BIN" "$@" >"$log" 2>&1 &
  fi
  STARTED_PID=$!
}

cleanup() {
  local pid
  for pid in "$SECONDARY_PID" "$PRIMARY_PID"; do
    if [[ -n "$pid" ]]; then
      kill -- "-$pid" 2>/dev/null || kill "$pid" 2>/dev/null || true
    fi
  done
  for pid in "$SECONDARY_PID" "$PRIMARY_PID"; do
    if [[ -n "$pid" ]]; then
      wait "$pid" 2>/dev/null || true
    fi
  done
  for name in primary secondary; do
    if [[ -f "$ISOLATED/$name.log" ]]; then
      cp "$ISOLATED/$name.log" "$ARTIFACTS/desktop-$name.log" 2>/dev/null || true
    fi
  done
  rm -rf "$ISOLATED"
}
trap cleanup EXIT

PRIMARY_URL="http://127.0.0.1:$PRIMARY_PORT"
SECONDARY_URL="http://127.0.0.1:$SECONDARY_PORT"
PRIMARY_DATA="$ISOLATED/primary-data"
SECONDARY_DATA="$ISOLATED/secondary-data"

start_desktop "$ISOLATED/primary.log" \
  --role primary --listen "127.0.0.1:$PRIMARY_PORT" --data-dir "$PRIMARY_DATA"
PRIMARY_PID=$STARTED_PID
start_desktop "$ISOLATED/secondary.log" \
  --role secondary --listen "127.0.0.1:$SECONDARY_PORT" \
  --server-url "$PRIMARY_URL" --data-dir "$SECONDARY_DATA"
SECONDARY_PID=$STARTED_PID

export PRIMARY_URL SECONDARY_URL PRIMARY_DATA SECONDARY_DATA
export PRIMARY_PID SECONDARY_PID ARTIFACTS
export VXP_DESKTOP_BIN="$BIN"

node --input-type=module <<'JS'
import { writeFileSync } from 'node:fs';
import { existsSync } from 'node:fs';

const primary = process.env.PRIMARY_URL;
const secondary = process.env.SECONDARY_URL;
const primaryData = process.env.PRIMARY_DATA;
const secondaryData = process.env.SECONDARY_DATA;
const artifacts = process.env.ARTIFACTS;

function assert(condition, message) {
  if (!condition) throw new Error(message);
}

async function waitFor(url) {
  let lastError = 'sin respuesta';
  for (let attempt = 0; attempt < 120; attempt += 1) {
    try {
      const response = await fetch(url);
      if (response.ok) return response;
      lastError = `HTTP ${response.status}`;
    } catch (error) {
      lastError = String(error);
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error(`No respondió ${url}: ${lastError}`);
}

async function request(base, path, { method = 'GET', token, body } = {}) {
  const headers = {};
  if (token) headers.Authorization = `Bearer ${token}`;
  if (body !== undefined) headers['Content-Type'] = 'application/json';
  const response = await fetch(`${base}${path}`, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await response.text();
  let data = null;
  if (text) {
    try { data = JSON.parse(text); } catch { data = text; }
  }
  return {
    status: response.status,
    data,
    text,
    url: response.url,
    headers: Object.fromEntries(response.headers.entries()),
  };
}

function expectStatus(result, expected, label) {
  assert(result.status === expected, `${label}: HTTP ${result.status}; se esperaba ${expected}. ${result.text}`);
}

await Promise.all([
  waitFor(`${primary}/healthz`),
  waitFor(`${secondary}/healthz`),
  waitFor(`${primary}/`),
  waitFor(`${secondary}/`),
]);

for (const base of [primary, secondary]) {
  // Desktop launches only its server launcher; the same PWA is served for the
  // external browser. No marker, HTML rewrite or route allowlist is part of this contract.
  const appPage = await request(base, '/');
  expectStatus(appPage, 200, `página común de ${base}`);
  assert(appPage.text.length > 0, `página común vacía en ${base}`);

  for (const path of ['/usuarios', '/usuarios.html', '/ventas', '/reportes']) {
    expectStatus(await request(base, path), 200, `ruta web ${base}${path}`);
  }
  for (const asset of [
    '/icon-192.png', '/icon-512.png', '/favicon.svg',
    '/sw.js', '/manifest.webmanifest', '/spa.html',
  ]) {
    const result = await request(base, asset);
    expectStatus(result, 200, `asset PWA ${base}${asset}`);
    assert(result.text.length > 0, `asset PWA vacío ${base}${asset}`);
  }
}

const initialStatus = await request(primary, '/api/auth/status');
expectStatus(initialStatus, 200, 'estado inicial');
assert(initialStatus.data.needs_setup === false, 'la base nueva no creó el Admin técnico');
assert(initialStatus.data.needs_owner_setup === true, 'falta el alta separada del Jefe');
const loginAdmin = await request(primary, '/api/auth/login', {
  method: 'POST',
  body: { username: 'admin', password: '910409' },
});
expectStatus(loginAdmin, 200, 'acceso Admin de fábrica');
const adminToken = loginAdmin.data.token;
assert(typeof adminToken === 'string' && adminToken.length > 0, 'no se creó la sesión admin');
const ownerSetup = await request(primary, '/api/auth/owner-setup', {
  method: 'POST',
  body: {
    admin_username: 'admin', admin_password: '910409',
    username: 'jefe-desktop', password: '123456', password_confirmation: '123456',
  },
});
expectStatus(ownerSetup, 201, 'alta separada del Jefe');
assert(ownerSetup.data.user.role === 'jefe', 'owner-setup no creó una cuenta Jefe separada');
const jefeToken = ownerSetup.data.token;
assert(typeof jefeToken === 'string' && jefeToken.length > 0, 'no se creó la sesión Jefe');
const configuredStatus = await request(primary, '/api/auth/status');
assert(configuredStatus.data.needs_owner_setup === false, 'el Jefe quedó pendiente después de owner-setup');

const product = await request(primary, '/api/products', {
  method: 'POST', token: jefeToken,
  body: {
    sku: 'DESKTOP-1', name: 'Producto Desktop', price_cents: 1250,
    stock_on_hand_milesimas: 4000, low_stock_threshold_milesimas: 1000,
  },
});
expectStatus(product, 201, 'creación de producto comercial');

async function createUser(username, password, role, permissions, actorToken = adminToken) {
  const result = await request(primary, '/api/users', {
    method: 'POST', token: actorToken,
    body: { username, password, role, ...(permissions ? { permissions } : {}) },
  });
  expectStatus(result, 201, `crear ${username}`);
  return result.data;
}

await createUser('operador-desktop', '1234', 'vendedor', undefined, jefeToken);
const restrictedAdmin = await createUser('admin-sin-panel', '123456', 'admin', ['sales']);
assert(restrictedAdmin.role === 'admin', 'el usuario de prueba perdió el rol admin');
assert(!restrictedAdmin.permissions.includes('administration'), 'el usuario de prueba recibió administration');

async function login(username, password) {
  const result = await request(primary, '/api/auth/login', {
    method: 'POST', body: { username, password },
  });
  expectStatus(result, 200, `acceso de ${username}`);
  return result.data.token;
}
const operatorToken = await login('operador-desktop', '1234');
const restrictedToken = await login('admin-sin-panel', '123456');

for (const base of [primary, secondary]) {
  for (const token of [operatorToken, restrictedToken]) {
    // La sesión y los recursos compartidos con otros clientes no exigen
    // administration. Las funciones administrativas sí deben seguir dando 403.
    const limitedMe = await request(base, '/api/me', { token });
    expectStatus(limitedMe, 200, `${base}/api/me para un usuario autenticado`);
    assert(!limitedMe.data.permissions.includes('administration'), `la sesión ${base} ganó administration`);
    expectStatus(await request(base, '/api/users', { token }), 403, `${base}/api/users sin administration`);
    expectStatus(await request(base, '/api/audit', { token }), 403, `${base}/api/audit sin administration`);
    expectStatus(await request(base, '/api/backup', { token }), 403, `${base}/api/backup sin administration`);
    expectStatus(await request(base, '/api/branches', { token }), 200, `${base}/api/branches compartido`);
    expectStatus(await request(base, '/api/settings', { token }), 200, `${base}/api/settings compartido`);
  }
  for (const path of [
    '/api/products', '/api/sales', '/api/sync/changes?since=0', '/api/audit',
    '/api/backup', '/ventas', '/ventas.html', '/reportes', '/reportes.html',
    '/productos.html', '/sw.js', '/manifest.webmanifest', '/spa.html',
  ]) {
    expectStatus(await request(base, path, { token: adminToken }), 200, `${base}${path} disponible`);
  }
  const sharedProducts = await request(base, '/api/products', { token: adminToken });
  expectStatus(sharedProducts, 200, `productos mediante ${base}`);
  assert(sharedProducts.data.some((item) => item.sku === 'DESKTOP-1'), `la secundaria no compartió el producto en ${base}`);
}

for (const base of [primary, secondary]) {
  const me = await request(base, '/api/me', { token: adminToken });
  expectStatus(me, 200, `contrato de sesión de ${base}`);
  assert(me.data.active === true, 'la API no confirmó que el usuario está activo');
  assert(Array.isArray(me.data.permissions) && me.data.permissions.includes('administration'), 'la API no devolvió el permiso administration');
}

const status = await request(secondary, '/api/auth/status');
expectStatus(status, 200, 'estado compartido');
assert(status.data.needs_setup === false, 'la secundaria no compartió la configuración de la primaria');
assert(status.data.needs_owner_setup === false, 'la secundaria no compartió el alta del Jefe');
const users = await request(secondary, '/api/users', { token: adminToken });
expectStatus(users, 200, 'usuarios mediante secundaria');
assert(Array.isArray(users.data), 'la respuesta de usuarios no es un array');
assert(users.data.some((user) => user.username === 'operador-desktop'), 'la secundaria no vio el usuario creado');
const jefeUsers = await request(secondary, '/api/users?limit=50&offset=0', { token: jefeToken });
expectStatus(jefeUsers, 200, 'lista de usuarios para Jefe');
assert(!jefeUsers.data.some((user) => user.username === 'admin'), 'Jefe recibió la cuenta bootstrap admin');
assert(jefeUsers.data.some((user) => user.username === 'admin-sin-panel'), 'Jefe perdió otra cuenta Admin');
const pagedUsers = await request(secondary, '/api/users?limit=1&offset=0', { token: adminToken });
expectStatus(pagedUsers, 200, 'paginación de usuarios mediante secundaria');
assert(pagedUsers.data.length === 1, 'la paginación de la secundaria no devolvió una página');
assert(Number(pagedUsers.headers['x-total-count']) >= users.data.length, 'la secundaria perdió X-Total-Count');
assert(pagedUsers.headers['x-limit'] === '1' && pagedUsers.headers['x-offset'] === '0', 'la secundaria perdió las cabeceras de paginación');
const settings = await request(secondary, '/api/settings', { token: adminToken });
expectStatus(settings, 200, 'ajustes mediante secundaria');
assert(typeof settings.data.currency === 'string', 'la secundaria no leyó los ajustes');
assert(existsSync(primaryData), 'la primaria no creó su directorio de datos');
assert(!existsSync(secondaryData), 'la secundaria creó SQLite o caché en su directorio local');

const evidence = {
  executable: process.env.VXP_DESKTOP_BIN || 'vxp-desktop',
  portable: true,
  platform: 'linux',
  scope: 'Launcher del servidor; PWA externa para Desktop y APIs para clientes móviles',
  primary: { url: primary, health: 'ok', webUi: 'ok', commercialRoutesAvailable: true },
  secondary: {
    url: secondary,
    healthProxy: 'ok',
    webUi: 'ok',
    sharedUser: 'operador-desktop',
    sharedAuthentication: true,
    sharedSettings: true,
    administrationRequiredForUsersAuditAndBackup: true,
    sessionBranchesAndSettingsAvailableToAuthenticatedUsers: true,
    roleAloneIsNotEnough: true,
    commercialWebAvailable: true,
    commercialApiAvailable: true,
    pwaAssetsAvailable: true,
    sharedCommercialProduct: 'DESKTOP-1',
    localDatabaseCreated: false,
    proxyAssets: true,
  },
  trayValidation: 'Requiere revisión manual del menú derecho en Linux; no lo certifica este smoke HTTP',
};
writeFileSync(`${artifacts}/desktop-smoke.json`, `${JSON.stringify(evidence, null, 2)}\n`);
console.log('Desktop Linux smoke test OK: servidor completo y datos comerciales compartidos; secundaria sin SQLite local');
JS
