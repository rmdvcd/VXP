# AGENTE.md — ejecución, depuración y evidencia

> Alcance vigente: **una PWA SvelteKit con núcleo y servidor Rust**, un EXE portable de Windows en `crates/vxp-desktop` y la extensión móvil **VXP-M** en `mobile/` para Android/iOS con FFI UniFFI heredado. La equivalencia con `crates/vxp-core` y las compilaciones nativas siguen pendientes; no se importaron Web-Desktop, Tauri, el puente PWA/WASM ni el servicio relay de la fuente; el transporte relay heredado está deshabilitado.

> No reintroduzcas Docker, Compose, contenedores ni WSL2 como alternativa para el proyecto o las pruebas.

> No ejecutes commits, push, merges o cierres de PR salvo solicitud expresa del usuario.

## Estado de la rama actual

> Rama: `main`; HEAD `8e74faff599c26b5fa1389d326b793d8ba81eedf`.
> El árbol estaba limpio al iniciar la pasada del 2027-01-01; las correcciones de la
> pasada anterior ya están integradas en ese commit. Esta pasada solo añadió evidencia y
> documentación sin confirmar. No se hicieron commits ni push.

## Evidencia de la pasada actual — 2027-01-01

Entorno: Windows 10.0.26200, PowerShell 7; Node.js `v26.15.0`, npm `12.2.3`,
Rust/Cargo `1.100.1`, Python `3.14.11`, WebView2 y Chromium de Playwright. HEAD
`8e74faff599c26b5fa1389d326b793d8ba81eedf` con árbol limpio al ejecutar las pruebas.
Los logs saneados están en `artifacts/host-2027-01-01-*.log`,
`artifacts/host-2027-01-01-rust-proxy-smoke.log`,
`artifacts/host-2027-01-01-demo-vite-smoke.log` y
`artifacts/desktop-smoke.json` (carpeta ignorada por Git); no incluyen contraseñas,
tokens ni bases SQLite.

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Dependencias web | `OK` | `npm --prefix apps/web ci --no-audit --no-fund`: 214 paquetes instalados. |
| Svelte y TypeScript | `OK` | `npm --prefix apps/web run check`: 0 errores y 0 advertencias. |
| Pruebas web y cobertura | `OK` | `npm --prefix apps/web run test:coverage`: 27 archivos, 149/149 pruebas; 81.47% statements, 70.4% branches, 82.11% functions, 85.34% lines. |
| Build web | `OK` | `npm --prefix apps/web run build`: build de producción completado en `apps/web/build` (706 ms de Vite). |
| E2E Playwright | `OK` | `npm --prefix apps/web run test:e2e`: 1/1 pasada (`tests/critical-flow.spec.ts:3`, 4.2 s; total 7.6 s). |
| Auditorías npm | `OK` | `npm --prefix apps/web audit` y `npm --prefix apps/web audit --omit=dev`: `found 0 vulnerabilities` en ambas. |
| Pruebas Node de scripts | `OK` | `node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs scripts/backup-contract.test.mjs scripts/demo-authorization.test.mjs scripts/dev-api.test.mjs`: 29/29 pruebas, 0 fallos. |
| Seed demo dos años | `OK` | `node scripts/seed-demo.mjs --output artifacts/vxp-demo-2years-2027.json`: 730 días, 14 productos, 8 clientes, 1648 ventas (14 canceladas), 2 sucursales, 21 reposiciones, 5 secundarias. |
| Contrato OpenAPI | `OK` | `node scripts/check-api-contract.mjs`: 53 rutas Rust y 53 paths OpenAPI. |
| Contraste WCAG | `OK` (automático) | `node scripts/check-contrast.mjs`: 40 pares, 0 FAIL. No sustituye la revisión manual de accesibilidad. |
| API demo Node + Vite | `OK` (solo demo) | `scripts/dev-api.mjs` en `127.0.0.1:8787`: `/healthz` `status=ok database=ok (demo)`. Vite dev en `127.0.0.1:4175`: `/` 200, proxy `/healthz` `ok`; `owner-setup` creó Jefe y el producto `SMOKE-DEMO-1` con stock 3000 y 5 productos en total. No valida Rust. |
| Servidor Rust/SQLite | `OK` | `target/debug/vxp-server.exe` con `VXP_DB_PATH` temporal en `127.0.0.1:8787`: `/healthz` `status=ok database=ok`; PWA mismo origen `/`, `/sw.js`, `/manifest.webmanifest`, `/spa.html`, `/ventas.html` 200; `seed-demo.mjs --apply --replace` `applied=True products=14 sales=1648 users=10`; API autenticada Admin `role=admin products=14 sales=1648`; `/api/no-existe` 404. |
| Proxies Node demo (5) | `OK` (solo Node demo) | `SECONDARY_COUNT=5 SECONDARY_BASE_PORT=8788 node scripts/dev-secondary.mjs` contra el servidor Rust: 5/5 proxies con healthz, PWA, autenticación compartida y productos; POST `PROXY-SMOKE-2027` en `8788` leído en `8792` (1 encontrado). No son el EXE Desktop. |
| Rust fmt | `OK` | `cargo fmt --all -- --check`: sin diferencias (exit 0). |
| Rust check | `OK` | `cargo check --workspace --locked`: exit 0; única advertencia `missing_docs` en `mobile/rust/crates/vxpm-core/src/rol.rs:128`. |
| Rust clippy | `OK` | `cargo clippy --workspace --all-targets --locked -- -D warnings`: exit 0. |
| Rust test | `OK` | `cargo test --workspace --locked`: 88/88 pruebas (3 `vxp-contracts`, 3 `vxp-core`, 10 `vxp-desktop`, 62 `vxp-server`, 10 `vxp-web-core`). |
| Compilación servidor Rust | `OK` | `cargo build -p vxp-server --locked`: binario `target/debug/vxp-server.exe` compilado. |
| EXE Desktop Windows | `OK` | `cargo build -p vxp-desktop --release --locked`: release en 41.27 s (`target/release/vxp-desktop.exe`, 20 094 464 bytes). `./scripts/test-desktop.ps1 -SecondaryCount 5`: subsistema GUI 2, primaria `18787` (PID 3308) y 5 secundarias `15174`–`15178` (PIDs 9008/8420/15032/14472/3624) con healthz, PWA, autenticación compartida, producto `DESKTOP-1` y sin SQLite local. El script copia el EXE a un directorio temporal y lo ejecuta; evidencia `artifacts/desktop-smoke.json` (`secondaryCount: 5`). |
| Verificadores móviles estáticos | `OK` | `python -m unittest discover -s mobile/tools -p 'test_*.py' -v`: 13/13; `regenerar_movil.py --verificar`: OK; `verificar_arquitectura.py`: OK; `verificar_textos.py`: OK (381 textos, 5 artefactos de diseño). |
| Rust nativo de VXP-M | `FALLO` | `cargo check --workspace --manifest-path mobile\Cargo.toml --locked`: exit 101; `vxpm-respaldo/src/formato.rs:28` declara `MAGIC_RESPALDO: &[u8; 9] = b"VXPM"` (4 bytes). `cargo test` además falla por fixtures golden ausentes (`mobile/tests/golden/licencia.json` y `respaldo.json` no existen en el árbol) y por enlazado Windows de `vxpm-multilocal`/`vxpm-sync` con símbolos criptográficos sin resolver de `libcrypto.lib` (`OPENSSL_DIR=C:\ossl-mvx`). No se generaron bindings UniFFI. |
| Android: compilación, instalación y ejecución | `PENDIENTE` (bloqueado) | No se generó APK ni se instaló/ejecutó la app. Prerrequisitos ausentes observados: `sdkmanager.bat`, `emulator.exe`, `gradle.bat` no están en PATH; `ANDROID_HOME` y `ANDROID_SDK_ROOT` vacíos; solo hay JDK 25 y 8, no 17; `adb devices -l` no mostró dispositivos; `HypervisorPlatform=Disabled` y `VirtualizationFirmwareEnabled=False`. `gradlew.bat --version --no-daemon` con `GRADLE_USER_HOME` temporal intentó descargar `gradle-8.11.1-bin.zip` y no terminó en 20 s. Las descargas de command line tools y JDK 17 se cortaron/throttlearon (curl error 56, ~20–57 KB/s) y solo dejaron archivos parciales en temp. Además faltan `jniLibs` y bindings generados, y el workspace Rust móvil no compila (fila anterior). |
| iOS | `PENDIENTE` (excluido por solicitud) | Excluido explícitamente de esta pasada; requiere macOS/Xcode. |
| actionlint | `OK` | `actionlint .github/workflows/ci.yml .github/workflows/desktop.yml .github/workflows/mobile.yml`: exit 0 sin hallazgos. |
| zizmor | `OK` | `zizmor 1.33.1 .github/workflows`: exit 0, `No findings to report. Good job! (6 suppressed)` (offline). |
| cargo audit | `OK` (2 avisos permitidos) | `cargo audit --no-fetch --db <snapshot local>`: 0 vulnerabilidades y 2 avisos `unmaintained` permitidos (`chrono 0.4.46` RUSTSEC-2026-0543 y `rustls-pemfile 2.2.0` RUSTSEC-2025-0134), exit 0. |
| git diff --check | `OK` | Sin errores de whitespace. |
| AppImage Linux | `PENDIENTE` | No compilado ni ejecutado en este host Windows. |
| Revisión manual de accesibilidad y bandeja Desktop | `PENDIENTE` | No se hizo revisión manual de teclado, foco, temas claro/oscuro, reduced motion ni bandeja del EXE; contraste y E2E son automáticos. |

