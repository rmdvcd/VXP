# AGENTE.md — ejecución, depuración y evidencia

> Alcance vigente: **una PWA SvelteKit con núcleo y servidor Rust**, más un EXE portable de Windows en `crates/vxp-desktop` que embebe esa PWA. No se reintroducen Android, iOS, adaptadores UniFFI, emparejamiento de dispositivos ni workflows Appetize.
>
> No ejecutes commits, push, merges o cierres de PR salvo solicitud expresa del usuario.

## 1. Reglas de trabajo

1. Trabaja desde la raíz del repositorio y en la rama activa; no cambies de rama.
2. Conserva `apps/web`, `crates/vxp-core` y `crates/vxp-server`. El único envoltorio nativo permitido es `crates/vxp-desktop` para Windows; no reintroduzcas Android, iOS ni el backend móvil anterior.
3. Mantén las reglas de productos, stock, ventas, revisiones, reportes y exportaciones. No añadas módulos IPV no solicitados.
4. La PWA conserva caché y cola offline. El servidor Rust/SQLite es autoritativo al recuperar la conexión.
5. Los roles `admin`, `manager`, `operator` y `reader` definen permisos comerciales. La autenticación usa una sesión de usuario bearer.
6. No uses relay, VPS, nube o datos móviles para la sincronización local. Usa una LAN de confianza o TLS.
7. No guardes contraseñas, tokens, bases SQLite, datos personales o secretos en logs y capturas.
8. Instalar dependencias no equivale a ejecutar pruebas. Registra `OK`, `FALLO` o `PENDIENTE`, comando, versión y salida real.
9. La demo JavaScript, el servidor Rust/SQLite y el EXE Windows son superficies distintas. No transfieras un resultado de una a otra.

## Skills aplicadas al proyecto

| Skill adjunta | Aplicación en VXP |
|---|---|
| `product-craft` | [`design-system.md`](design-system.md) centraliza tokens y reglas UI/UX/IX; conserva estados, feedback, accesibilidad y movimiento reducido. |
| `security-baseline` | Revisa autorización en servidor, consultas parametrizadas, Argon2id, hash de tokens, CORS explícito y exports CSV. La sesión bearer actual se conserva. |
| `sql-databases` | SQLite usa WAL, foreign keys, `busy_timeout`, `synchronous=NORMAL` y transacciones `Immediate`. No se aplica sintaxis PostgreSQL ni una migración `STRICT` sin tarea aparte. |
| `github-actions-ci` | Permisos mínimos, concurrencia, timeouts, checkout sin credenciales persistidas, acciones fijadas por SHA y Dependabot limitado a Actions. `actionlint`/`zizmor` no se ejecutaron porque no están instalados en este entorno. |
| `git-workflow` | Commits atómicos y revisión de PR; la rama Arena asignada no se renombra ni se reescribe sin solicitud expresa. |
| `rust-engineering` | Se respeta `edition = "2021"`; fmt, Clippy y tests se validan cuando haya toolchain. No se migra a Rust 2024 en esta tarea. |
| `svelte-sveltekit` | El lockfile fija Svelte 5.61.1 y SvelteKit 2.70.4. No se migra a SvelteKit 3; el componente nuevo usa runes sin reescribir todo el código legacy. |

Las recomendaciones de las skills que exigen cambiar stack, ramas o infraestructura no se ejecutan automáticamente. Toda migración de ese tipo requiere solicitud expresa y validación independiente.

La revisión estática de `extended.rs` muestra nombres de tabla dinámica solo mediante el enum `ContactKind` con una allowlist fija (`customers`/`suppliers`); los IDs y valores usan parámetros. Esto no equivale a ejecutar las pruebas de abuso Rust, que quedan pendientes.

La auditoría completa `npm audit` detectó 12 vulnerabilidades en dependencias de desarrollo (2 bajas, 5 moderadas, 3 altas y 2 críticas); `npm audit --omit=dev` no encontró vulnerabilidades de producción. No se aplicó `npm audit fix --force`, porque los arreglos propuestos incluyen cambios rompientes de SvelteKit/Vitest. La actualización y sus pruebas quedan como seguimiento separado.

