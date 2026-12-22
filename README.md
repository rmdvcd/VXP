# VXP

VXP es una **PWA en SvelteKit con un núcleo y servidor en Rust** para gestionar productos, existencias, ventas y reportes. La aplicación web conserva datos y operaciones pendientes cuando pierde la conexión; el servidor Rust con SQLite es la fuente autoritativa cuando está disponible.

## Arquitectura

```text
PWA SvelteKit (apps/web)
  caché + cola offline + exportaciones
                  |
                  | API REST/JSON
                  v
Servidor Axum (crates/vxp-server) + SQLite
                  |
                  v
Núcleo de dominio (crates/vxp-core)
```

No hay aplicaciones Android, iOS o de escritorio, bindings UniFFI, emparejamiento de dispositivos ni servicio Appetize. La web responsive puede abrirse y instalarse en cualquier navegador compatible.

Consulta [ARQUITECTURA.md](docs/ARQUITECTURA.md) y [Especificacion-proyecto.md](docs/Especificacion-proyecto.md).

## Instalacion rápida

Requisitos: Node.js 22 o superior, npm y Rust stable con Cargo.

### Desarrollo con API de demostración

La API de demostración usa memoria y se reinicia al detenerse. No sustituye al servidor Rust para datos persistentes.

```bash
npm --prefix apps/web ci
node scripts/dev-api.mjs
```

En otra terminal:

```bash
npm --prefix apps/web run dev
```

Abre la dirección que muestra Vite. El proxy de desarrollo reenvía `/api` y `/healthz` al puerto 8787.

### Web y servidor Rust persistentes

```bash
npm --prefix apps/web ci
npm --prefix apps/web run build
cargo run -p vxp-server
```

Abre `http://127.0.0.1:8787`. En el primer inicio crea el administrador; no hay credenciales predeterminadas. El servidor sirve `apps/web/build` y SQLite en `vxp.db` de forma predeterminada.

Variables de configuración:

| Variable | Predeterminado | Uso |
|---|---|---|
| `VXP_DB_PATH` | `vxp.db` | Base SQLite del servidor. |
| `VXP_LISTEN` | `127.0.0.1:8787` | Dirección y puerto de escucha. |
| `VXP_ALLOW_LAN` | `false` | Debe ser `true` para escuchar en una interfaz no local. |
| `VXP_WEB_DIST` | `apps/web/build` | Directorio de la PWA compilada. |
| `VXP_TLS_CERT`, `VXP_TLS_KEY` | Sin TLS | Certificado y clave PEM; deben configurarse juntos. |

Para acceder desde otros dispositivos en una LAN de confianza:

```bash
VXP_LISTEN=0.0.0.0:8787 VXP_ALLOW_LAN=true cargo run -p vxp-server
```

Los demás dispositivos deben usar la IP del servidor, no `localhost`. En redes no confiables configura TLS o un túnel HTTPS seguro.

Si la PWA se publica como archivos estáticos en otro origen, compila con `VXP_API_BASE_URL=https://api.ejemplo.test` (sin barra final). El despliegue recomendado de un solo origen no necesita esa variable.

## Docker Compose para desarrollo

```bash
docker compose up --build
```

Compose inicia la API de demostración en el puerto 8787 y Vite en 5173. Para usar el servidor Rust con SQLite en su lugar, sirve la web compilada desde `vxp-server` o adapta los servicios de Compose a esa ejecución.

## Funcionalidad

- Configuración del primer administrador, inicio de sesión y roles comerciales.
- Productos, edición, archivado, existencias, reservas y alertas de stock bajo.
- Ventas atómicas con revisiones optimistas para evitar actualizaciones perdidas.
- Resumen, reportes y exportaciones CSV/JSON.
- Caché y cola persistente offline; al recuperar red se reenvían en orden.
- Un conflicto de revisión detiene la cola para no sobrescribir el servidor.
- Exportaciones offline cuando los datos ya están en caché.

## Verificación

```bash
make web-check                 # Svelte/TypeScript + Vitest y cobertura
npm --prefix apps/web run build
npm --prefix apps/web run test:e2e
make api-check                 # Rutas Rust y OpenAPI
make rust-fmt                  # Formato Rust
make rust-check                # cargo check --workspace
make rust-test                 # cargo test --workspace
make rust-clippy               # Clippy con advertencias como error
# Todo lo anterior:
make check
```

El E2E necesita Chromium de Playwright:

```bash
cd apps/web && npx playwright install chromium
npm --prefix apps/web run test:e2e
```

GitHub Actions ejecuta las comprobaciones web, contrato, E2E y Rust en `.github/workflows/ci.yml`. Un resultado solo se considera verificado cuando su comando se ejecutó y se observó el resultado real.

## Documentación

- [Guía operativa y de depuración](AGENTE.md)
- [Capturas web conservadas](capturas/README.md)
- [Contrato OpenAPI](packages/api/openapi.json)
- [Identidad visual](packages/design/README.md)