## Evidencia histórica de la pasada anterior — 2026-12-31

Entorno: Windows, PowerShell 7; Node.js `v26.15.0`, npm `12.2.3`, Rust/Cargo `1.100.1`,
Python `3.14.11`, WebView2 `159.0.4402.78` y Chromium de Playwright. HEAD
`c603931d6733932c24586642b70923403e88f5ef` con cambios sin confirmar en ese momento.
Los logs saneados de esta pasada están en `artifacts/host-*.log`,
`artifacts/desktop-smoke.json`, `artifacts/desktop-primary.log` y
`artifacts/desktop-secondary.log` (carpeta ignorada por Git); no incluyen contraseñas,
tokens ni bases SQLite.

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Dependencias web | `OK` | `npm --prefix apps/web ci --no-audit --no-fund`: instalación completada. |
| Svelte y TypeScript | `OK` | `npm --prefix apps/web run check`: 0 errores y 0 advertencias. |
| Pruebas web y cobertura | `OK` | `npm --prefix apps/web run test:coverage`: 27 archivos, 149/149 pruebas; 81.47% statements, 70.4% branches, 82.11% functions, 85.34% lines. |
| Build web | `OK` | `npm --prefix apps/web run build`: build de producción completado en `apps/web/build`. |
| Pruebas Node de scripts | `OK` | `node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs scripts/backup-contract.test.mjs scripts/demo-authorization.test.mjs scripts/dev-api.test.mjs`: 29/29 pruebas. |
| Seed demo dos años | `OK` | `node scripts/seed-demo.mjs --output artifacts/vxp-demo-2years.json`: 730 días, 14 productos activos, 8 clientes, 1648 ventas (14 canceladas), 2 sucursales, 21 reposiciones, 5 usuarios/instancias secundarias. |
| Contrato OpenAPI | `OK` | `node scripts/check-api-contract.mjs`: 53 rutas Rust y 53 paths OpenAPI. |
| Contraste WCAG | `OK` (automático) | `node scripts/check-contrast.mjs`: 40 pares, 0 FAIL. No sustituye la revisión manual de accesibilidad. |
| API demo Node + Vite | `OK` (solo demo) | `scripts/dev-api.mjs` en `127.0.0.1:8787`: `/healthz` `status=ok database=ok (demo)`. Vite dev en `127.0.0.1:4175`: `/` 200 y proxy `/healthz` `ok`; `owner-setup` creó Jefe, producto `SMOKE-DEMO-1` creado y leído por el proxy. No valida Rust. |
| Servidor Rust/SQLite | `OK` | `target/debug/vxp-server.exe` con `VXP_DB_PATH` temporal en `127.0.0.1:8787`: `/healthz` `status=ok database=ok`; PWA mismo origen `/`, `/sw.js`, `/manifest.webmanifest`, `/spa.html`, `/ventas.html` 200; `seed-demo.mjs --apply --replace` `applied=True products=14 sales=1648 users=10`; API autenticada Admin con 14 productos y 1648 ventas; `/api/no-existe` 404. Log `artifacts/host-rust-proxy-smoke.log`. |
| Proxies Node demo (5) | `OK` (solo Node demo) | `SECONDARY_COUNT=5 SECONDARY_BASE_PORT=8788 node scripts/dev-secondary.mjs` contra el servidor Rust anterior: 5/5 proxies con healthz, PWA, autenticación compartida y productos; POST en `8788` leído en `8792`. No son el EXE Desktop. |
| Rust fmt | `OK` | `cargo fmt --all -- --check`: sin diferencias. |
| Rust check | `OK` | `cargo check --workspace --locked`: compilación exitosa; única advertencia `missing_docs` en la dependencia de ruta `mobile/rust/crates/vxpm-core/src/rol.rs:128`. |
| Rust test | `OK` | `cargo test --workspace --locked`: 88/88 pruebas (3 `vxp-contracts`, 3 `vxp-core`, 10 `vxp-desktop`, 62 `vxp-server`, 10 `vxp-web-core`). |
| Rust clippy | `OK` | `cargo clippy --workspace --all-targets --locked -- -D warnings`: exit 0. |
| Compilación servidor Rust | `OK` | `cargo build -p vxp-server --locked`: binario `target/debug/vxp-server.exe` compilado. |
| EXE Desktop Windows | `OK` | `cargo build -p vxp-desktop --release --locked` (1m24s) y `./scripts/test-desktop.ps1 -SecondaryCount 5`: subsistema GUI 2, primaria `18787` (PID 18376) y 5 secundarias `15174`–`15178` (PIDs 16004/19088/16908/16012/16224) con healthz, PWA, autenticación compartida, producto `DESKTOP-1` y sin SQLite local. Evidencia `artifacts/desktop-smoke.json` (`secondaryCount: 5`). |
| Venta idempotente Desktop (5 secundarias) | `OK` | Smoke adicional con el EXE release: primaria `18887`, secundarias `15274`–`15278`; venta repetida devolvió el mismo id, stock final 9000 por producto y sin SQLite/caché local; procesos y datos temporales eliminados. |
| E2E Playwright | `OK` | `npm --prefix apps/web run test:e2e`: 1 prueba pasada (`tests/critical-flow.spec.ts:3`, flujo de producto y venta, 6.0s). |
| Verificadores móviles estáticos | `OK` | `python -m unittest discover -s mobile/tools -p 'test_*.py' -v`: 13/13; `verificar_arquitectura.py`: OK; `verificar_textos.py`: OK (381 textos, 5 artefactos de diseño). |
| Rust/Gradle/Swift nativos de VXP-M | `PENDIENTE` | No ejecutados en esta pasada; corresponden a CI o hosts nativos según la regla 9. |
| actionlint | `OK` | Release oficial `v1.7.12` Windows amd64 con SHA-256 verificado (`6e7241b5…d22f6e9`): `actionlint .github/workflows/ci.yml .github/workflows/desktop.yml .github/workflows/mobile.yml` exit 0 sin hallazgos. |
| zizmor | `OK` | `zizmor 1.33.1` instalado desde PyPI en venv temporal: `zizmor .github/workflows` exit 0, `No findings to report. Good job! (6 suppressed)` (modo offline). |
| Auditorías npm | `OK` | `npm --prefix apps/web audit` y `npm --prefix apps/web audit --omit=dev`: `found 0 vulnerabilities` en ambas. |
| cargo audit | `OK` (2 avisos permitidos) | `cargo-audit 0.23.0` instalado con `cargo install --locked`; `cargo audit --no-fetch --db <snapshot local del 2026-12-16>`: 1654 avisos, 486 dependencias, 0 vulnerabilidades y 2 avisos `unmaintained` permitidos (`chrono 0.4.46` RUSTSEC-2026-0543 y `rustls-pemfile 2.2.0` RUSTSEC-2025-0134), exit 0. La descarga de un snapshot nuevo desde GitHub no terminó en tiempo razonable. Log `artifacts/host-cargo-audit.log`. |
| Revisión manual de accesibilidad y bandeja Desktop | `PENDIENTE` | No se hizo revisión manual de teclado, foco, temas claro/oscuro, reduced motion ni bandeja del EXE; contraste y E2E son automáticos. |