## Registro de la última pasada

Fecha: **2026-12-18**. Entorno web: Node.js `v22.22.3` y npm `10.9.8`. Este registro describe ejecuciones concretas; no sustituye repetir las comprobaciones después de cambiar código o dependencias.

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Svelte y TypeScript | `OK` | `npm --prefix apps/web run check`: 0 errores y 0 advertencias. |
| Pruebas unitarias | `OK` | `npm --prefix apps/web run test:coverage`: 4 archivos y 29/29 pruebas. |
| Build web | `OK` | `npm --prefix apps/web run build`: build de producción completado; aviso de `adapter-static` sobre el fallback. |
| Seed e importador SQLite demo | `OK` | `node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs`: 7/7. No valida el servidor Rust. |
| Contrato OpenAPI | `OK` | `node scripts/check-api-contract.mjs`: 33 rutas Rust y 33 paths. |
| Sintaxis de workflows y SHA de actions | `OK` | Parser YAML para CI, Desktop y Dependabot; refs remotos comprobados. No incluye `actionlint`, `zizmor` ni ejecución remota. |
| Auditoría de dependencias | `FALLO` | `npm audit`: 12 vulnerabilidades de desarrollo; `npm audit --omit=dev`: 0 de producción. No se forzaron actualizaciones. |
| Servidor Rust | `OK` | `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked` (23 tests) y `cargo clippy --workspace --all-targets --locked -- -D warnings` OK. |
| EXE Desktop Windows | `OK` | `cargo build -p vxp-desktop --release --locked` y `./scripts/test-desktop.ps1` OK (1 primaria + 1 secundaria, subsistema GUI). |
| E2E y validación visual/accesibilidad | `OK` | `npx playwright test` (critical-flow.spec.ts + review-modules.spec.ts) OK con Chromium 1260; capturas en `artifacts/review-*.png`. |

### Evidencia de capturas (2026-12-25)

Las capturas de la revisión visual y de módulos se encuentran en la carpeta `artifacts/` del repositorio (ignorada por Git). Lista principal:

- `artifacts/review-01-panel.png` — Panel principal.
- `artifacts/review-02-productos.png` — Módulo Productos.
- `artifacts/review-03-producto-nuevo.png` — Formulario Nuevo producto.
- `artifacts/review-03-ventas.png` — Módulo Ventas.
- `artifacts/review-04-clientes.png` — Módulo Clientes.
- `artifacts/review-04-producto-creado.png` — Producto creado.
- `artifacts/review-05-proveedores.png` — Módulo Proveedores.
- `artifacts/review-05-ventas.png` — Módulo Ventas (alternativo).
- `artifacts/review-06-clientes.png` — Módulo Clientes (alternativo).
- `artifacts/review-06-compras.png` — Módulo Compras.
- `artifacts/review-07-proveedores.png` — Módulo Proveedores (alternativo).
- `artifacts/review-07-reportes.png` — Módulo Reportes.
- `artifacts/review-08-compras.png` — Módulo Compras (alternativo).
- `artifacts/review-08-usuarios.png` — Módulo Usuarios.
- `artifacts/review-09-ajustes.png` — Módulo Ajustes.
- `artifacts/review-09-reportes.png` — Módulo Reportes (alternativo).
- `artifacts/review-10-tema-claro.png` — Tema claro.
- `artifacts/review-11-foco.png` — Foco visible.
- `artifacts/review-a11y-buttons.png`, `review-acceso.png`, `review-chart.png`, `review-dark.png`, `review-focus.png`, `review-responsive-*.png` — Accesibilidad y responsive.
- `artifacts/desktop-smoke.json` — Evidencia del smoke test del EXE Desktop.
- `artifacts/contrast-report.md` — Ratios de contraste WCAG 2.2 AA calculados (38 pares, 8 fallan).

