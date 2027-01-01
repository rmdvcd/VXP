#!/usr/bin/env node
// Seed de demostración de aproximadamente dos años para VXP.
//
// Generar un respaldo sin tocar una API:
//   node scripts/seed-demo.mjs --output artifacts/vxp-demo-2years.json
//
// Cargar una API limpia (demo Node o servidor Rust/SQLite):
//   VXP_API_URL=http://127.0.0.1:8787 node scripts/seed-demo.mjs --apply --replace
//
// La restauración reemplaza productos, ventas, contactos, sucursales y ajustes;
// los usuarios y sesiones existentes se conservan según el formato del respaldo.
// Usa --replace solamente en una demo.

import crypto from 'node:crypto';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  DEFAULT_SECONDARY_COUNT,
  DEFAULT_SEED_DAYS,
  DEMO_PASSWORD,
  LEGACY_ROLE_CAPABILITIES,
  buildSeedBackup
} from './seed-data.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const BASE = (process.env.VXP_API_URL || 'http://127.0.0.1:8787').replace(/\/$/, '');
const BOOTSTRAP_ADMIN_USER = 'admin';
const BOOTSTRAP_ADMIN_PIN = '910409';
const ADMIN_USER = process.env.VXP_SEED_USER || BOOTSTRAP_ADMIN_USER;
const ADMIN_PASSWORD = process.env.VXP_SEED_PASSWORD || BOOTSTRAP_ADMIN_PIN;
const OWNER_USER = process.env.VXP_SEED_OWNER_USER || 'jefe-demo';
const OWNER_PASSWORD = process.env.VXP_SEED_OWNER_PASSWORD || '123456';
const DEMO_PASSWORD_VALUE = process.env.VXP_SEED_DEMO_PASSWORD || DEMO_PASSWORD;
let token = '';

function usage() {
  return `Uso: node scripts/seed-demo.mjs [opciones]\n\n` +
    `  --output <archivo>       Escribe el Backup JSON (predeterminado: artifacts/vxp-demo-2years.json)\n` +
    `  --apply                  Aplica el respaldo a VXP_API_URL\n` +
    `  --replace                Permite reemplazar datos comerciales existentes\n` +
    `  --days <n>               Días de historial (predeterminado: ${DEFAULT_SEED_DAYS})\n` +
    `  --secondary-count <n>    Instancias y usuarios secundarios demo (predeterminado: ${DEFAULT_SECONDARY_COUNT})\n` +
    `  --now <ISO>              Fecha de referencia para pruebas reproducibles\n` +
    `  --generate-only          No contactar la API; equivalente a no usar --apply\n` +
    `  --help                   Muestra esta ayuda\n\n` +
    `Variables: VXP_API_URL, VXP_SEED_USER, VXP_SEED_PASSWORD, VXP_SEED_OWNER_USER, VXP_SEED_OWNER_PASSWORD,\n` +
    `VXP_SEED_DEMO_PASSWORD (PIN comercial de 4 dígitos), VXP_SEED_TOKEN, VXP_SEED_OUTPUT, VXP_SEED_DAYS,\n` +
    `VXP_SEED_SECONDARY_COUNT, VXP_SEED_NOW.`;
}

function parseArguments(arguments_) {
  const options = {
    output: process.env.VXP_SEED_OUTPUT || path.join(root, 'artifacts/vxp-demo-2years.json'),
    apply: process.env.VXP_SEED_APPLY === '1',
    replace: process.env.VXP_SEED_REPLACE === '1',
    days: Number(process.env.VXP_SEED_DAYS || DEFAULT_SEED_DAYS),
    secondaryCount: Number(process.env.VXP_SEED_SECONDARY_COUNT || DEFAULT_SECONDARY_COUNT),
    now: process.env.VXP_SEED_NOW || new Date()
  };
  for (let index = 0; index < arguments_.length; index += 1) {
    const argument = arguments_[index];
    if (argument === '--help' || argument === '-h') return { help: true };
    if (argument === '--apply') { options.apply = true; continue; }
    if (argument === '--replace') { options.replace = true; continue; }
    if (argument === '--generate-only') { options.apply = false; continue; }
    const [name, inlineValue] = argument.split('=', 2);
    const value = inlineValue ?? arguments_[++index];
    if (value === undefined) throw new Error(`${name} necesita un valor`);
    if (name === '--output') options.output = path.resolve(value);
    else if (name === '--days') options.days = Number(value);
    else if (name === '--secondary-count') options.secondaryCount = Number(value);
    else if (name === '--now') options.now = new Date(value);
    else throw new Error(`Opción no reconocida: ${name}`);
  }
  return options;
}

async function call(method, route, body, options = {}) {
  const headers = { 'Content-Type': 'application/json' };
  const auth = options.token !== undefined ? options.token : token;
  if (auth) headers.Authorization = `Bearer ${auth}`;
  if (options.key) headers['Idempotency-Key'] = options.key;
  const response = await fetch(`${BASE}${route}`, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body)
  });
  if (response.status === 204) return null;
  const text = await response.text();
  let data = text;
  try { data = text ? JSON.parse(text) : null; } catch { /* Se conserva el texto. */ }
  if (!response.ok) throw new Error(`${method} ${route} -> ${response.status}: ${text}`);
  return data;
}

