import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const source = fs.readFileSync(path.join(root, 'crates/vxp-server/src/handlers.rs'), 'utf8');
const document = JSON.parse(fs.readFileSync(path.join(root, 'packages/api/openapi.json'), 'utf8'));
// Los fallbacks /api y /api/{*path} son internos; no forman parte del contrato público.
const internalFallbacks = new Set(['/api', '/api/{*path}']);
const routes = [...source.matchAll(/\.route\(\s*"([^"]+)"/g)]
  .map((match) => match[1])
  .filter((route) => !internalFallbacks.has(route));
const documentedPaths = Object.keys(document.paths ?? {});
const missing = routes.filter((route) => !documentedPaths.includes(route));
const stale = documentedPaths.filter((route) => !routes.includes(route));
const invalidOperations = documentedPaths.filter((route) => {
  const pathItem = document.paths[route];
  return !pathItem || !['get', 'post', 'put', 'patch', 'delete'].some((method) => pathItem[method]);
});

if (missing.length || stale.length || invalidOperations.length) {
  console.error('API contract mismatch');
  if (missing.length) console.error('Rutas Rust sin documentar:', missing.join(', '));
  if (stale.length) console.error('Rutas documentadas sin handler Rust:', stale.join(', '));
  if (invalidOperations.length) console.error('Rutas OpenAPI sin operaciones:', invalidOperations.join(', '));
  process.exit(1);
}

console.log(`API contract OK: ${routes.length} rutas Rust y ${documentedPaths.length} paths OpenAPI.`);