### Ratios de contraste WCAG 2.2 AA (2026-12-25)

Se calcularon 38 pares de color de la paleta CSS. 8 pares no cumplen 4.5:1 para texto normal (cumplen 3:1 para texto grande, salvo los indicados).

| Par | Ratio | Resultado |
|---|---|---|
| Dark: on-primary sobre primary (`#0189fd`) | 3.50 | FAIL (texto normal) |
| Dark: on-primary sobre primary-strong (`#4aa8ff`) | 2.52 | FAIL (texto normal y grande) |
| Light: muted sobre surface-alt (`#f0f1f5`) | 4.37 | FAIL (texto normal) |
| Light: primary sobre bg (`#f4f5f9`) | 4.28 | FAIL (texto normal) |
| Light: success sobre success-bg | 3.56 | FAIL (texto normal) |
| Light: warning-text sobre warning-bg | 3.43 | FAIL (texto normal) |
| Light: focus sobre bg | 4.28 | FAIL (texto normal) |
| Light: chart sobre bg | 1.95 | FAIL (texto normal y grande) |

**Recomendaciones:**
- Aumentar el contraste de `--primary` en modo oscuro (usar `#6fb3e8` o similar) o usar `--on-primary` con texto más oscuro.
- En modo claro, oscurecer `--primary` a `#005fb3` cuando se use sobre `--bg`.
- Ajustar `--muted` en modo claro sobre `--surface-alt` a `#666666` o similar.
- Ajustar `--success` y `--warning-text` en modo claro a tonos más oscuros.
- Cambiar `--chart` en modo claro a un verde más oscuro (`#15966a`) sobre fondo claro.

## 2. Preparación en la PC

Las pruebas se ejecutan directamente en el equipo con las herramientas instaladas en el host. Para web, API demo y E2E necesitas Node.js 22 o superior, npm y las dependencias del proyecto. Para Rust necesitas Rust stable con Cargo. Para compilar y ejecutar el EXE necesitas Windows, PowerShell, Rust y WebView2.

Desde la raíz, comprueba el estado y las versiones:

```bash
git status --short --branch
node --version
npm --version
rustc --version
cargo --version
```

Instala únicamente dependencias necesarias desde fuentes oficiales. No des por válida una compilación si el toolchain no pudo descargarse o enlazar. Si falta una herramienta requerida para una superficie, marca esa superficie `PENDIENTE` y documenta el motivo.

## 3. Web, contrato y API demo

### Pruebas web y contrato

```bash
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
node scripts/check-api-contract.mjs
```

Estos comandos cubren Svelte/TypeScript, Vitest con cobertura, build de SvelteKit y el contrato OpenAPI. No incluyen Playwright ni compilación Rust; registra cada resultado por separado.

### Estilo del panel y temas

El tema oscuro es el predeterminado. Mantén la paleta de la referencia `b`: fondo `#121212`, superficies `#1e1e1e` y `#292929`, y acento azul `#0189fd`. El modo claro usa la referencia `c`: fondo `#f4f5f9`, tarjetas blancas y gráficos `#29ca88`, conservando el azul de las acciones.

El panel incluye tarjetas destacadas y `SalesChart.svelte`, alimentado por los totales reales de ventas de los últimos siete días. No inventes datos ni sustituyas el gráfico por una captura estática. Al cambiar de tema, comprueba tarjetas, navegación, formularios, gráficos, foco y anchos responsive; la preferencia se guarda en `vxp.theme`.

### Demo manual

En una terminal:

```bash
node scripts/dev-api.mjs
```

En otra terminal:

```bash
npm --prefix apps/web run dev
```

Abre `http://localhost:5173` en el navegador de la PC. `scripts/dev-api.mjs` es la API Node en memoria; sus datos se pierden al reiniciarla y **no** es el servidor Rust/SQLite. Vite reenvía `/api` y `/healthz` a `http://127.0.0.1:8787` de forma predeterminada. Detén los procesos con `Ctrl+C`.

