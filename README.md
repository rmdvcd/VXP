# VXP

VXP es una **PWA en SvelteKit con un núcleo y servidor en Rust** para gestionar productos, existencias, ventas y reportes. En Windows y Linux también se puede compilar un **Desktop portable** que actúa como launcher del servidor del sistema, con icono en la barra de tareas. Su única WebView es el launcher; la instancia primaria inicia la API y sirve la PWA para abrirla en el navegador del sistema, y la secundaria se conecta a esa primaria. Las PWA y las apps móviles se conectan al mismo servidor: Desktop no bloquea las rutas ni las API comerciales. La aplicación web conserva datos y operaciones pendientes cuando pierde la conexión; el servidor Rust con SQLite es la fuente autoritativa cuando está disponible.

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

La extensión **VXP-M** se encuentra en `mobile/` e incluye Android, iOS y la fachada UniFFI heredada; consulta [su guía](mobile/README.md). No se importaron Web-Desktop, Tauri, el puente PWA/WASM ni el servicio relay de la fuente móvil; el transporte relay heredado está deshabilitado. `crates/vxp-desktop` es el launcher Desktop para Windows y Linux: está configurado para generar un `.exe` portable en Windows y un AppImage en Linux. Su única ventana WebView es el launcher; la PWA principal se abre en el navegador del sistema. En Windows no abre consola en release. Su menú de icono ofrece **Abrir PWA en el navegador, Abrir launcher y Salir**. La PWA comercial y las APIs de productos, ventas, reportes, auditoría y respaldos permanecen disponibles en el servidor según los permisos del usuario. La equivalencia del FFI móvil con `crates/vxp-core` todavía no está implementada y se documenta como brecha.

Consulta [ARQUITECTURA.md](docs/ARQUITECTURA.md), [recomendaciones.md](docs/recomendaciones.md) y [Especificacion-proyecto.md](docs/Especificacion-proyecto.md).

## Instalación rápida

Para desarrollo y pruebas necesitas Node.js 22 o superior, npm y Rust stable con Cargo. Las pruebas web, Rust y E2E se ejecutan directamente en el equipo con estas herramientas; Desktop requiere además WebView2 y PowerShell en Windows, o GTK/WebKit2GTK y las herramientas de empaquetado en Linux. Si tu PC usa Windows con Docker Desktop y emulador Android, consulta la [guía de desarrollo Windows](docs/DESARROLLO-WINDOWS.md), que distingue la API demo en contenedores de las funciones móviles todavía pendientes.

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

El seed genera un `Backup` versión 3 con aproximadamente 730 días de ventas, ajustes de inventario, contactos y existencias. Las cantidades físicas del JSON usan milésimas (escala 3) y los productos incluyen `codigo_barras`. El generador prepara cinco usuarios `secundaria-01`…`secundaria-05`; al crearlos mediante la API se usan el rol canónico `vendedor` y un override con las capacidades exactas del legacy `operator`, con PIN demo `1234`. `gerente`, `operador` y `lector` se crean como `supervisor`, `vendedor` y `auditor`, respectivamente, también conservando las capacidades legacy. `secondary` sigue siendo la función de conexión de Desktop, no un rol comercial nuevo.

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

Sin `--replace`, el seed se niega a reemplazar datos comerciales ya presentes. Cuando el respaldo no importa `users`, los usuarios, sus asignaciones y las sesiones existentes se conservan; si el respaldo incluye cuentas, la importación exige Admin con `users_manage` y sólo la sesión del actuante puede conservarse. `artifacts/` está ignorado por Git; no versiona bases SQLite, tokens ni contraseñas.

Para servir cinco proxies secundarios de demostración, con la PWA ya compilada y la API primaria en el puerto 8787:

```bash
npm --prefix apps/web run build
SECONDARY_COUNT=5 SECONDARY_BASE_PORT=8788 node scripts/dev-secondary.mjs
```

Las secundarias de demo escuchan en `8788`–`8792`, sirven la PWA compilada y reenvían `/api` y `/healthz` a la primaria. Son una demostración Node de la topología, **no** el binario Desktop. La prueba real de una primaria y varias secundarias Desktop requiere el ejecutable compilado y PowerShell en Windows, o el AppImage y las herramientas GUI en Linux.

### Web y servidor Rust persistentes

```bash
npm --prefix apps/web ci
npm --prefix apps/web run build
cargo run -p vxp-server
```

Abre `http://127.0.0.1:8787`. Una base nueva crea el **Admin técnico del desarrollador** con usuario `admin` y PIN inicial `910409`; cámbialo después desde Usuarios. En el primer uso del cliente, la pantalla de acceso permite crear una cuenta **Jefe separada** con el PIN de 6 dígitos del dueño del negocio. Admin no se convierte en Jefe. Después puedes crear los demás usuarios desde Usuarios o posponer ese alta. El servidor sirve `apps/web/build` y SQLite en `vxp.db` de forma predeterminada.