async function ensureOwnerSetup(adminUsername = ADMIN_USER, adminPassword = ADMIN_PASSWORD) {
  const status = await call('GET', '/api/auth/status', undefined, { token: '' });
  if (status.needs_owner_setup !== true) return false;
  if (!/^\d{6}$/.test(OWNER_PASSWORD)) {
    throw new Error('VXP_SEED_OWNER_PASSWORD debe ser un PIN de 6 dígitos');
  }
  const emptyBase = status.needs_setup === true;
  await call('POST', '/api/auth/owner-setup', {
    admin_username: emptyBase ? BOOTSTRAP_ADMIN_USER : adminUsername,
    admin_password: emptyBase ? BOOTSTRAP_ADMIN_PIN : adminPassword,
    username: OWNER_USER,
    password: OWNER_PASSWORD,
    password_confirmation: OWNER_PASSWORD
  }, { token: '' });
  return true;
}

async function validateBootstrapAdmin(bootstrap) {
  const me = await call('GET', '/api/me', undefined, { token: bootstrap });
  if (me.role !== 'admin' || me.active === false) {
    throw new Error('VXP_SEED_TOKEN debe ser una sesión activa de una cuenta Admin técnica');
  }
  return me;
}

async function ensureAdminToken() {
  const status = await call('GET', '/api/auth/status', undefined, { token: '' });
  if (status.needs_setup) {
    if (ADMIN_USER !== BOOTSTRAP_ADMIN_USER || ADMIN_PASSWORD !== BOOTSTRAP_ADMIN_PIN) {
      throw new Error('Una base vacía debe crear el Admin inicial admin/910409; no uses credenciales personalizadas para el bootstrap');
    }
    // owner-setup crea el Admin técnico y el Jefe en la misma operación de
    // arranque; después se obtiene una sesión Admin para restaurar usuarios.
    await ensureOwnerSetup(BOOTSTRAP_ADMIN_USER, BOOTSTRAP_ADMIN_PIN);
    const admin = await call('POST', '/api/auth/login', {
      username: BOOTSTRAP_ADMIN_USER,
      password: BOOTSTRAP_ADMIN_PIN
    }, { token: '' });
    return admin.token;
  }

  let logged;
  try {
    logged = await call('POST', '/api/auth/login', {
      username: ADMIN_USER,
      password: ADMIN_PASSWORD
    }, { token: '' });
  } catch (error) {
    const bootstrap = process.env.VXP_SEED_TOKEN;
    if (!bootstrap) {
      throw new Error(`No se pudo iniciar sesión como ${ADMIN_USER}. Define VXP_SEED_PASSWORD con sus credenciales actuales o VXP_SEED_TOKEN de una sesión Admin`);
    }
    const me = await validateBootstrapAdmin(bootstrap);
    const users = await call('GET', '/api/users', undefined, { token: bootstrap });
    if (!users.some((user) => user.username === ADMIN_USER)) {
      // El token validado es Admin; crear otra cuenta técnica no convierte a
      // Jefe ni reutiliza la cuenta del dueño del negocio.
      await call('POST', '/api/users', {
        username: ADMIN_USER,
        password: ADMIN_PASSWORD,
        role: 'admin'
      }, { token: bootstrap });
      const created = await call('POST', '/api/auth/login', {
        username: ADMIN_USER,
        password: ADMIN_PASSWORD
      }, { token: '' });
      await ensureOwnerSetup(ADMIN_USER, ADMIN_PASSWORD);
      return created.token;
    }
    if (status.needs_owner_setup === true) {
      if (!process.env.VXP_SEED_PASSWORD) {
        throw new Error(`Falta crear el Jefe separado. Define VXP_SEED_PASSWORD con el PIN actual de ${me.username}; VXP_SEED_TOKEN por sí solo no puede autorizar owner-setup`);
      }
      const adminUsername = users.some((user) => user.username === ADMIN_USER) ? ADMIN_USER : me.username;
      await ensureOwnerSetup(adminUsername, ADMIN_PASSWORD);
    }
    // Si el Jefe ya existe, una sesión Admin válida basta para restaurar.
    return bootstrap;
  }
  await ensureOwnerSetup(ADMIN_USER, ADMIN_PASSWORD);
  return logged.token;
}

function apiDemoUser(user) {
  const role = ({ manager: 'supervisor', operator: 'vendedor', reader: 'auditor' })[user.role] || user.role;
  const digits = role === 'admin' || role === 'jefe' ? 6 : 4;
  if (!new RegExp(`^\\d{${digits}}$`).test(user.password || '')) {
    throw new Error(`El PIN demo de ${user.username} debe tener ${digits} dígitos`);
  }
  return { ...user, role, password: user.password };
}