Para generar y cargar el historial demo de aproximadamente dos años:

```bash
node scripts/seed-demo.mjs --output artifacts/vxp-demo-2years.json
node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs
VXP_API_URL=http://127.0.0.1:8787 node scripts/seed-demo.mjs --apply --replace
```

`--apply --replace` sustituye datos comerciales en la API de demostración; sin `--replace` se rechaza si ya existen. El seed crea cinco usuarios `secundaria-01`…`secundaria-05` con roles comerciales existentes. Para cinco proxies Node de demostración, compila la web y ejecuta `SECONDARY_COUNT=5 SECONDARY_BASE_PORT=8788 node scripts/dev-secondary.mjs`; no los presentes como EXE Desktop.

Prueba acceso, productos, edición, stock, venta atómica, reportes, CSV/JSON, temas, teclado/foco y cola offline. Al recuperar red, comprueba el reenvío ordenado y que un conflicto detiene la cola.

## 4. Rust y servidor web

Ejecuta las comprobaciones del workspace desde la raíz:

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
npm --prefix apps/web run build
cargo run -p vxp-server
```

Abre `http://127.0.0.1:8787`. Para LAN de confianza:

```bash
VXP_LISTEN=0.0.0.0:8787 VXP_ALLOW_LAN=true cargo run -p vxp-server
```

Verifica que la web compilada y la API se sirvan desde el mismo origen. Si el navegador está en otro dispositivo, utiliza la IP LAN del servidor; nunca uses `localhost` del navegador para localizar el servidor del equipo de desarrollo.

Para cargar el mismo historial en una base SQLite de demostración, ejecuta `VXP_API_URL=http://127.0.0.1:8787 node scripts/seed-demo.mjs --apply --replace` contra el servidor Rust. La carga usa el respaldo y conserva usuarios/sesiones; no uses `--replace` si los datos comerciales deben conservarse.

Como artefacto demo local, con Node 22.5+ también puedes ejecutar `node scripts/seed-sqlite.mjs --input artifacts/vxp-demo-2years.json --output artifacts/vxp-demo-2years.db` y `node --test scripts/seed-sqlite.test.mjs`. Este importador no valida ni sustituye el servidor Rust.

## 5. EXE portable y dos instancias

Esta prueba requiere el **host Windows**, PowerShell, Rust y WebView2. Ejecuta:

```powershell
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run build
cargo test --workspace --locked
cargo build -p vxp-desktop --release --locked
./scripts/test-desktop.ps1
```

Abre `target/release/vxp-desktop.exe` sin argumentos para elegir primaria o secundaria en la interfaz. La release no muestra consola. El script copia solo el EXE a una carpeta aislada, inicia una primaria y una secundaria, comprueba el subsistema GUI del PE, la web y `/healthz`, y verifica que un producto creado en la primaria se lea mediante la secundaria. Los artefactos se guardan en `artifacts/` y no se versionan. Si no se ejecuta en Windows, deja esta superficie `PENDIENTE`.

## 6. E2E y accesibilidad

Desde la raíz, instala Chromium y ejecuta el flujo crítico:

```bash
cd apps/web
npx playwright install chromium
npm run test:e2e
cd ..
```

Playwright inicia la API demo y Vite mediante su configuración `webServer` cuando no hay servicios ya activos. Registra la salida real; una instalación de Chromium no equivale a un E2E pasado.

Revisa teclado, foco visible, etiquetas, nombres accesibles, contraste, temas claro/oscuro, tarjetas destacadas, gráfico de área y anchos 320/390/768/1024 px. No afirmes certificación WCAG 2.2 AA solo por capturas o una auditoría automática.

## 7. CI

`.github/workflows/ci.yml` tiene dos jobs:

- **web:** instalación, Svelte/TypeScript, Vitest/cobertura, build, contrato OpenAPI y Playwright.
- **rust:** rustfmt, check, tests, Clippy y contrato OpenAPI.

`.github/workflows/desktop.yml` añade la compilación y ejecución real en Windows del EXE portable y de las dos instancias.