El mismo respaldo generado por `seed-demo.mjs` se puede aplicar a Rust/SQLite; en una instancia de demostración:

```bash
VXP_API_URL=http://127.0.0.1:8787 node scripts/seed-demo.mjs --apply --replace
```

La carga usa `/api/backup/restore` y conserva las fechas históricas. Un restore comercial con `users: []` conserva las cuentas, las sucursales necesarias y sus asignaciones; una importación de cuentas exige Admin con `users_manage` y debe dejar al menos un Admin activo con esa capacidad. No ejecutes `--replace` sobre una base con datos que quieras conservar. `GET /api/backup` requiere `backup_create`; sólo una sesión Admin con `users_manage` recibe `users`, `password_hash` y los recibos de operación. Un Jefe con `backup_create` recibe el respaldo comercial con esas colecciones vacías, sin ampliar el acceso a cuentas.

También puedes generar una **base SQLite demo local** con Node 22.5 o superior (`node:sqlite`), sin compilar Rust:

```bash
node scripts/seed-sqlite.mjs --input artifacts/vxp-demo-2years.json --output artifacts/vxp-demo-2years.db
node --test scripts/seed-sqlite.test.mjs
```

Este importador crea una base demo con esquema v8 y `quantity_scale=3`, con las cantidades escritas ya en milésimas; conserva los nombres legacy de las columnas SQL. Acepta v3 directamente y normaliza los respaldos legacy v1/v2 antes de insertar, sin modificar una base existente salvo `--replace`. También crea usuarios demo con hash Argon2id y valida las foreign keys. El Admin demo usa `admin/910409`, el Jefe demo usa `jefe-demo/123456` y los usuarios comerciales demo usan PIN `1234`, con credenciales y cuentas independientes. Si el Backup incluye `users`, ese arreglo es autoritativo: se conservan sus hashes, roles y `branch_ids`, no se añaden las cuentas demo de fallback y se rechaza transaccionalmente si no queda al menos un Admin activo con `users_manage`. En una base del servidor, el alta del Jefe se realiza mediante `owner-setup`; Admin no se convierte en Jefe. No son credenciales de producción ni sustituyen las pruebas del servidor Rust. Los archivos `.db` permanecen ignorados por Git.

Variables de configuración:

| Variable | Predeterminado | Uso |
|---|---|---|
| `VXP_DB_PATH` | `vxp.db` | Base SQLite del servidor. |
| `VXP_LISTEN` | `127.0.0.1:8787` | Dirección y puerto de escucha. |
| `VXP_ALLOW_LAN` | `false` | Debe ser `true` para escuchar en una interfaz no local. |
| `VXP_WEB_DIST` | `apps/web/build` | Directorio de la PWA compilada. |
| `VXP_ALLOW_ORIGINS` | Sin orígenes cruzados | Lista separada por comas de orígenes permitidos cuando la PWA estática usa otro origen para la API. |
| `VXP_TLS_CERT`, `VXP_TLS_KEY` | Sin TLS | Certificado y clave PEM; deben configurarse juntos. |

Para acceder desde otros dispositivos en una LAN de confianza:

```bash
VXP_LISTEN=0.0.0.0:8787 VXP_ALLOW_LAN=true cargo run -p vxp-server
```

Los demás dispositivos deben usar la IP del servidor, no `localhost`. En redes no confiables configura TLS o un túnel HTTPS seguro.

Si la PWA se publica como archivos estáticos en otro origen, compila con `VXP_API_BASE_URL=https://api.ejemplo.test` (sin barra final) y configura en el servidor `VXP_ALLOW_ORIGINS=https://pwa.ejemplo.test`. El CSP de la build permite ese origen de API. El despliegue recomendado de un solo origen no necesita esas variables.

## Desktop portable para Windows y Linux

En Windows, la compilación de release usa `windows_subsystem = "windows"`, por lo que no muestra una consola al usuario. La interfaz del launcher se embebe en el binario; no necesita una carpeta web junto al ejecutable. La PWA se sirve por HTTP y se abre externamente. Windows necesita el runtime WebView2 (incluido en Windows 11 y disponible para las versiones compatibles de Windows 10). En Linux se genera un AppImage con `tauri build --bundles appimage`, con las dependencias GTK/WebKit2GTK instaladas.

