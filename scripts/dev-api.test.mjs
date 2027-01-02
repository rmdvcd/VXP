import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import net from 'node:net';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

async function availablePort() {
  const server = net.createServer();
  server.listen(0, '127.0.0.1');
  await once(server, 'listening');
  const { port } = server.address();
  await new Promise((resolve) => server.close(resolve));
  return port;
}

async function startDemo(t) {
  const port = await availablePort();
  const child = spawn(process.execPath, ['scripts/dev-api.mjs'], {
    cwd: root,
    env: { ...process.env, PORT: String(port) },
    stdio: ['ignore', 'pipe', 'pipe']
  });
  let output = '';
  child.stdout.on('data', (chunk) => { output += chunk; });
  child.stderr.on('data', (chunk) => { output += chunk; });
  await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => reject(new Error(`La demo no arrancó: ${output}`)), 5000);
    const check = () => {
      if (output.includes('development API listening')) {
        clearTimeout(timeout);
        resolve();
      }
    };
    child.stdout.on('data', check);
    child.once('exit', (code) => {
      clearTimeout(timeout);
      reject(new Error(`La demo terminó con ${code}: ${output}`));
    });
    check();
  });
  t.after(async () => {
    if (child.exitCode === null && child.signalCode === null) {
      child.kill('SIGTERM');
      await once(child, 'exit');
    }
  });
  const base = `http://127.0.0.1:${port}`;
  return async function call(method, route, body, token, branch) {
    const response = await fetch(`${base}${route}`, {
      method,
      headers: {
        ...(body === undefined ? {} : { 'content-type': 'application/json' }),
        ...(token ? { authorization: `Bearer ${token}` } : {}),
        ...(branch ? { 'x-branch-id': branch } : {})
      },
      body: body === undefined ? undefined : JSON.stringify(body)
    });
    const text = await response.text();
    let data;
    try { data = text ? JSON.parse(text) : null; } catch { data = text; }
    return { status: response.status, data };
  };
}

async function setupAdmin(call) {
  const response = await call('POST', '/api/auth/setup', { username: 'admin', password: '910409' });
  assert.equal(response.status, 201, JSON.stringify(response));
  return response.data;
}

function commercialOnly(backup, users = []) {
  return {
    ...backup,
    users,
    branches: backup.branches.filter((branch) => branch.id === 'main'),
    products: [], sales: [], customers: [], stock_movements: [], reservations: [], transfers: [],
    reservation_consumptions: [], business_records: [], audit_events: [], operation_receipts: []
  };
}

test('restaurar sin cuentas conserva asignaciones y limita la exportación de Jefe', async (t) => {
  const call = await startDemo(t);
  const adminSession = await setupAdmin(call);
  const admin = adminSession.token;
  const adminId = adminSession.user.id;
  let response = await call('POST', '/api/auth/owner-setup', {
    admin_username: 'admin', admin_password: '910409', username: 'jefe-test',
    password: '123456', password_confirmation: '123456'
  });
  assert.equal(response.status, 201, JSON.stringify(response));
  const jefe = response.data.token;
  response = await call('POST', '/api/branches', { name: 'Sucursal conservada' }, admin);
  assert.equal(response.status, 201, JSON.stringify(response));
  const branch2 = response.data.id;
  response = await call('PUT', `/api/users/${adminId}/branches`, { branch_ids: ['main', branch2] }, admin);
  assert.equal(response.status, 204, JSON.stringify(response));
  response = await call('POST', '/api/users', { username: 'empleado-test', password: '1234', role: 'vendedor' }, admin);
  assert.equal(response.status, 201, JSON.stringify(response));
  const employee = response.data;
  response = await call('PUT', `/api/users/${employee.id}/branches`, { branch_ids: ['main', branch2] }, admin);
  assert.equal(response.status, 204, JSON.stringify(response));

  const backup = (await call('GET', '/api/backup', undefined, admin)).data;
  const adminBackup = backup.users.find((user) => user.id === adminId);
  assert.ok(adminBackup.password_hash);
  assert.deepEqual(new Set(adminBackup.branch_ids), new Set(['main', branch2]));
  response = await call('POST', '/api/backup/restore', commercialOnly(backup), admin, 'main');
  assert.equal(response.status, 200, JSON.stringify(response));
  const users = (await call('GET', '/api/users', undefined, admin)).data;
  for (const id of [adminId, employee.id]) {
    const user = users.find((item) => item.id === id);
    assert.deepEqual(new Set(user.branch_ids), new Set(['main', branch2]));
  }
  const branchList = (await call('GET', '/api/branches', undefined, admin)).data;
  assert.ok(branchList.branches.some((branch) => branch.id === branch2));

  for (const method of ['GET', 'POST']) {
    const jefeBackup = await call(method, '/api/backup', undefined, jefe);
    assert.equal(jefeBackup.status, 200, JSON.stringify(jefeBackup));
    assert.deepEqual(jefeBackup.data.users, []);
    assert.deepEqual(jefeBackup.data.operation_receipts, []);
    assert.equal(JSON.stringify(jefeBackup.data).includes('password_hash'), false);
  }
  response = await call('POST', '/api/backup/restore', commercialOnly(backup, backup.users), jefe, 'main');
  assert.equal(response.status, 403, JSON.stringify(response));
  assert.equal((await call('GET', '/api/me', undefined, admin)).status, 200);
  assert.equal((await call('GET', '/api/me', undefined, jefe)).status, 200);
});

