# VXP

VXP es una **PWA en SvelteKit con un núcleo y servidor en Rust** para gestionar productos, existencias, ventas y reportes. En Windows también se puede compilar un **EXE portable** que embebe la PWA; la instancia primaria inicia la API con SQLite y la secundaria se conecta a ella. La aplicación web conserva datos y operaciones pendientes cuando pierde la conexión; el servidor Rust con SQLite es la fuente autoritativa cuando está disponible.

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

La extensión **VXP-M** se encuentra en `mobile/` e incluye Android, iOS y la fachada UniFFI heredada; consulta [su guía](mobile/README.md). No se importaron Web-Desktop, Tauri, el puente PWA/WASM ni el servicio relay de la fuente móvil; el transporte relay heredado está deshabilitado. `crates/vxp-desktop` sigue siendo el envoltorio Windows existente de la PWA actual, no el antiguo panel nativo: genera un único `.exe` portable y no abre consola en las compilaciones de release. La web responsive también puede abrirse en cualquier navegador compatible. La equivalencia del FFI móvil con `crates/vxp-core` todavía no está implementada y se documenta como brecha.

Consulta [ARQUITECTURA.md](docs/ARQUITECTURA.md), [recomendaciones.md](docs/recomendaciones.md) y [Especificacion-proyecto.md](docs/Especificacion-proyecto.md).

## Instalación rápida

Para desarrollo y pruebas necesitas Node.js 22 o superior, npm y Rust stable con Cargo. Las pruebas web, Rust y E2E se ejecutan directamente en el equipo con estas herramientas; el EXE requiere además Windows, PowerShell y WebView2.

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

#### Seed de dos años y cinco secundarias demo

El seed genera un `Backup` versión 3 con aproximadamente 730 días de ventas, ajustes de inventario, contactos y existencias. Las cantidades físicas del JSON usan milésimas (escala 3) y los productos incluyen `codigo_barras`. Por defecto crea cinco usuarios `secundaria-01`…`secundaria-05` con rol comercial `operator`; `secondary` sigue siendo la función de conexión de Desktop, no un rol comercial nuevo.

Los respaldos `format_version` 1 y 2 se siguen aceptando en su forma legacy: cantidades en unidades enteras y nombres como `stock_on_hand` o `quantity`. El restore y el importador los convierten explícitamente a milésimas con comprobación de overflow y validan los subtotales; no aceptan una mezcla ambigua de campos legacy y `_milesimas`. El formato emitido actualmente es siempre v3.

Para generar el archivo sin contactar ninguna API:

```bash
node scripts/seed-demo.mjs --output artifacts/vxp-demo-2years.json
node --test scripts/seed-data.test.mjs
```

Para cargar una API de demostración limpia (la restauración sustituye los datos comerciales existentes):

```bash
VXP_API_URL=http://127.0.0.1:8787 node scripts/seed-demo.mjs --apply --replace
```

Sin `--replace`, el seed se niega a reemplazar datos comerciales ya presentes. Los usuarios y sesiones existentes se conservan. `artifacts/` está ignorado por Git; no versiona bases SQLite, tokens ni contraseñas.

Para servir cinco proxies secundarios de demostración, con la PWA ya compilada y la API primaria en el puerto 8787:

```bash
npm --prefix apps/web run build
SECONDARY_COUNT=5 SECONDARY_BASE_PORT=8788 node scripts/dev-secondary.mjs
```

Las secundarias de demo escuchan en `8788`–`8792`, sirven la PWA compilada y reenvían `/api` y `/healthz` a la primaria. Son una demostración Node de la topología, **no** el EXE Desktop de Windows. La prueba real de una primaria y varias secundarias Desktop sigue requiriendo Windows, PowerShell y el ejecutable compilado.

### Web y servidor Rust persistentes

```bash
npm --prefix apps/web ci
npm --prefix apps/web run build
cargo run -p vxp-server
```

Abre `http://127.0.0.1:8787`. En el primer inicio crea el administrador; no hay credenciales predeterminadas. El servidor sirve `apps/web/build` y SQLite en `vxp.db` de forma predeterminada.