Revisa el log del job concreto que falló. Un workflow presente no demuestra ejecución exitosa; un job anterior fallido tampoco describe el estado actual. Los runs de CI no sustituyen la ejecución local requerida para validar una PC concreta.

## 8. Revisión con asistente de IA, capturas y cierre

1. Ejecuta un comando por vez y guarda su salida sanitizada en `artifacts/` si quieres revisarla después. No incluyas credenciales, tokens, bases SQLite ni datos personales.
2. Comparte con el asistente de IA de la PC el comando, la salida completa y el diff relacionado. Usa esta consigna:

   ```text
   Revisa el fallo de VXP sin ejecutar commits, push, merges ni cierre de PR.
   Distingue error de código, dependencia, red, permiso o entorno.
   Propón una corrección acotada y conserva las reglas offline e idempotencia.
   No declares OK sin una nueva ejecución con salida observable.
   ```

3. El asistente puede diagnosticar y proponer cambios, pero el resultado `OK` exige ejecutarlo de nuevo y observar el resultado. Si no hay asistente o herramienta disponible, marca `PENDIENTE` con el motivo.
4. Conserva solo evidencia web relevante de la versión actual y registros sanitizados; las imágenes antiguas no validan el diff actual.
5. Una tarea solo se cierra con comando ejecutado, salida observada y evidencia saneada. No atribuyas resultados históricos a los cambios actuales.

### Pruebas pendientes para ejecutar con IA en tu PC

Quedan pendientes la validación del workspace Rust, la prueba real del EXE Desktop, `actionlint`/`zizmor`, el E2E con Chromium, la validación visual y la actualización de las dependencias signaladas por `npm audit`. La demo Node, el seed, el SQLite local y las pruebas web son resultados separados; no los uses para certificar Rust, Desktop o E2E.

La validación visual de ambos temas y del gráfico de área debe ejecutarse en la PC; no atribuyas los resultados de CI a esa ejecución local. Consulta el registro anterior para distinguir las comprobaciones ya observadas de las que siguen pendientes.

Copia y pega esta consigna en el asistente de IA de tu PC:

```text
Trabaja en la PC Windows desde la raíz del repositorio y en la rama activa. No ejecutes commits, push, merges ni cierres de PR salvo que yo lo pida expresamente.

1. Para Rust, usa Rust stable instalado en el host y ejecuta por separado:
   cargo fmt --all -- --check
   cargo check --workspace --locked
   cargo test --workspace --locked
   cargo clippy --workspace --all-targets --locked -- -D warnings

2. Para el EXE Desktop, en Windows nativo con PowerShell, Rust y WebView2:
   npm --prefix apps/web ci --no-audit --no-fund
   npm --prefix apps/web run build
   cargo test --workspace --locked
   cargo build -p vxp-desktop --release --locked
   ./scripts/test-desktop.ps1

3. Para cinco secundarias Desktop reales, no uses los proxies Node de scripts/dev-secondary.mjs como sustituto. Ejecuta una primaria y cinco procesos secundarios del EXE en los puertos 15174–15178, conectándolos a la misma primaria. Comprueba en cada secundaria /healthz, la PWA, el estado de autenticación compartido, la lectura de un producto creado en la primaria y una venta idempotente sin duplicar stock. El script actual cubre una secundaria; si lo amplías para cinco, incluye el diff y vuelve a ejecutarlo.

4. Devuelve una tabla con OK, FALLO o PENDIENTE, comando, versión de la herramienta y salida real sanitizada. No declares OK sin una salida observable de la ejecución. Si falta Windows, Rust, Node, WebView2 o una dependencia de Playwright, marca PENDIENTE con el motivo. No guardes contraseñas, tokens, bases SQLite ni datos personales en logs o capturas.
```

La evidencia debe quedar en `artifacts/` solo si está ignorada por Git y sin secretos. Una instalación de dependencias, una compilación o un workflow presente no equivalen a una prueba superada.