test('la lista oculta sólo el Admin bootstrap para actores no Admin', async (t) => {
  const call = await startDemo(t);
  const adminSession = await setupAdmin(call);
  const admin = adminSession.token;
  const otherAdmin = await call('POST', '/api/users', {
    username: 'admin-secundario', password: '123456', role: 'admin'
  }, admin);
  assert.equal(otherAdmin.status, 201, JSON.stringify(otherAdmin));
  const owner = await call('POST', '/api/auth/owner-setup', {
    admin_username: 'admin', admin_password: '910409', username: 'jefe-test',
    password: '123456', password_confirmation: '123456'
  });
  assert.equal(owner.status, 201, JSON.stringify(owner));
  const jefe = owner.data.token;

  const visible = await call('GET', '/api/users?limit=50&offset=0', undefined, jefe);
  assert.equal(visible.status, 200, JSON.stringify(visible));
  assert.equal(visible.data.some((user) => user.username === 'admin'), false);
  assert.equal(visible.data.some((user) => user.username === 'admin-secundario'), true);
  assert.equal(visible.data.some((user) => user.username === 'jefe-test'), true);

  const developer = await call('GET', '/api/users', undefined, admin);
  assert.equal(developer.status, 200, JSON.stringify(developer));
  assert.equal(developer.data.some((user) => user.username === 'admin'), true);
});

test('sync conserva movimientos activos y limita registros operativos por capacidad', async (t) => {
  const call = await startDemo(t);
  const adminSession = await setupAdmin(call);
  const admin = adminSession.token;
  const adminId = adminSession.user.id;
  const branches = (await call('GET', '/api/branches', undefined, admin)).data.branches;
  const branch2 = branches.find((branch) => branch.id !== 'main').id;
  let response = await call('PUT', `/api/users/${adminId}/branches`, { branch_ids: ['main', branch2] }, admin);
  assert.equal(response.status, 204, JSON.stringify(response));
  response = await call('POST', '/api/auth/owner-setup', {
    admin_username: 'admin', admin_password: '910409', username: 'jefe-test',
    password: '123456', password_confirmation: '123456'
  });
  assert.equal(response.status, 201, JSON.stringify(response));
  const jefe = response.data.token;
  const products = (await call('GET', '/api/products', undefined, admin)).data.items;
  response = await call('POST', '/api/products', {
    sku: 'MOV-OLD', name: 'Movimiento antiguo', category: 'Prueba',
    price_cents: 100, stock_on_hand_milesimas: 1000,
    low_stock_threshold_milesimas: 0, expected_revision: 0
  }, admin, 'main');
  assert.equal(response.status, 201, JSON.stringify(response));
  const createdProduct = response.data;
  response = await call('POST', `/api/products/${createdProduct.id}/stock`, {
    delta_milesimas: 1, reason: 'Movimiento antiguo', expected_revision: createdProduct.revision
  }, admin, 'main');
  assert.equal(response.status, 200, JSON.stringify(response));
  response = await call('POST', '/api/business', {
    module: 'contabilidad', id: 'cuenta-prueba', branch_id: 'main',
    data: { code: '100', name: 'Caja' }
  }, admin, 'main');
  assert.equal(response.status, 201, JSON.stringify(response));

  const all = await call('GET', '/api/sync/changes?all_now=true', undefined, admin, 'main');
  assert.equal(all.status, 200, JSON.stringify(all));
  assert.ok(all.data.stock_movements.length > 0);
  assert.deepEqual(all.data.business_records.map((record) => record.id), ['cuenta-prueba']);
  const since = Date.now() + 60_000;
  const incremental = await call('GET', `/api/sync/changes?since=${since}`, undefined, admin, 'main');
  assert.deepEqual(incremental.data.stock_movements.length > 0, true);
  assert.deepEqual(incremental.data.business_records, []);

  const auditor = await call('POST', '/api/users', {
    username: 'auditor-test', password: '1234', role: 'auditor',
    capabilities: ['panel_read', 'audit_read']
  }, admin);
  assert.equal(auditor.status, 201, JSON.stringify(auditor));
  const auditorLogin = await call('POST', '/api/auth/login', { username: 'auditor-test', password: '1234' });
  assert.equal(auditorLogin.status, 200, JSON.stringify(auditorLogin));
  const auditorSync = await call('GET', '/api/sync/changes?all_now=true', undefined, auditorLogin.data.token, 'main');
  assert.equal(auditorSync.status, 200, JSON.stringify(auditorSync));
  assert.deepEqual(auditorSync.data.business_records, []);
  assert.deepEqual(auditorSync.data.stock_movements, []);
  assert.deepEqual(auditorSync.data.sales, []);
});