El mismo respaldo generado por `seed-demo.mjs` se puede aplicar a Rust/SQLite; en una instancia de demostración:

```bash
VXP_API_URL=http://127.0.0.1:8787 node scripts/seed-demo.mjs --apply --replace
```

La carga usa `/api/backup/restore`, conserva los usuarios y sesiones y conserva las fechas históricas. No ejecutes `--replace` sobre una base con datos que quieras conservar.

También puedes generar una **base SQLite demo local** con Node 22.5 o superior (`node:sqlite`), sin compilar Rust:

```bash
node scripts/seed-sqlite.mjs --input artifacts/vxp-demo-2years.json --output artifacts/vxp-demo-2years.db
node --test scripts/seed-sqlite.test.mjs
```

Este importador crea una base demo con esquema v7 y `quantity_scale=3`, con las cantidades escritas ya en milésimas; conserva los nombres legacy de las columnas SQL. Acepta v3 directamente y normaliza los respaldos legacy v1/v2 antes de insertar, sin modificar una base existente salvo `--replace`. También crea usuarios demo con hash Argon2id y valida las foreign keys; no es una credencial de producción ni sustituye las pruebas del servidor Rust. Los archivos `.db` permanecen ignorados por Git.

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

## EXE portable para Windows

La compilación de release usa `windows_subsystem = "windows"`, por lo que no muestra una consola al usuario. La PWA compilada se embebe en el binario; no necesita una carpeta web junto al EXE. Windows necesita el runtime WebView2 (incluido en Windows 11 y disponible para las versiones compatibles de Windows 10).

```powershell
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run build
cargo test --workspace --locked
cargo build -p vxp-desktop --release --locked
```

El ejecutable se genera en `target/release/vxp-desktop.exe`. Al abrirlo sin argumentos aparece una pantalla para elegir **Primaria** o **Secundaria**. La primaria guarda `vxp.db` en `vxp-data` junto al ejecutable; la secundaria necesita la URL de la primaria. Para pruebas automatizadas también se pueden pasar argumentos:

```powershell
# Instancia primaria
.\target\release\vxp-desktop.exe --role primary --listen 127.0.0.1:18787 --data-dir .\vxp-primary

# Instancia secundaria, en otra ventana/proceso
.\target\release\vxp-desktop.exe --role secondary --listen 127.0.0.1:15174 --server-url http://127.0.0.1:18787
```

La interfaz secundaria siempre escucha en loopback. Para exponer la API primaria en una LAN de confianza se requiere `--allow-lan`; no uses una red no fiable sin TLS. `scripts/test-desktop.ps1` ejecuta los dos procesos reales, comprueba el subsistema GUI del PE y verifica que la secundaria lee los datos creados por la primaria.

## Pruebas locales

Ejecuta las comprobaciones web y el contrato directamente desde la raíz:

```bash
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
node scripts/check-api-contract.mjs
```

Para Rust:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Para el E2E, instala Chromium y ejecuta Playwright:

```bash
cd apps/web
npx playwright install chromium
npm run test:e2e
cd ..
```

Ninguna de estas pruebas valida por sí sola el EXE Windows: esa prueba se ejecuta en el host Windows con PowerShell. Consulta [AGENTE.md](AGENTE.md) para el flujo de revisión con un asistente de IA y para registrar resultados sin confundir la demo con Rust.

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
node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs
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

GitHub Actions ejecuta las comprobaciones web, contrato, E2E y Rust en `.github/workflows/ci.yml`. El workflow `.github/workflows/desktop.yml` compila en Windows el EXE portable, ejecuta las pruebas Rust/Desktop y el smoke test de las dos instancias. Un resultado solo se considera verificado cuando su comando se ejecutó y se observó el resultado real.

## Documentación

- [Guía operativa y de depuración](AGENTE.md)
- [Sistema de diseño](design-system.md)
- [Contrato OpenAPI](packages/api/openapi.json)
- [Identidad visual](packages/design/README.md)