Al ejecutarse, Desktop crea un icono en la barra de tareas. En Windows, el clic derecho abre **Abrir PWA en el navegador, Abrir launcher y Salir** y el clic izquierdo abre la PWA activa en el navegador. En Linux, Tauri no permite configurar esos botones: el menú contextual nativo se abre con el clic derecho y el evento de clic izquierdo requiere la feature `linux-ksni`, que no se activa automáticamente; su comportamiento visual queda pendiente de validación. **Abrir launcher** reutiliza la pantalla de administración de primaria/secundaria. La primaria expone el servidor completo —usuarios, permisos, ajustes, PWA, móviles y operaciones comerciales— y la secundaria proxifica todas las peticiones a esa primaria sin abrir SQLite local. Las capacidades y los permisos legacy se aplican por las APIs del servidor a cualquier cliente; no hay una allowlist de Desktop ni se retiran el service worker o el manifest comercial. `Admin` es la cuenta técnica del desarrollador y `Jefe` la del dueño; Jefe no puede gestionar cuentas Admin ni delegar `cash_reopen`/`license_delete`, y el aislamiento por sucursal se mantiene para Jefe y empleados. La lista de usuarios oculta sólo la cuenta técnica bootstrap `admin` para actores no Admin, incluida la paginación; Admin conserva su gestión y los permisos no cambian. Si el navegador no está disponible, el servidor queda iniciado y el launcher muestra una advertencia; **Abrir PWA** permite reintentarlo.

```powershell
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run build
cargo test --workspace --locked
cargo build -p vxp-desktop --release --locked
```

El ejecutable se genera en `target/release/vxp-desktop.exe`. Al abrirlo sin argumentos aparece una pantalla para elegir **Este equipo** (`primary`) u **Otro equipo** (`secondary`). La primaria guarda `vxp.db` en el directorio de datos de la aplicación; la secundaria necesita la URL de la primaria. Para pruebas automatizadas también se pueden pasar argumentos:

```powershell
# Instancia primaria
.\target\release\vxp-desktop.exe --role primary --listen 127.0.0.1:18787 --data-dir .\vxp-primary

# Instancia secundaria, en otra ventana/proceso
.\target\release\vxp-desktop.exe --role secondary --listen 127.0.0.1:15174 --server-url http://127.0.0.1:18787
```

En Linux, después de instalar las dependencias GUI y compilar la web:

```bash
TAURI_APP_PATH="$PWD/crates/vxp-desktop" \
TAURI_FRONTEND_PATH="$PWD/apps/web" \
apps/web/node_modules/.bin/tauri build --bundles appimage
```

La interfaz secundaria siempre escucha en loopback. Para exponer el servidor primario en una LAN de confianza se requiere `--allow-lan`; no uses una red no fiable sin TLS. Por defecto, `VXP_DATA_DIR` tiene prioridad; en Windows se usa `%APPDATA%\VXP` (o `%LOCALAPPDATA%\VXP`) y en Linux/Unix `$XDG_DATA_HOME/vxp` (o `~/.local/share/vxp`). `--data-dir` permite elegir otra ubicación. `scripts/test-desktop.ps1` y `scripts/test-desktop.sh` ejecutan los procesos reales, comprueban el subsistema GUI del PE cuando corresponde y verifican que usuarios, ajustes y productos se compartan mediante la secundaria y comprueban que las rutas y API comerciales y los assets PWA responden correctamente. El smoke HTTP no certifica el aspecto visual del tray ni los botones del ratón; estos requieren revisión manual en Windows y Linux.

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
cargo fmt -p vxp-server -p vxp-desktop -- --check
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

Ninguna de estas pruebas valida por sí sola la aplicación Desktop: el EXE se prueba en Windows con PowerShell y el AppImage en un host Linux con las herramientas GUI. Consulta [AGENTE.md](AGENTE.md) para el flujo de revisión con un asistente de IA y para registrar resultados sin confundir la demo con Rust.

## Funcionalidad

- Admin técnico del desarrollador (`admin/910409` inicialmente), alta separada del Jefe del negocio y roles comerciales.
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

GitHub Actions ejecuta las comprobaciones web, contrato, E2E y Rust en `.github/workflows/ci.yml`. El workflow `.github/workflows/desktop.yml` compila el EXE en Windows y el AppImage en Linux, ejecuta las pruebas Rust/Desktop y los smoke tests de las instancias primaria/secundaria. Un resultado solo se considera verificado cuando su comando se ejecutó y se observó el resultado real.

## Documentación

- [Guía operativa y de depuración](AGENTE.md)
- [Desarrollo en Windows con Docker Desktop y emulador Android](docs/DESARROLLO-WINDOWS.md)
- [Sistema de diseño](design-system.md)
- [Contrato OpenAPI](packages/api/openapi.json)
- [Identidad visual](packages/design/README.md)