## Evidencia histórica de la pasada anterior — 2026-12-28

Entorno: Windows, PowerShell 7; Node.js `v26.15.0`, npm `12.2.3`, Rust `1.100.1`,
Cargo `1.100.1`. La compilación Rust usó `--locked --offline` con un `CARGO_TARGET_DIR`
y un `CARGO_HOME` temporales para no compartir bloqueos con otro proceso de Cargo.
Esta tabla pertenece a una pasada anterior y no describe el HEAD actual.

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Svelte y TypeScript | `OK` | `npm --prefix apps/web run check`: 0 errores y 0 advertencias. |
| Pruebas web y cobertura | `OK` | `npm --prefix apps/web run test:coverage`: 9 archivos, 70/70 pruebas; 79.88% statements, 71.29% branches, 79.9% functions, 84.59% lines. |
| Build web | `OK` | `npm --prefix apps/web run build`: build completado; aviso `adapter_fallback_overwrites` sobre `index.html`. |
| Seed e importador SQLite demo | `OK` | `node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs`: 9/9. |
| Contrato OpenAPI | `OK` | `node scripts/check-api-contract.mjs`: 36 rutas Rust y 36 paths OpenAPI. |
| Contraste WCAG | `OK` | `node scripts/check-contrast.mjs`: 40 pares, 0 FAIL. |
| E2E | `OK` | `npm --prefix apps/web run test:e2e`: 1 test pasado (`critical-flow.spec.ts`, flujo de producto y venta). |
| Rust fmt | `OK` | `cargo fmt --all -- --check`: sin diferencias. |
| Rust check | `OK` | `cargo check --workspace --locked --offline`: compilación exitosa sin advertencias. |
| Rust test | `OK` | `cargo test --workspace --locked --offline`: 49/49 pruebas (9 `vxp-core`, 5 `vxp-desktop`, 35 `vxp-server`). |
| Rust clippy | `OK` | `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`: sin advertencias. |
| EXE Desktop Windows | `PENDIENTE` | No se compiló ni ejecutó el EXE portable en esta pasada. |
| Revisión manual de accesibilidad | `PENDIENTE` | No se hizo revisión manual de teclado, foco y ambos temas en esta pasada. |
| Auditorías npm y cargo audit | `PENDIENTE` | No se reejecutaron en esta pasada. |

