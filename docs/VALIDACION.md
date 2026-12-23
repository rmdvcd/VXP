# Validación de la auditoría actual

Fecha: 2026-12-18

Rama: `arena/52445dc8-vxp`

Alcance: cambios de trabajo sin commit, push, merge ni cierre de PR.

Entorno observado: Node `v22.22.3`, npm `10.9.8`, Linux. `cargo`, `rustc`, `rustfmt`, `docker`, `podman`, `pwsh` y `powershell` no están disponibles. Los resultados siguientes corresponden a esta iteración; los runs y artefactos históricos no se usan como validación actual.

## Resultados ejecutados

| Estado | Superficie | Comando | Salida observada |
|---|---|---|---|
| OK | Types/Svelte | `npm --prefix apps/web run check` | `svelte-check found 0 errors and 0 warnings` |
| OK | Pruebas web | `npm --prefix apps/web run test:coverage` | 2 archivos, 16 tests pasados; cobertura 75.19 % statements/lines, 83.03 % branches y 81.39 % functions |
| OK | Build PWA | `npm --prefix apps/web run build` | Vite completó el build y adapter-static escribió `apps/web/build` |
| OK | Contrato | `node scripts/check-api-contract.mjs` | `API contract OK: 19 rutas Rust y 19 paths OpenAPI.` |
| OK | Sintaxis y diff | `node --check scripts/dev-api.mjs`, `node --check scripts/check-api-contract.mjs`, `node --check apps/web/static/sw.js`, `git diff --check` | Exit code `0`; sin errores de sintaxis ni whitespace |
| OK | API demo real | `PORT=18789 node scripts/dev-api.mjs` + solicitudes HTTP de regresión | `Demo raw-body/idempotency regression OK: identical replay, changed-body 409, cross-operation 409, 204 and stock atomicity` |
| OK | Compose estructural | PyYAML sobre `docker-compose.yml` | YAML válido; 5 servicios y perfil `test` presentes. No equivale a `docker compose config` ni a una ejecución Docker. |
| OK | Assets compilados | `npm --prefix apps/web run preview -- --port 5174` + solicitudes HTTP | `/`, `/productos`, `/acceso`, manifiesto, service worker e iconos respondieron `200` con contenido no vacío |
| OK | Service worker simulado | Script Node inline con `vm`, `Cache Storage` simulado y `QuotaExceededError` | Navegación y assets online conservaron la respuesta del servidor; el fallback offline de navegación siguió funcionando |

La prueba de API demo verificó reintentos idénticos, rechazo `409` al cambiar el cuerpo o la operación con la misma clave, stock no duplicado y `204` sin cuerpo. Una regresión adicional comprobó que un campo JSON adicional se conserva en el reintento idéntico y produce `409` al quitarlo con la misma clave. Las pruebas web incluyen lectura online y mutación offline con caché llena.

## Pendientes y limitaciones

| Estado | Superficie | Comando o requisito | Motivo y salida real |
|---|---|---|---|
| PENDIENTE | Docker Desktop | `docker compose config --quiet`, `docker compose --profile test run --rm test-web`, `test-rust` y `test-e2e` | `docker=NOT FOUND` y `podman=NOT FOUND`; los servicios del perfil `test` están documentados, pero Compose y sus pruebas no se ejecutaron en este entorno. |
| PENDIENTE | Rust | `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings` | El entorno informa `cargo=NOT FOUND`, `rustc=NOT FOUND` y `rustfmt=NOT FOUND`; no se compiló ni ejecutó Rust, incluidos los nuevos casos de cuerpo crudo y legacy. |
| FALLO | Instalación previa de Chromium | `cd apps/web && npx playwright install chromium` | Exit code `1` en el intento previo: `ECONNRESET` al conectar con `cdn.playwright.dev:443`; no se descargó Chromium. No se repitió en esta limpieza. |
| PENDIENTE | E2E Playwright | `npm --prefix apps/web run test:e2e` | No se ejecutó porque Chromium no está instalado y su descarga falló. El resultado histórico no se atribuye a este diff. |
| PENDIENTE | EXE y dos instancias | `cargo build -p vxp-desktop --release --locked` y `./scripts/test-desktop.ps1` | Requieren Rust y Windows; `pwsh` y `powershell` no están disponibles. El smoke test fue actualizado, pero no ejecutado. |
| PENDIENTE | Accesibilidad manual | Revisar teclado, foco, contraste y anchos 320/390/768/1024 px con navegador y axe cuando esté disponible | No hay navegador disponible para esta iteración; `svelte-check` no equivale a certificación WCAG. |

## Criterio de cierre

La PWA, las pruebas unitarias, el build, el contrato y la API demo tienen resultados `OK` arriba. Docker, Rust, EXE portable, E2E y revisión visual manual permanecen `PENDIENTE` hasta ejecutarse en un entorno con las herramientas indicadas. No se declara ejecutado Compose ni validadas la compilación Rust, el EXE actual o las pruebas Docker. Las 15 capturas históricas de `capturas/web/` se retiraron; no se usan como evidencia de este diff.