test('importar cuentas conserva al actuante omitido y sus asignaciones', async (t) => {
  const call = await startDemo(t);
  const adminSession = await setupAdmin(call);
  const admin = adminSession.token;
  const adminId = adminSession.user.id;
  let response = await call('POST', '/api/branches', { name: 'Sucursal del actuante' }, admin);
  assert.equal(response.status, 201, JSON.stringify(response));
  const branch2 = response.data.id;
  response = await call('PUT', `/api/users/${adminId}/branches`, { branch_ids: ['main', branch2] }, admin);
  assert.equal(response.status, 204, JSON.stringify(response));
  response = await call('POST', '/api/users', { username: 'empleado-test', password: '1234', role: 'vendedor' }, admin);
  assert.equal(response.status, 201, JSON.stringify(response));
  const employee = response.data;
  response = await call('PUT', `/api/users/${employee.id}/branches`, { branch_ids: ['main', branch2] }, admin);
  assert.equal(response.status, 204, JSON.stringify(response));

  const backup = (await call('GET', '/api/backup', undefined, admin)).data;
  const adminBackup = backup.users.find((user) => user.id === adminId);
  const importedAdmin = {
    ...adminBackup,
    id: 'user-imported-admin',
    username: 'nuevo-admin',
    branch_ids: ['main'],
    permission_overrides: null
  };
  response = await call('POST', '/api/backup/restore', commercialOnly(backup, [importedAdmin]), admin, 'main');
  assert.equal(response.status, 200, JSON.stringify(response));
  const users = (await call('GET', '/api/users', undefined, admin)).data;
  assert.deepEqual(users.map((user) => user.username).sort(), ['admin', 'nuevo-admin']);
  assert.deepEqual(new Set(users.find((user) => user.id === adminId).branch_ids), new Set(['main', branch2]));
  assert.deepEqual(users.find((user) => user.username === 'nuevo-admin').branch_ids, ['main']);
  assert.ok((await call('GET', '/api/branches', undefined, admin)).data.branches.some((branch) => branch.id === branch2));
  assert.equal((await call('GET', '/api/me', undefined, admin)).status, 200);
  const newLogin = await call('POST', '/api/auth/login', { username: 'nuevo-admin', password: '910409' });
  assert.equal(newLogin.status, 200, JSON.stringify(newLogin));
});

test('importar cuentas conserva la sesión Admin y elimina las demás', async (t) => {
  const call = await startDemo(t);
  const adminSession = await setupAdmin(call);
  const admin = adminSession.token;
  const adminId = adminSession.user.id;
  let response = await call('POST', '/api/auth/owner-setup', {
    admin_username: 'admin', admin_password: '910409', username: 'jefe-test',
    password: '123456', password_confirmation: '123456'
  });
  assert.equal(response.status, 201, JSON.stringify(response));
  const jefe = response.data.token;
  const backup = (await call('GET', '/api/backup', undefined, admin)).data;
  const adminBackup = backup.users.find((user) => user.id === adminId);
  assert.ok(adminBackup);
  const imported = commercialOnly(backup, [{ ...adminBackup, branch_ids: ['main'] }]);
  response = await call('POST', '/api/backup/restore', imported, admin, 'main');
  assert.equal(response.status, 200, JSON.stringify(response));
  const users = await call('GET', '/api/users', undefined, admin);
  assert.equal(users.status, 200, JSON.stringify(users));
  assert.deepEqual(users.data.map((user) => user.username), ['admin']);
  assert.equal((await call('GET', '/api/me', undefined, admin)).status, 200);
  assert.equal((await call('GET', '/api/me', undefined, jefe)).status, 401);

  const currentBackup = (await call('GET', '/api/backup', undefined, admin)).data;
  const demotedAdmin = { ...currentBackup.users[0], role: 'jefe', branch_ids: ['main'] };
  response = await call('POST', '/api/backup/restore', commercialOnly(currentBackup, [demotedAdmin]), admin, 'main');
  assert.equal(response.status, 409, JSON.stringify(response));
  assert.equal((await call('GET', '/api/me', undefined, admin)).status, 200);
});