async function createMissingUsers(users) {
  const existingUsers = await call('GET', '/api/users');
  let created = 0;
  for (const user of users) {
    if (existingUsers.some((item) => item.username === user.username)) continue;
    const apiUser = apiDemoUser(user);
    await call('POST', '/api/users', apiUser);
    existingUsers.push({ id: user.username, username: user.username, role: apiUser.role });
    created += 1;
  }
  return created;
}

async function assertCanRestore(replace) {
  if (replace) return;
  const current = await call('GET', '/api/backup');
  const hasCommercialData = ['products', 'sales', 'customers', 'branches', 'reservations', 'transfers']
    .some((key) => Array.isArray(current[key]) && current[key].length > 0);
  if (hasCommercialData) {
    throw new Error('La API ya contiene datos comerciales. Usa --replace únicamente si quieres reemplazarlos.');
  }
}

function publicUsers(users) {
  return users.map(({ username, role }) => ({ username, role }));
}

async function main() {
  const options = parseArguments(process.argv.slice(2));
  if (options.help) {
    console.log(usage());
    return;
  }
  if (!Number.isSafeInteger(options.days) || options.days < 1 || options.days > 3660) {
    throw new Error('--days debe estar entre 1 y 3660');
  }
  if (!Number.isSafeInteger(options.secondaryCount) || options.secondaryCount < 0 || options.secondaryCount > 50) {
    throw new Error('--secondary-count debe estar entre 0 y 50');
  }

  const generated = buildSeedBackup({
    now: options.now,
    days: options.days,
    secondaryCount: options.secondaryCount,
    demoPassword: DEMO_PASSWORD_VALUE
  });
  const { backup, stats } = generated;
  const output = path.resolve(options.output);
  await fs.mkdir(path.dirname(output), { recursive: true });
  await fs.writeFile(output, `${JSON.stringify(backup, null, 2)}\n`, 'utf8');

  const report = {
    api: options.apply ? BASE : null,
    backup: output,
    history: stats,
    users: publicUsers([
      { username: ADMIN_USER, role: 'admin' },
      { username: OWNER_USER, role: 'jefe' },
      { username: 'gerente', role: 'supervisor' },
      { username: 'operador', role: 'vendedor' },
      { username: 'lector', role: 'auditor' },
      ...generated.secondaryUsers
    ]),
    applied: false
  };

  if (!options.apply) {
    console.log(JSON.stringify(report, null, 2));
    return;
  }

  token = await ensureAdminToken();
  await assertCanRestore(options.replace);
  const allUsers = [
    { username: 'gerente', password: DEMO_PASSWORD_VALUE, role: 'supervisor', capabilities: [...LEGACY_ROLE_CAPABILITIES.manager] },
    { username: 'operador', password: DEMO_PASSWORD_VALUE, role: 'vendedor', capabilities: [...LEGACY_ROLE_CAPABILITIES.operator] },
    { username: 'lector', password: DEMO_PASSWORD_VALUE, role: 'auditor', capabilities: [...LEGACY_ROLE_CAPABILITIES.reader] },
    ...generated.secondaryUsers
  ];
  report.created = { users: await createMissingUsers(allUsers) };
  await call('POST', '/api/backup/restore', backup, { key: `seed-backup-${crypto.randomUUID()}` });

  const [finalProducts, finalSales, finalUsers, finalBranches, advanced, summary] = await Promise.all([
    call('GET', '/api/products'),
    call('GET', '/api/sales'),
    call('GET', '/api/users'),
    call('GET', '/api/branches'),
    call('GET', `/api/reports/advanced?from=${Date.parse(stats.from)}&to=${Date.parse(stats.to) + 1}`),
    call('GET', '/api/reports/summary')
  ]);
  const expectedActiveProducts = backup.products.filter((product) => product.active).length;
  const expectedCompletedSales = backup.sales.filter((detail) => detail.metadata.status !== 'cancelled').length;
  if (finalSales.length !== backup.sales.length || finalProducts.length !== expectedActiveProducts ||
      !Array.isArray(finalBranches.branches) || advanced.sales_count !== expectedCompletedSales) {
    throw new Error('La verificación del seed no coincide con el respaldo generado');
  }
  for (const secondary of generated.secondaryUsers) {
    if (!finalUsers.some((user) => user.username === secondary.username)) {
      throw new Error(`No se encontró el usuario secundario ${secondary.username}`);
    }
  }
  if (!finalUsers.some((user) => user.role === 'jefe' && user.active !== false)) {
    throw new Error('La verificación no encontró la cuenta Jefe separada');
  }
  if (!finalUsers.some((user) => user.role === 'admin' && user.active !== false)) {
    throw new Error('La verificación no conservó una cuenta Admin activa');
  }
  report.applied = true;
  report.users = publicUsers(finalUsers);
  report.created.sales = backup.sales.length;
  report.created.branches = finalBranches.branches.length;
  report.totals = {
    users: finalUsers.length,
    productsActive: finalProducts.length,
    sales: finalSales.length,
    completedSales: advanced.sales_count,
    branches: finalBranches.branches.length,
    summary
  };
  console.log(JSON.stringify(report, null, 2));
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
});