## Historial de la pasada anterior — 2026-12-18

> Registro histórico del trabajo offline por sucursal y de reservas/restauración en la rama
> `arena/cb0f835a-vxp`, con base `bc4b5b824068801183a473130b54fbac897069fb`.
> Este bloque no describe la rama actual ni certifica las superficies no ejecutadas.

La pasada ajustó la caché, la cola y los refrescos para capturar la sucursal de cada
operación; `syncInFlight` y los IDs de respuesta se aíslan por sucursal. También
cubrió agregación y filtrado de reservas, consumos y restauración, incluidos ventas
legacy mixtas y el residuo legacy. La regla de transferencias pendientes se conservó
sin cambios. Se añadió regresión para dos sincronizaciones paralelas (`main` y
`branch-b`) sin compartir colas, cabeceras `X-Branch-Id` ni remapeos de IDs.

Entorno de aquella pasada: sandbox Linux, Node.js y npm del repositorio; no se ejecutó
Cargo/Rust. Resultados observados en el árbol de trabajo de aquella pasada:

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Pruebas web completas | `OK` | `npm test -- --run` desde `apps/web`: 9 archivos, 70/70 pruebas. |
| Regresiones dirigidas | `OK` | `npm test -- --run src/lib/api.client.test.ts src/lib/offline.inventory.test.ts`: 2 archivos, 26/26 pruebas. |
| Svelte y TypeScript | `OK` | `npm run check` desde `apps/web`: 0 errores y 0 advertencias. |
| Build web | `OK` | `npm run build` desde `apps/web`: build completado; aviso `adapter_fallback_overwrites` sobre `index.html`. |
| Seed e importador SQLite demo | `OK` | `node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs`: 9/9; no valida el servidor Rust. |
| Sintaxis Node y contrato OpenAPI | `OK` | `node --check scripts/dev-api.mjs`, `node --check scripts/seed-sqlite.mjs` y `node scripts/check-api-contract.mjs`: 36 rutas Rust y 36 paths OpenAPI. |
| API demo HTTP | `OK` (solo demo Node) | Smoke contra `scripts/dev-api.mjs` en `0.0.0.0:8787`: restore mixto con residuo y detalle, cancelaciones y transferencia entre sucursales; `ok:true`, final `onHand=20`, `reserved=7`, `consumed=0`, transferencia origen/destino `8/2`. No valida Rust. |
| Integridad del diff | `OK` | `git diff --check`: sin errores. |

**Pendientes de aquella pasada:** Cargo/rustc/rustfmt/clippy y las pruebas Rust del workspace;
migraciones reales y backup/restore Rust; E2E/Playwright y revisión visual/accesibilidad;
Desktop/EXE Windows y sus secundarias. Estas validaciones no se dan por superadas por las
pruebas web, Node, la API demo ni por evidencia histórica de otra PC.

Al integrar `origin/main` (`e6c65f9`), se corrigió `apps/web/tsconfig.json` para
conservar `$app/tsconfig`: la ruta `.svelte-kit/tsconfig.json` incorporada desde
`main` producía `tsconfig_extends_missing`. Tras esa corrección se repitieron las
pruebas web (**70/70**), `svelte-check` (**0 errores/0 advertencias**) y el build
web (**OK**). La evidencia de `main` sobre Rust no se atribuye a este árbol.

## 1. Reglas de trabajo

1. Trabaja desde la raíz del repositorio y en la rama activa; no cambies de rama.
2. Conserva `apps/web`, `crates/vxp-core`, `crates/vxp-server` y la extensión `mobile/`. El envoltorio Windows existente es `crates/vxp-desktop`; VXP-M es un workspace móvil independiente y no debe sustituir ni simular su integración con `vxp-core`.
3. Mantén las reglas de productos, stock, ventas, revisiones, reportes y exportaciones. No añadas módulos IPV no solicitados.
4. La PWA conserva caché y cola offline. El servidor Rust/SQLite es autoritativo al recuperar la conexión.
5. Los roles canónicos son `admin`, `jefe`, `supervisor`, `economico`, `contador`, `auditor`, `almacenero` y `vendedor`; `manager`, `operator` y `reader` se conservan para bases legacy. `admin` es la cuenta técnica del desarrollador y `jefe` la del dueño del negocio. La autenticación usa una sesión de usuario bearer.
6. No uses relay, VPS, nube o datos móviles para la sincronización local. Usa una LAN de confianza o TLS.
7. No guardes contraseñas, tokens, bases SQLite, datos personales o secretos en logs y capturas.
8. Instalar dependencias no equivale a ejecutar pruebas. Registra `OK`, `FALLO` o `PENDIENTE`, commit, superficie y entorno, comando, versión y salida real.
9. La demo JavaScript, el servidor Rust/SQLite, el EXE Windows y VXP-M son superficies distintas. No transfieras un resultado de una a otra; Rust, Gradle y Swift de VXP-M se verifican por separado en CI o hosts nativos.

