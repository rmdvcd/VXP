#!/usr/bin/env node
// Proxies secundarios de demostración para servir la PWA compilada sin Windows.
// No sustituyen al EXE Desktop: reenvían API/healthz a una primaria y sirven el build web.

import http from 'node:http';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const primaryUrl = (process.env.VXP_PRIMARY_URL || 'http://127.0.0.1:8787').replace(/\/$/, '');
const webDist = path.resolve(process.env.VXP_WEB_DIST || path.join(root, 'apps/web/build'));
const count = Number(process.env.SECONDARY_COUNT || process.env.VXP_SECONDARY_COUNT || 1);
const basePort = Number(process.env.SECONDARY_BASE_PORT || process.env.PORT || 8788);
if (!Number.isInteger(count) || count < 1 || count > 20) throw new Error('SECONDARY_COUNT debe estar entre 1 y 20');
if (!Number.isInteger(basePort) || basePort < 0 || basePort > 65535) throw new Error('SECONDARY_BASE_PORT no es válido');
if (!/^https?:\/\//.test(primaryUrl)) throw new Error('VXP_PRIMARY_URL debe ser HTTP o HTTPS');

const contentTypes = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.webmanifest': 'application/manifest+json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.ico': 'image/x-icon',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2'
};

async function requestBody(request) {
  const chunks = [];
  for await (const chunk of request) chunks.push(chunk);
  return Buffer.concat(chunks);
}

async function proxy(request, response) {
  try {
    const headers = {};
    for (const name of ['authorization', 'content-type', 'accept', 'idempotency-key']) {
      const value = request.headers[name];
      if (value !== undefined) headers[name] = value;
    }
    const method = request.method || 'GET';
    const body = method === 'GET' || method === 'HEAD' ? undefined : await requestBody(request);
    const upstream = await fetch(`${primaryUrl}${request.url || '/'}`, {
      method,
      headers,
      body,
      redirect: 'manual'
    });
    const responseHeaders = {};
    for (const name of ['content-type', 'content-disposition', 'cache-control']) {
      const value = upstream.headers.get(name);
      if (value) responseHeaders[name] = value;
    }
    response.writeHead(upstream.status, responseHeaders);
    response.end(Buffer.from(await upstream.arrayBuffer()));
  } catch (error) {
    response.writeHead(502, { 'Content-Type': 'text/plain; charset=utf-8' });
    response.end(`No se pudo conectar con la primaria: ${error instanceof Error ? error.message : error}`);
  }
}

async function serveWeb(request, response, pathname) {
  let decoded;
  try { decoded = decodeURIComponent(pathname); } catch {
    response.writeHead(400); response.end('Ruta no válida'); return;
  }
  const relative = decoded === '/' ? 'index.html' : decoded.replace(/^\/+/, '');
  let candidate = path.resolve(webDist, relative);
  if (candidate !== webDist && !candidate.startsWith(`${webDist}${path.sep}`)) {
    response.writeHead(403); response.end('Ruta no válida'); return;
  }
  try {
    const stat = await fs.stat(candidate);
    if (stat.isDirectory()) candidate = path.join(candidate, 'index.html');
  } catch {
    // Las rutas de la PWA no tienen extensión y usan index.html como fallback.
    if (path.extname(candidate)) {
      response.writeHead(404); response.end('Recurso no encontrado'); return;
    }
    candidate = path.join(webDist, 'index.html');
  }
  try {
    const contents = await fs.readFile(candidate);
    const extension = path.extname(candidate).toLowerCase();
    const headers = { 'Content-Type': contentTypes[extension] || 'application/octet-stream' };
    if (['.html', '.webmanifest'].includes(extension) || path.basename(candidate) === 'sw.js') {
      headers['Cache-Control'] = 'no-cache';
    }
    response.writeHead(200, headers);
    response.end(request.method === 'HEAD' ? undefined : contents);
  } catch {
    response.writeHead(503, { 'Content-Type': 'text/plain; charset=utf-8' });
    response.end('La PWA compilada no está disponible; ejecuta npm --prefix apps/web run build');
  }
}

const servers = [];
for (let index = 0; index < count; index += 1) {
  const server = http.createServer((request, response) => {
    const url = new URL(request.url || '/', 'http://localhost');
    if (url.pathname === '/healthz' || url.pathname === '/api' || url.pathname.startsWith('/api/')) {
      void proxy(request, response);
    } else {
      void serveWeb(request, response, url.pathname);
    }
  });
  servers.push({ server, index });
}

await Promise.all(servers.map(({ server, index }) => new Promise((resolve, reject) => {
  const onError = (error) => reject(error);
  server.once('error', onError);
  server.listen(basePort + index, '0.0.0.0', () => {
    server.off('error', onError);
    const address = server.address();
    const port = typeof address === 'object' && address ? address.port : basePort + index;
    console.log(`VXP secundaria demo ${index + 1}/${count} listening on 0.0.0.0:${port} -> ${primaryUrl}`);
    resolve();
  });
})));

for (const signal of ['SIGINT', 'SIGTERM']) {
  process.on(signal, () => {
    let remaining = servers.length;
    if (!remaining) process.exit(0);
    for (const { server } of servers) server.close(() => {
      remaining -= 1;
      if (!remaining) process.exit(0);
    });
  });
}