## 2. Skills aplicadas al proyecto

| Skill adjunta | Aplicación en VXP |
|---|---|
| `product-craft` | [`design-system.md`](design-system.md) centraliza tokens y reglas UI/UX/IX; conserva estados, feedback, accesibilidad y movimiento reducido. |
| `security-baseline` | Conserva autorización en servidor, consultas parametrizadas, Argon2id, hash de tokens, CORS explícito y exports CSV. La revisión de `extended.rs` es estática; las pruebas de abuso y la validación dinámica de autorización requieren ejecución independiente. |
| `sql-databases` | SQLite usa WAL en bases de archivo, foreign keys, `busy_timeout`, `synchronous=NORMAL` y transacciones `Immediate`; en `:memory:` WAL no está disponible. No se aplica sintaxis PostgreSQL ni una migración `STRICT` sin tarea aparte. |
| `github-actions-ci` | Permisos mínimos, concurrencia, timeouts, checkout sin credenciales persistidas y acciones fijadas por SHA. Dependabot cubre Actions, npm en `/apps/web` y cargo en `/`. CI incluye un job `workflow-linters` con descargas fijadas de `actionlint` y `zizmor`; en la pasada local del 2026-12-31 se ejecutaron `actionlint 1.7.12` y `zizmor 1.33.1` sobre `.github/workflows` con resultado `OK`. |
| `git-workflow` | Commits atómicos y revisión de PR; la rama Arena asignada no se renombra ni se reescribe sin solicitud expresa. |
| `rust-engineering` | Se respeta `edition = "2021"`. La validación local requiere Rust stable; los resultados de CI no sustituyen esa ejecución. No se migra a Rust 2024 en esta tarea. |
| `svelte-sveltekit` | El manifiesto del árbol de trabajo declara Svelte 5.63.0 y SvelteKit 3.7.0; las pruebas web actuales validan ese árbol. Esta fila no certifica por sí sola la finalización de R-14 ni de una migración de sintaxis legacy. |

Las recomendaciones de las skills que exigen cambiar stack, ramas o infraestructura no se ejecutan automáticamente. Toda migración de ese tipo requiere solicitud expresa y validación independiente.

La revisión estática de `extended.rs` muestra nombres de tabla dinámica solo mediante el enum `ContactKind` con una allowlist fija (`customers`/`suppliers`); los IDs y valores usan parámetros. Esto no equivale a ejecutar las pruebas de abuso Rust, que quedan pendientes en este sandbox; la evidencia histórica de PC no las sustituye para el árbol actual.

La auditoría de dependencias debe repetirse ante cada cambio de dependencias y registrar fecha, commit y salida sanitizada. El [PR #16](https://github.com/rmdvcd/VXP/pull/16) documentó hallazgos de desarrollo y su corrección queda como seguimiento separado. No apliques `npm audit fix --force` sin una tarea de actualización y pruebas explícitas.

## 3. Registro de validaciones

> La evidencia se registra por entorno y commit. No uses un resultado histórico para validar cambios posteriores.

> Las categorías siguientes son independientes: árbol actual, pasada anterior de este sandbox y evidencia histórica de PC.

### Evidencia heredada de `main` — no estado actual

> Esta subsección fue incorporada desde `main` y conserva evidencia histórica;
> no describe el árbol de trabajo actual sobre `301b588` con las correcciones de
> compatibilidad con `rusqlite` 0.41. Las filas siguientes no deben leerse como
> validación del árbol actual.

Base de partida: `68dd5f55c2c98b732d619b05812033769dfc9fac`; evidencia de `2026-12-18`, registrada antes del commit de publicación.

Entorno: sandbox Linux; Node.js `v26.15.0` y npm `12.2.3`, Rust `1.100.1`, Cargo `1.100.1`. Chromium no instalado para Playwright; EXE Desktop no ejecutado (requiere build release y WebView2).

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Svelte y TypeScript | `OK` | `npm --prefix apps/web run check`: 0 errores y 0 advertencias. |
| Pruebas unitarias | `OK` | `npm --prefix apps/web test`: 9 archivos y 70/70 pruebas. |
| Cobertura | `OK` | `npm --prefix apps/web run test:coverage`: 70/70; global 79.88% statements, 71.29% branches, 79.9% functions y 84.59% lines. |
| Build web | `OK` | `npm --prefix apps/web run build`: build completado (174 módulos SSR, 202 módulos client); aviso `adapter_fallback_overwrites` sobre `index.html`. |
| Seed e importador SQLite demo | `OK` | `node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs`: 9/9. |
| Contrato OpenAPI | `OK` | `node scripts/check-api-contract.mjs`: 36 rutas Rust y 36 paths. |
| Contraste WCAG | `OK` | `node scripts/check-contrast.mjs`: 40 pares, 0 FAIL. |
| Auditorías npm | `OK` | `npm --prefix apps/web audit --omit=dev` y `npm --prefix apps/web audit`: found 0 vulnerabilities. |
| Rust fmt | `OK` | `cargo fmt --all -- --check`: sin diferencias. |
| Rust check | `OK` | `cargo check --workspace --locked`: compilación exitosa (1 warning deprecado en `TimeoutLayer::new`). |
| Rust test | `FALLO parcial` | `cargo test --workspace --locked`: 48/49 tests pasaron; 1 fallo preexistente (`legacy_receipt_without_request_body_fails_closed` en `db.rs:1820`). |
| Rust clippy | `OK` | `cargo clippy --workspace --all-targets --locked -- -D warnings`: **OK** (warning deprecado `TimeoutLayer::new` corregido). |
| EXE Desktop Windows | `PENDIENTE` | Requiere Windows, PowerShell, Rust y WebView2; no ejecutado en este sandbox. |
| E2E y validación visual/accesibilidad | `PENDIENTE` | `npx playwright test`: falla `critical-flow.spec.ts:7` (botones no visibles en `acceso`); requiere navegador Chromium con display. |
| Acceso a ambas apps | `OK` | Web app en http://127.0.0.1:8080/ y API Rust en http://127.0.0.1:8787/ accesibles; proxy Vite /api → Rust OK; saludos y endpoints respondidos. |

**Módulos de la PWA (acceso, productos, ventas, clientes, proveedores, compras, reportes, usuarios, ajustes):** No se pudieron probar visualmente en el navegador por ausencia de Chromium/display. Las pruebas unitarias cubren la lógica de API, offline, sesión y componentes (70/70 pasan). La revisión visual de temas claro/oscuro, foco, anchos responsive y gráfico de área queda pendiente de ejecución con Playwright en una PC con Chromium.

**Capturas:** No se generaron capturas nuevas en esta ejecución por ausencia de navegador/display en el sandbox. Las capturas existentes del árbol actual se ubican en `artifacts/` (ignorado por Git), incluyendo `artifacts/review-01-panel.png`, `artifacts/review-02-productos.png`, `artifacts/review-03-producto-nuevo.png`, `artifacts/review-03-ventas.png`, `artifacts/review-04-clientes.png`, `artifacts/review-04-producto-creado.png`, `artifacts/review-05-proveedores.png`, `artifacts/review-05-ventas.png`, `artifacts/review-06-clientes.png`, `artifacts/review-06-compras.png`, `artifacts/review-07-proveedores.png`, `artifacts/review-07-reportes.png`, `artifacts/review-08-compras.png`, `artifacts/review-08-usuarios.png`, `artifacts/review-09-ajustes.png`, `artifacts/review-09-reportes.png`, `artifacts/review-10-tema-claro.png`, `artifacts/review-11-foco.png`, `artifacts/review-a11y-buttons.png`, `artifacts/review-acceso.png`, `artifacts/review-chart.png`, `artifacts/review-dark.png`, `artifacts/review-focus.png`, `artifacts/review-responsive-320.png`, `artifacts/review-responsive-390.png`, `artifacts/review-responsive-768.png` y `artifacts/review-responsive-1024.png`. No se atribuyen capturas antiguas a este diff.

### Validación histórica de una pasada de sandbox Linux (no es el árbol actual)

Estas filas describen un working tree anterior y no reutilizan ni sustituyen la evidencia actual del 2026-12-31.

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Web | `OK` | `npm --prefix apps/web run check`: 0 errores y 0 advertencias; `npm --prefix apps/web run test -- --run`: 24 archivos y 134 pruebas; `npm --prefix apps/web run build`: build completado. |
| E2E demo Node | `OK` | `VXP_CHROMIUM_PATH=/tmp/chromium LD_LIBRARY_PATH=/tmp/al2023/lib npm --prefix apps/web run test:e2e -- --workers=1`: 1 prueba `critical-flow.spec.ts` passed con Chromium 158.0.8127.0. Cubre Jefe, producto, venta y exportaciones CSV/JSON; no certifica el servidor Rust. |
| Contratos y seeds Node | `OK` | `node scripts/check-api-contract.mjs`: 53 rutas Rust y 53 paths OpenAPI. `node --test scripts/backup-contract.test.mjs scripts/seed-sqlite.test.mjs scripts/seed-data.test.mjs`: 16/16. |
| Verificadores móviles estáticos | `OK` | `python3 -m unittest discover -s mobile/tools -p 'test_*.py' -v`: 9/9; `verificar_arquitectura.py` y `verificar_textos.py`: OK. |
| Rust nativo | `PENDIENTE` | Se dispone de una toolchain temporal para parseo, pero `cargo check -p vxp-server --no-default-features` no pudo resolver dependencias porque el acceso a `index.crates.io` falló con TLS. `cargo metadata --no-deps --offline` reconoció 5 paquetes raíz y 9 móviles; no equivale a compilación ni pruebas. |
| Desktop nativo | `PENDIENTE` | No se compiló ni ejecutó el EXE/AppImage en esta pasada. |

### Evidencia histórica de la pasada de sandbox

Esta tabla pertenece a una pasada anterior y no describe el HEAD actual.

Base de la pasada: `b161f389852f0d4a0aac911febb70a1278af9e53`. Entorno: Node.js `v22.22.3` y npm `10.9.8`.

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Dependencias web | `OK` | `npm --prefix apps/web ci --no-audit --no-fund`: added 291 packages; no cambios en `package.json` ni `package-lock.json`. |
| Svelte y TypeScript | `OK` | `npm --prefix apps/web run check`: 0 errores y 0 advertencias. |
| Pruebas unitarias | `OK` | `npm --prefix apps/web run test:coverage`: 4 archivos y 29/29 pruebas. |
| Build web | `OK` | `npm --prefix apps/web run build`: build de producción completado; aviso de `adapter-static` sobre el fallback. |
| Seed e importador SQLite demo | `OK` | `node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs`: 7/7. No valida el servidor Rust. |
| Contrato OpenAPI | `OK` | `node scripts/check-api-contract.mjs`: 33 rutas Rust y 33 paths. |
| Pragmas SQLite | `OK` | Base temporal de archivo: `journal_mode=wal`, `foreign_keys=1`, `busy_timeout=5000`, `synchronous=1` (`NORMAL`). |
| Sintaxis YAML | `OK` | Parser YAML para CI, Desktop y Dependabot. |
| zizmor | `OK` | `zizmor 1.33.1 .github/workflows`: no findings; 4 suppressed. |
| Auditoría de producción | `OK` | `npm --prefix apps/web audit --omit=dev`: found 0 vulnerabilities. |
| Auditoría completa | `FALLO` | `npm audit`: 12 vulnerabilidades de desarrollo (2 bajas, 5 moderadas, 3 altas y 2 críticas). `npm audit fix --dry-run` solo propuso actualizaciones rompientes; no se aplicó ningún fix. |
| actionlint | `PENDIENTE` | Binario no instalado; la descarga del release oficial no está disponible en este sandbox. |
| Servidor Rust | `PENDIENTE en este sandbox` | `rustc` y `cargo` no están instalados; la evidencia `OK` de PC se conserva en la subsección siguiente. |
| EXE Desktop Windows | `PENDIENTE en este sandbox` | Requiere Windows, PowerShell, Rust y WebView2; la evidencia `OK` de PC se conserva en la subsección siguiente. |
| E2E y validación visual/accesibilidad | `OK` (evidencia histórica) | `npx playwright test` en `apps/web` con Chromium 1260; 1 test passed (critical product and sale flow). Capturas nuevas en `artifacts/` generadas al ejecutar el test. Este registro no valida el árbol actual. |

En la pasada anterior, Rust y Desktop quedaron `PENDIENTE`; el resultado E2E histórico se conserva por separado y no sustituye la validación actual, véase **Evidencia heredada de `main` — no estado actual**.

### Evidencia de PC heredada de main (2026-12-25)

Estas filas se conservan de `origin/main`. Fueron registradas en otra PC y no se reejecutaron en este sandbox; deben repetirse para validar el diff actual.

| Superficie | Resultado | Comando y salida observada |
|---|---|---|
| Servidor Rust | `OK` | `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked` (23 tests) y `cargo clippy --workspace --all-targets --locked -- -D warnings` OK. |
| EXE Desktop Windows | `OK` | `cargo build -p vxp-desktop --release --locked` y `./scripts/test-desktop.ps1` OK (1 primaria + 1 secundaria, subsistema GUI). |
| E2E y validación visual/accesibilidad | `PENDIENTE de reproducibilidad` | El registro heredado citaba `critical-flow.spec.ts + review-modules.spec.ts`, pero `review-modules.spec.ts` no existe en `apps/web/tests` del árbol actual. No se atribuye `OK` a esta versión; reejecutar `critical-flow.spec.ts` y la revisión de accesibilidad. |

### Inventario histórico de capturas (2026-12-25)

Este inventario se conserva de la evidencia de PC y no certifica que los archivos estén presentes en el árbol actual. Las capturas se guardan en `artifacts/`, ignorada por Git. Lista principal:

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

### Ratios de contraste WCAG 2.2 AA — registro histórico (2026-12-25)

Se calcularon 38 pares de color de la paleta CSS en esa ejecución. 8 pares no cumplen 4.5:1 para texto normal (cumplen 3:1 para texto grande, salvo los indicados). No es una medición del árbol actual.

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

La [CI del PR #16](https://github.com/rmdvcd/VXP/pull/16) reportó Web, Rust y Desktop en `OK`; es evidencia remota histórica y no sustituye las pruebas locales de esta pasada.

## 4. Preparación en la PC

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

## 5. Web, contrato y API demo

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

`--apply --replace` sustituye datos comerciales en la API de demostración; sin `--replace` se rechaza si ya existen. El seed crea cinco usuarios `secundaria-01`…`secundaria-05` como `vendedor` con overrides que reproducen las capacidades legacy `operator` y PIN demo `1234`; Admin y Jefe conservan credenciales independientes. Para cinco proxies Node de demostración, compila la web y ejecuta `SECONDARY_COUNT=5 SECONDARY_BASE_PORT=8788 node scripts/dev-secondary.mjs`; no los presentes como EXE Desktop.

Prueba acceso, productos, edición, stock, venta atómica, reportes, CSV/JSON, temas, teclado/foco y cola offline. Al recuperar red, comprueba el reenvío ordenado y que un conflicto detiene la cola.

## 6. Rust y servidor web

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

Para cargar el mismo historial en una base SQLite de demostración, ejecuta `VXP_API_URL=http://127.0.0.1:8787 node scripts/seed-demo.mjs --apply --replace` contra el servidor Rust. La carga usa el respaldo y, si `users` está vacío, conserva usuarios, sucursales y asignaciones; importar cuentas exige Admin+`users_manage` y no uses `--replace` si los datos comerciales deben conservarse.

Como artefacto demo local, con Node 22.5+ también puedes ejecutar `node scripts/seed-sqlite.mjs --input artifacts/vxp-demo-2years.json --output artifacts/vxp-demo-2years.db` y `node --test scripts/seed-sqlite.test.mjs`. Este importador no valida ni sustituye el servidor Rust.

## 7. EXE portable y dos instancias

Esta prueba requiere el **host Windows**, PowerShell, Rust y WebView2. Ejecuta:

```powershell
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run build
cargo test --workspace --locked
cargo build -p vxp-desktop --release --locked
./scripts/test-desktop.ps1
```

Abre `target/release/vxp-desktop.exe` sin argumentos para elegir primaria o secundaria en la interfaz. La release no muestra consola. El script copia solo el EXE a una carpeta aislada, inicia una primaria y una secundaria, comprueba el subsistema GUI del PE, la web y `/healthz`, y verifica que un producto creado en la primaria se lea mediante la secundaria. Acepta `-SecondaryCount N` (validado con `-SecondaryCount 5` en la pasada del 2026-12-31, puertos `15174`–`15178`). Los artefactos se guardan en `artifacts/` y no se versionan. Si no se ejecuta en Windows, deja esta superficie `PENDIENTE`.

## 8. E2E y accesibilidad

Desde la raíz, instala Chromium y ejecuta el flujo crítico:

```bash
cd apps/web
npx playwright install chromium
npm run test:e2e
cd ..
```

Playwright inicia la API demo y Vite mediante su configuración `webServer` cuando no hay servicios ya activos. Registra la salida real; una instalación de Chromium no equivale a un E2E pasado.

Revisa teclado, foco visible, etiquetas, nombres accesibles, contraste, temas claro/oscuro, reduced motion y anchos 320/390/768/1024 px. No afirmes certificación WCAG 2.2 AA solo por capturas o una auditoría automática.

## 9. CI

`.github/workflows/ci.yml` tiene tres jobs:

- **web:** auditorías npm, instalación, Svelte/TypeScript, Vitest/cobertura, contraste, build, contrato OpenAPI y Playwright.
- **rust:** `cargo audit`, rustfmt, check, tests, Clippy y contrato OpenAPI.
- **workflow-linters:** instala y ejecuta `actionlint` y `zizmor` con versiones y checksums fijados.

`.github/workflows/desktop.yml` añade la compilación y ejecución real en Windows del EXE portable y de las dos instancias. Estos jobs no sustituyen la ejecución local requerida para validar una PC concreta.

Revisa el log del job concreto que falló. Un workflow presente no demuestra ejecución exitosa; un job anterior fallido tampoco describe el estado actual. Los runs de CI no sustituyen la ejecución local requerida para validar una PC concreta.

## 10. Revisión con asistente de IA, capturas y cierre

1. Ejecuta un comando por vez y guarda su salida sanitizada en `artifacts/` si quieres revisarla después. No incluyas credenciales, tokens, bases SQLite ni datos personales.
2. Comparte con el asistente de IA de la PC el comando, la salida sanitizada completa y el diff relacionado. Usa esta consigna:

```text
Revisa el fallo de VXP sin ejecutar commits, push, merges ni cierre de PR.
Distingue error de código, dependencia, red, permiso o entorno.
Propón una corrección acotada y conserva las reglas offline e idempotencia.
No declares OK sin una nueva ejecución con salida observable.
```

3. El asistente puede diagnosticar y proponer cambios, pero el resultado `OK` exige ejecutarlo de nuevo y observar el resultado. Si no hay asistente o herramienta disponible, marca `PENDIENTE` con el motivo.
4. Conserva solo evidencia web relevante de la versión actual y registros sanitizados; las imágenes antiguas no validan el diff actual.
5. Una tarea solo se cierra con comando ejecutado, salida observada y evidencia saneada. No atribuyas resultados históricos a los cambios actuales.

## Pruebas fuera del alcance de un sandbox Linux y plan para la IA de tu PC

> Nota histórica: este apartado describe limitaciones de pasadas anteriores en sandbox Linux. En la PC Windows del 2026-12-31 se ejecutaron el workspace Rust, el servidor Rust/SQLite, el EXE Desktop con cinco secundarias y venta idempotente, el E2E Playwright, `actionlint`, `zizmor` y las auditorías npm; los resultados observables están en la tabla de la pasada actual. Siguen fuera de alcance la ejecución nativa Rust/Gradle/Swift de VXP-M y la revisión manual de accesibilidad/bandeja. La CI del PR #16 es evidencia remota histórica y no una certificación de tu PC.

Copia y pega esta consigna en el asistente de IA de tu PC:

```text
Trabaja en la PC Windows desde la raíz del repositorio y en la rama activa. No ejecutes commits, push, merges ni cierres de PR salvo que yo lo pida expresamente. No uses Docker, Compose, contenedores ni WSL2 como alternativa.

1. Prepara las dependencias y ejecuta las pruebas web desde la raíz:
   npm --prefix apps/web ci --no-audit --no-fund
   npm --prefix apps/web run check
   npm --prefix apps/web run test:coverage
   npm --prefix apps/web run build
   node --test scripts/seed-data.test.mjs scripts/seed-sqlite.test.mjs
   node scripts/check-api-contract.mjs

2. Ejecuta E2E y revisión de accesibilidad:
   cd apps/web
   npx playwright install chromium
   npm run test:e2e
   cd ..
   Comprueba teclado, foco, etiquetas, nombres accesibles, contraste, modos claro/oscuro, reduced motion y anchos 320/390/768/1024 px. No declares WCAG 2.2 AA solo por capturas o auditorías automáticas.

3. Para Rust, verifica Rust stable y Cargo y ejecuta por separado:
   rustc --version
   cargo --version
   cargo fmt --all -- --check
   cargo check --workspace --locked
   cargo test --workspace --locked
   cargo clippy --workspace --all-targets --locked -- -D warnings

4. Para el EXE Desktop, en Windows nativo con PowerShell, Rust y WebView2:
   npm --prefix apps/web ci --no-audit --no-fund
   npm --prefix apps/web run build
   cargo test --workspace --locked
   cargo build -p vxp-desktop --release --locked
   ./scripts/test-desktop.ps1
   Si se requiere la prueba de cinco secundarias Desktop reales, no uses los proxies Node de scripts/dev-secondary.mjs como sustituto: ejecuta una primaria y cinco procesos secundarios del EXE en los puertos 15174–15178, conectándolos a la misma primaria. Comprueba en cada secundaria /healthz, la PWA, la autenticación compartida, la lectura de un producto creado en la primaria y una venta idempotente sin duplicar stock. El script actual cubre una secundaria; si lo amplías para cinco, incluye el diff y vuelve a ejecutarlo.

5. Para lint de workflows, instala actionlint desde la release oficial de rhysd/actionlint, verifica su checksum y ejecuta:
   actionlint .github/workflows/*.yml
   Instala zizmor desde PyPI en un entorno virtual y ejecuta:
   zizmor .github/workflows
   Registra las versiones y la salida de ambas herramientas.

6. Para dependencias, ejecuta:
   npm --prefix apps/web audit
   npm --prefix apps/web audit --omit=dev
   No ejecutes npm audit fix --force. Si la remediación requiere cambios rompientes de SvelteKit, Vitest u otras dependencias, prepara una tarea aparte con diff, lockfile y pruebas; no la apliques sin solicitud expresa.

7. Devuelve una tabla con OK, FALLO o PENDIENTE, commit, superficie y entorno, comando, versión de la herramienta y salida real sanitizada. No declares OK sin una salida observable. Si falta Windows, Rust, Node, WebView2, Chromium o una herramienta de lint, marca PENDIENTE con el motivo. No guardes contraseñas, tokens, bases SQLite ni datos personales en logs o capturas.
```

La evidencia debe quedar en `artifacts/` solo si está ignorada por Git y sin secretos. Una instalación de dependencias, una compilación o un workflow presente no equivalen a una prueba superada.