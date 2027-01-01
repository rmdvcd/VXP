# Recomendaciones de mejora para VXP

> Documento de trabajo para ejecutar las mejoras detectadas en el análisis estático del repositorio.
> **Commit base del análisis:** `e1fce08` (`main`, árbol limpio frente a `origin/main`).
> **Fecha del análisis:** 25-12-2026.
> **Alcance:** PWA SvelteKit + servidor Rust/Axum + SQLite + EXE portable Tauri para Windows.
> Este documento no modifica el código ni autoriza commits, push, merges ni cierres de PR.

---

## Cómo usar este documento con arena.ai

1. Abre **una sesión o tarea de Arena por cada bloque `R-XX`**. No mezcles varias tareas grandes en una sola ejecución.
2. Adjunta o deja accesible el repositorio y estos archivos de contexto: `AGENTE.md`, `design-system.md`, `docs/ARQUITECTURA.md`, `docs/Especificacion-proyecto.md` y `README.md`.
3. Copia el bloque **“Prompt para arena.ai”** completo en la tarea. Cada prompt es autocontenido, pero las reglas de `AGENTE.md` y este documento tienen prioridad.
4. Exige a Arena que devuelva: resumen del diff, archivos tocados, comandos ejecutados con su salida real y estado `OK` / `FALLO` / `PENDIENTE`. No aceptes `OK` sin salida observable.
5. Los commits, PRs o merges solo se hacen si el usuario lo pide explícitamente en esa sesión (`AGENTE.md`).
6. Ejecuta en el orden sugerido (sección [Orden recomendado](#orden-recomendado)). Si Arena no tiene acceso a red, Rust, Windows o Chromium, la tarea correspondiente debe terminar en `PENDIENTE` con el motivo, no en `OK` simulado.

### Reglas no negociables para todas las tareas

- **No reintroducir** Docker/Compose/WSL2, Android, iOS, UniFFI, emparejamiento de dispositivos ni Appetize.
- **No migrar a Rust 2024** ni cambiar `edition = "2021"` sin solicitud expresa.
- **No ejecutar `npm audit fix --force`** ni aplicar fixes rompientes de dependencias sin una tarea y autorización específicas.
- **No cambiar el stack** (PWA SvelteKit + Rust/Axum + SQLite + envoltorio Tauri Windows) ni introducir un backend en la nube.
- **No romper el modo offline** de la PWA: caché + cola de operaciones pendientes + idempotencia deben seguir funcionando.
- **No inventar datos ni resultados de pruebas.** Registrar `OK`, `FALLO` o `PENDIENTE` con commit, superficie, entorno, comando, versión y salida real sanitizada (`AGENTE.md`).
- **No guardar** contraseñas, tokens, bases SQLite ni datos personales en logs, capturas o commits.
- **No hacer commits, push, merge ni cierre de PR** sin que el usuario lo pida en esa conversación.

### Mapa de tareas

| ID | Prioridad | Esfuerzo | Depende de | Objetivo | Superficie |
|---|---|---|---|---|---|
| R-01 | P0 | S | — | Sincronizar evidencia y documentación (`review-modules.spec.ts`, especificación) | Docs |
| R-02 | P0 | M | — | Endurecer autenticación: rate limiting, timing uniforme, límites y auditoría | Rust |
| R-03 | P0 | M | — | Cabeceras de seguridad HTTP, CSP web y CSP de Tauri | Rust + Web + Tauri |
| R-04 | P0 | S/M | — | Corregir contraste WCAG AA y automatizar su verificación | Web + diseño |
| R-05 | P0 | M | — | CI y cadena de suministro: auditorías, linters de workflows, Dependabot, toolchain | CI |
| R-06 | P0* | L | Autorización expresa | Actualización mayor del toolchain frontend vulnerable | Web |
| R-07 | P1 | M/L | — | Migraciones SQLite versionadas + `STRICT`/`CHECK` + integridad de backup | Rust/SQLite |
| R-08 | P1 | S/M | R-07 | Poda de `operation_receipts` y versionado/verificación de backups | Rust/SQLite |
| R-09 | P1 | M | — | Cobertura real de `src/lib` y E2E de offline, roles y recuperación | Web/tests |
| R-10 | P1 | M | R-03 | Endurecer servidor/Desktop: apagado ordenado, timeouts, composición común | Rust/Tauri |
| R-11 | P1 | S/M | — | Contrato OpenAPI más estricto (métodos, seguridad, esquemas) | API/scripts |
| R-12 | P1/P2 | L | R-07, R-11 | Paginación de listados y CRUD completo de usuarios | API + Web |
| R-13 | P2 | M | — | UX de caja: importes en unidades monetarias, cliente en detalle, limpiar `/promo`, sync | Web |
| R-14 | P2 | M/L | R-06 recomendado | Migrar sintaxis legacy Svelte a runes/eventos modernos | Web |
| R-15 | P2 | M | R-07 | Reportes diarios con zona horaria/DST correctos | Rust + Web |

\* R-06 es P0 por seguridad, pero requiere autorización expresa y ventana propia por ser una actualización mayor.

---

# P0 — Correcciones inmediatas y de bajo riesgo

## R-01 — Sincronizar evidencia y documentación

**Prioridad:** P0 · **Esfuerzo:** S · **Depende de:** —

**Problema detectado**
- `AGENTE.md:73` declara E2E `OK` con `critical-flow.spec.ts + review-modules.spec.ts`, pero `apps/web/tests/` solo contiene `setup.ts` y `critical-flow.spec.ts`. La evidencia no es reproducible.
- `docs/Especificacion-proyecto.md:82-85` mantiene pendientes `Cargo.lock`, `rustfmt`, `cargo check/test/clippy`, EXE portable y revisión de accesibilidad, mientras `AGENTE.md:71-73` registra `OK` para Rust/EXE/E2E en PC.
- `AGENTE.md:61-62` marca Rust/EXE como pendientes por falta de Rust en el sandbox documentado; el entorno actual sí dispone de `rustc`/`cargo 1.100.1`, lo que evidencia que la evidencia se generó en otro entorno.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md completo, docs/Especificacion-proyecto.md y docs/ARQUITECTURA.md antes de cambiar nada.

Objetivo (R-01): dejar la evidencia y la documentación coherentes con el árbol actual, sin tocar código de producción.

Pasos:
1. Verifica si existe apps/web/tests/review-modules.spec.ts. Si no existe, corrige AGENTE.md para que la fila de E2E no cite ese archivo como parte de una ejecución OK. No inventes pruebas ni declares OK algo no ejecutado.
2. Revisa las filas de evidencia de AGENTE.md y los checkboxes de docs/Especificacion-proyecto.md (líneas 82-85). Distingue claramente: (a) evidencia de este entorno/sandbox, (b) evidencia histórica de PC en main, (c) pendiente de reejecución. Elimina contradicciones sin borrar historial útil.
3. Añade o aclara una sección de evidencia con fecha, commit, superficie, entorno y versiones de herramientas (Node/npm/Rust). Si en este entorno hay Rust y Windows, reejecuta las comprobaciones Rust/EXE y registra la salida real; si no, deja PENDIENTE con el motivo.
4. No cambies el código fuente, workflows ni configuración en esta tarea.

Reglas de AGENTE.md: no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.

Entrega: diff resumido, archivos tocados y comandos ejecutados con salida real.
```

**Criterios de aceptación**
- `AGENTE.md` no atribuye `OK` a un archivo de test inexistente.
- `docs/Especificacion-proyecto.md` y `AGENTE.md` describen el mismo estado con distinción explícita de entorno/fecha.
- No se modifica código de producción.

**Validación**
```bash
git diff -- AGENTE.md docs/Especificacion-proyecto.md
git status --short
```

---

## R-02 — Endurecer autenticación (rate limiting, timing uniforme, límites y auditoría)

**Prioridad:** P0 · **Esfuerzo:** M · **Depende de:** —

**Problema detectado**
- `/api/auth/login` no tiene rate limiting ni bloqueo; `handlers.rs:252`.
- Si el usuario no existe, `login` responde `401` sin ejecutar Argon2 (`handlers.rs:258-261`), creando un oráculo de tiempos y permitiendo enumerar usuarios. Si existe, `verify_password` ejecuta Argon2 costoso (`auth.rs:38-46`).
- No se observan límites máximos de longitud para `username`/`password` en login ni para el body de credenciales (`handlers.rs:252-291`).
- `Argon2::default()` (`auth.rs:32,42`) usa Argon2id con parámetros por defecto no explícitos.
- No se registran intentos fallidos de autenticación en la auditoría existente.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, crates/vxp-server/src/auth.rs, handlers.rs, error.rs, lib.rs y db.rs.

Objetivo (R-02): endurecer la autenticación del servidor Rust sin cambiar el modelo de sesiones ni la API pública.

Implementa:
1. Rate limiting para /api/auth/login, /api/auth/setup y /api/auth/owner-setup con backoff progresivo y bloqueo temporal. Puede ser en memoria en AppState (documenta que es por proceso) o en SQLite si prefieres persistencia; elige la opción más simple y robusta y justifícala. Clave recomendada: usuario normalizado + origen/peer si está disponible, sin confiar ciegamente en cabeceras X-Forwarded-For.
2. Respuesta uniforme ante usuario inexistente: ejecuta una verificación Argon2 dummy con un hash válido precalculado antes de devolver 401, para reducir la diferencia de tiempos. Mantén el mismo mensaje de error para usuario inexistente y contraseña incorrecta.
3. Límites estrictos de longitud y tamaño: username y password con máximos razonables, y límite de body para rutas de autenticación (usa DefaultBodyLimit o middleware equivalente). Documenta los valores.
4. Registra intentos fallidos de login (y bloqueos) en la auditoría si la tabla/estructura existente lo permite; si no, explica la alternativa y añade la migración mínima necesaria solo si es imprescindible.
5. Añade un error HTTP 429 en error.rs si hace falta y pruebas unitarias/integración en Rust que cubran: bloqueo tras N intentos, usuario inexistente con trabajo de hash equivalente (o al menos que se ejecuta el camino dummy), límites de tamaño y que un login correcto sigue funcionando.

Validación obligatoria: cargo fmt --all -- --check; cargo test --workspace --locked; cargo clippy --workspace --all-targets --locked -- -D warnings. Registra salida real o marca PENDIENTE si falta el toolchain.

Restricciones: no cambies el formato de AuthResponse, no introduzcas dependencias innecesarias, no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- Tras un número configurable de intentos fallidos, `login` responde `429` de forma temporal; un login correcto posterior funciona tras el bloqueo.
- Usuario inexistente y contraseña incorrecta tienen el mismo status, mensaje y un costo de hash comparable.
- El body de credenciales y las longitudes están acotados.
- Hay pruebas nuevas y la suite Rust queda en `OK` (o `PENDIENTE` justificado).

**Validación**
```bash
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

---

## R-03 — Cabeceras de seguridad HTTP, CSP web y CSP de Tauri

**Prioridad:** P0 · **Esfuerzo:** M · **Depende de:** —

**Problema detectado**
- El servidor Axum no añade CSP, `X-Content-Type-Options`, `X-Frame-Options`/`frame-ancestors`, `Referrer-Policy`, `Permissions-Policy` ni HSTS; `lib.rs:45-70,150-155` solo compone CORS y tracing.
- `apps/web/src/app.html` no define CSP.
- `crates/vxp-desktop/tauri.conf.json:12` permite `connect-src ... http: https:` (cualquier host) y `withGlobalTauri: true` (`tauri.conf.json:9`).
- El token de sesión está en `sessionStorage` (`api.ts:87-93`); un XSS podría exfiltrarlo con la CSP actual.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, crates/vxp-server/src/lib.rs, handlers.rs, crates/vxp-desktop/src/windows_app.rs, crates/vxp-desktop/tauri.conf.json, apps/web/src/app.html, apps/web/svelte.config.js, apps/web/src/lib/api.ts y apps/web/vite.config.ts.

Objetivo (R-03): añadir cabeceras de seguridad en el servidor y endurecer la CSP de la PWA y del EXE sin romper la aplicación.

Implementa:
1. Un middleware/inyección de cabeceras en vxp-server que aplique a las respuestas HTML y de la PWA: X-Content-Type-Options: nosniff, Referrer-Policy: no-referrer (o strict-origin-when-cross-origin si algo lo requiere; justifícalo), X-Frame-Options: DENY, frame-ancestors 'none', Permissions-Policy restrictiva y una CSP efectiva. Para XSS, evita unsafe-eval y evalúa unsafe-inline solo para estilos si es imprescindible por los atributos style existentes.
2. Si el build estático de SvelteKit incluye scripts inline, usa la configuración kit.csp de svelte.config.js en modo hash (o la estrategia equivalente verificada) y asegúrate de que la CSP del servidor y la del HTML no se contradigan. La meta CSP y la cabecera HTTP se intersectan: comprueba en navegador real que no se bloquea nada.
3. Aplica las mismas cabeceras a la PWA embebida y servida por la primaria de vxp-desktop (que hoy usa handlers::router directamente en windows_app.rs:409). Si es posible, extrae una función de composición compartida para no duplicar políticas.
4. Endurece tauri.conf.json: connect-src debe limitarse a 'self' + ipc: + http://ipc.localhost + https://ipc.localhost (y lo estrictamente necesario para el proxy local); elimina http: y https: comodín. Evalúa si withGlobalTauri: true puede desactivarse; si se mantiene, justifícalo.
5. No uses unsafe-eval ni desactives la seguridad para pasar pruebas. Verifica con Playwright (E2E existente), con npm run preview y con el build/desktop si el entorno lo permite. Registra salida real o PENDIENTE con motivo.

Validación: npm --prefix apps/web run build; npm --prefix apps/web run test:e2e (si hay Chromium); cargo test --workspace --locked; cargo clippy --workspace --all-targets --locked -- -D warnings. Revisa cabeceras con curl o una prueba automatizada.

Restricciones: no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no cambies el modelo de sesión; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- Respuestas de la PWA y de la API incluyen `X-Content-Type-Options: nosniff`, `Referrer-Policy`, `frame-ancestors 'none'` y CSP sin `unsafe-eval`.
- La PWA carga sin errores de CSP en Chromium (consola limpia) y el E2E existente pasa.
- La CSP de Tauri ya no permite `http:`/`https:` arbitrarios.
- Existe prueba o evidencia de cabeceras en el servidor y, si aplica, en Desktop.

**Validación**
```bash
curl -sI http://127.0.0.1:8787/ | grep -iE "content-security|x-content-type|x-frame|referrer-policy|permissions-policy"
npm --prefix apps/web run build
npm --prefix apps/web run test:e2e
cargo test --workspace --locked
```

---

## R-04 — Contraste WCAG AA y verificación automática

**Prioridad:** P0 · **Esfuerzo:** S/M · **Depende de:** —

**Problema detectado**
- `artifacts/contrast-report.md` registra 8 pares `FAIL` de 38 (`artifacts/contrast-report.md:49-56`):
  - Dark `on-primary` sobre `primary`: 3.50 (`:13`)
  - Dark `on-primary` sobre `primary-strong`: 2.52 (`:14`)
  - Light `muted` sobre `surface-alt`: 4.37 (`:31`)
  - Light `primary` sobre `bg`: 4.28 (`:34`)
  - Light `success` sobre `success-bg`: 3.56 (`:40`)
  - Light `warning-text` sobre `warning-bg`: 3.43 (`:41`)
  - Light `focus` sobre `bg`: 4.28 (`:43`)
  - Light `chart` sobre `bg`: 1.95 (`:44`)
- No existe comprobación automática de contraste en scripts/CI.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md (sección de estilo del panel), design-system.md, apps/web/src/app.css, artifacts/contrast-report.md y los componentes/rutas que usan los tokens afectados.

Objetivo (R-04): corregir todos los pares de contraste que no cumplen WCAG AA y automatizar la comprobación, preservando la identidad visual del panel (fondo oscuro #121212, superficies #1e1e1e/#292929, acento azul de acciones; claro #f4f5f9 con tarjetas blancas; sin rediseñar layout).

Pasos:
1. Ajusta en apps/web/src/app.css los tokens necesarios para que todos los pares de artifacts/contrast-report.md cumplan AA (4.5:1 para texto normal; 3:1 para texto grande/UI no textual). Prioriza el tono accesible más cercano a la paleta actual y documenta cualquier cambio de token en design-system.md y AGENTE.md si corresponde.
2. Revisa usos reales de esos tokens en botones primarios, alertas, focus, gráficos y modo claro/oscuro para evitar combinaciones no cubiertas por el reporte.
3. Crea scripts/check-contrast.mjs que calcule los ratios WCAG de los pares definidos y falle si alguno no cumple. Añádelo como script npm y ejecútalo; opcionalmente añádelo a CI.
4. Regenera artifacts/contrast-report.md a partir del script (o actualízalo con los nuevos valores) sin inventar resultados.
5. Verifica visualmente con Playwright si hay Chromium disponible; si no, deja constancia PENDIENTE de la revisión visual y de la revisión manual de accesibilidad.

Validación: node scripts/check-contrast.mjs; npm --prefix apps/web run check; npm --prefix apps/web run test:coverage. Registra salida real.

Restricciones: no cambies el layout ni el sistema de diseño más allá de los tokens necesarios; no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- 0 pares `FAIL` en el reporte de contraste.
- `node scripts/check-contrast.mjs` devuelve éxito y falla si se introduce una combinación inválida.
- `design-system.md` refleja los tokens finales.
- Revisión visual de ambos temas `OK` o `PENDIENTE` justificada.

**Validación**
```bash
node scripts/check-contrast.mjs
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
```

---

## R-05 — CI y cadena de suministro: auditorías, linters, Dependabot y toolchain

**Prioridad:** P0 · **Esfuerzo:** M · **Depende de:** —

**Problema detectado**
- `ci.yml:30` ejecuta `npm ci --no-audit --no-fund`; no hay `npm audit`, `cargo audit` ni `cargo deny`.
- `actionlint` y `zizmor` no forman parte de los jobs (`AGENTE.md:28,57,60`).
- `.github/dependabot.yml` solo actualiza `github-actions`; no cubre `npm` ni `cargo`.
- `dtolnay/rust-toolchain` usa "stable branch" sin versión de Rust (`ci.yml:54`, `desktop.yml:29`).
- `scripts/check-api-contract.mjs:13-29` solo compara paths, no métodos ni esquemas.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, .github/workflows/ci.yml, .github/workflows/desktop.yml, .github/dependabot.yml y scripts/check-api-contract.mjs.

Objetivo (R-05): reforzar la CI y la cadena de suministro sin romper los jobs existentes.

Implementa:
1. Auditoría de dependencias: añade a CI un paso bloqueante npm --prefix apps/web audit --omit=dev (producción). Para npm audit completo de desarrollo, añádelo como paso informativo/continue-on-error mientras R-06 (actualización mayor) no esté resuelto, dejando claro en el nombre que no bloquea. Añade cargo audit o cargo deny para Rust (instalando una versión fijada o usando una acción mantenida fijada por SHA; verifica la versión y el SHA actuales).
2. Linters de workflows: añade actionlint y zizmor como pasos/jobs. Fija las herramientas/acciones por SHA o versión exacta y descarga el binario de actionlint solo desde la release oficial con verificación de checksum si no usas una acción. No uses Docker.
3. Dependabot: añade ecosistemas npm (directory /apps/web) y cargo (directory /), con schedule semanal y agrupación razonable.
4. Fija la versión de Rust: crea rust-toolchain.toml con una versión estable concreta y actualiza los workflows para usar ese toolchain (sin "stable" flotante). Coordina con R-06 si ya se ejecutó.
5. Verifica que los workflows siguen teniendo permissions mínimos, persist-credentials: false, timeouts y concurrencia; no los debilites. Valida la sintaxis YAML. Si no puedes ejecutar actionlint/zizmor en este entorno, deja PENDIENTE con motivo, no OK.

Validación: actionlint .github/workflows/*.yml; zizmor .github/workflows; revisión YAML; y en local los comandos equivalentes de auditoría que permita el entorno.

Restricciones: no introduzcas Docker/Compose/WSL2; no uses npm audit fix; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- CI incluye auditoría de producción bloqueante y auditoría completa de desarrollo marcada como no bloqueante hasta R-06.
- `actionlint` y `zizmor` se ejecutan en CI (o quedan justificadamente `PENDIENTE` si el entorno no permite verificarlos).
- Dependabot cubre npm, cargo y github-actions.
- Toolchain Rust fijado por versión y YAML válido.

**Validación**
```bash
actionlint .github/workflows/*.yml
zizmor .github/workflows
npm --prefix apps/web audit --omit=dev
cargo audit
```

---

## R-06 — Actualización mayor del toolchain frontend vulnerable (requiere autorización expresa)

**Prioridad:** P0 con autorización · **Esfuerzo:** L · **Depende de:** autorización del usuario; coordinar con R-09 y R-14

**Problema detectado**
- `npm audit` completo (`AGENTE.md:59`, reproducido en el análisis): 12 vulnerabilidades, todas de desarrollo:
  - **Críticas:** `vitest` / `tinypool` (prototype pollution → RCE en opciones de worker; path traversal/arbitrary file read vía `@vitest/mocker`).
  - **Altas:** `@sveltejs/kit` (redirección no confiable, XSS vía cache-control en página prerenderizada, DoS en parseo de form data, colisión en `query.batch`), `jsdom` / `parse5` (DoS).
  - **Moderadas:** `@vitest/coverage-v8`, `glob`, `minimatch`, `test-exclude`, `@vitest/mocker`.
  - **Bajas:** `@sveltejs/adapter-static`, `cookie`.
- Los fixes propuestos por npm son **cambios mayores**: `@sveltejs/kit` 3.7.0, `vitest` 5.1.2, `@vitest/coverage-v8` 5.1.2, `@sveltejs/adapter-static` 4.0.2, `jsdom` 31.3.0.
- `npm audit --omit=dev` está limpio (0 vulnerabilidades de producción).

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Esta tarea SOLO debe ejecutarse si el usuario autoriza expresamente la actualización mayor del toolchain frontend. Lee AGENTE.md, apps/web/package.json, apps/web/package-lock.json, apps/web/svelte.config.js, apps/web/vite.config.ts y la guía oficial de migración de cada dependencia antes de cambiar versiones.

Objetivo (R-06): resolver las 12 vulnerabilidades de desarrollo actualizando SvelteKit, Vitest/coverage, adapter-static y jsdom (y sus dependencias compatibles), sin usar npm audit fix --force y sin romper la PWA.

Pasos:
1. Consulta las versiones actuales y las notas de migración oficiales (SvelteKit 2→3, Vitest 3→5, adapter-static 3→4, jsdom 26→31, Vite y plugin-svelte compatibles). No adivines APIs ni versiones.
2. Actualiza package.json y regenera package-lock.json con npm install/ci según corresponda. Si alguna actualización exige cambios incompatibles con Svelte 5/SvelteKit actual, actualiza también las dependencias compatibles mínimas.
3. Adapta el código y la configuración a los cambios mayores necesarios (por ejemplo, APIs de SvelteKit/Vitest/adapter). Mantén intacto el comportamiento funcional: acceso, productos, ventas, reportes, offline, temas, roles.
4. Ejecuta: npm --prefix apps/web run check; npm --prefix apps/web run test:coverage; npm --prefix apps/web run build; node scripts/check-api-contract.mjs; npm --prefix apps/web run test:e2e (si hay Chromium); npm --prefix apps/web audit --omit=dev; npm --prefix apps/web audit. Registra cada salida. Si una actualización no puede completarse con calidad, detente, documenta el bloqueo con diagnóstico y no apliques --force.
5. Si el proyecto no puede actualizar en una sola pasada, entrega una rama/cambio parcial solo si es seguro y explica exactamente qué falta.

Restricciones: no apliques npm audit fix --force; no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- `npm audit --omit=dev` sigue en 0 y las vulnerabilidades de desarrollo quedan resueltas o justificadas una a una con evidencia.
- `svelte-check`, Vitest con cobertura, build, contrato y E2E pasan con salida real.
- `package-lock.json` actualizado y sin cambios inesperados de versión mayor fuera del alcance.
- Migración funcionalmente neutra: no cambia UX ni arquitectura.

**Validación**
```bash
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
node scripts/check-api-contract.mjs
npm --prefix apps/web run test:e2e
npm --prefix apps/web audit --omit=dev
npm --prefix apps/web audit
```

---

# P1 — Calidad, datos y endurecimiento

## R-07 — Migraciones SQLite versionadas, `STRICT`/`CHECK` e integridad de backup

**Prioridad:** P1 · **Esfuerzo:** M/L · **Depende de:** —

**Problema detectado**
- No hay migraciones versionadas ni `PRAGMA user_version`; el esquema se crea con `CREATE TABLE IF NOT EXISTS` (`db.rs:347-397`, `extended.rs:143-200`) y se parchea con `ALTER TABLE` ad hoc (`db.rs:262-271`).
- Las tablas no usan `STRICT` ni `CHECK`; `role`, `status`, `active`, precios y cantidades se validan solo en Rust.
- No se observa `PRAGMA integrity_check` al respaldar/restaurar.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, crates/vxp-server/src/db.rs, extended.rs, lib.rs y las pruebas existentes del servidor.

Objetivo (R-07): introducir migraciones versionadas de SQLite y reforzar invariantes sin perder datos existentes.

Pasos:
1. Diseña e implementa un runner de migraciones mínimo basado en PRAGMA user_version (o librería equivalente si ya está en Cargo.lock y añade valor; si añades dependencia, justifícala). Divide el esquema actual en migraciones incrementales. Base actual = versión inicial; las bases existentes deben detectarse/estamparse de forma segura sin perder datos.
2. Migraciones nuevas: pasa las tablas a STRICT donde los tipos lo permitan y añade CHECK para dominios importantes (role válido, status válido, active 0/1, precios/cantidades no negativos, totales coherentes). Los ALTER/rebuild de SQLite deben ejecutarse en transacción y con el manejo correcto de foreign_keys. No pierdas datos ni rompas backups versión 1.
3. Añade validación en backup/restore: ejecuta PRAGMA integrity_check antes de aceptar un backup restaurado o antes de devolverlo; documenta el costo. Mantén compatibilidad con format_version == 1 (o añade versión 2 legible hacia atrás si es imprescindible).
4. Pruebas Rust imprescindibles: base vacía → migra al día; base con esquema legado y datos → migra sin pérdida; restauración de backup válido; backup corrupto/inválido rechazado; constraints CHECK rechazan role/status/stock inválidos. No debilites pruebas existentes.
5. Documenta el procedimiento de migración futura en docs/ARQUITECTURA.md o AGENTE.md.

Validación: cargo fmt --all -- --check; cargo test --workspace --locked; cargo clippy --workspace --all-targets --locked -- -D warnings. Registra salida real o PENDIENTE con motivo.

Restricciones: no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no rompas compatibilidad con el seed/importador demo; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- Existe una versión de esquema gestionada (`user_version`) y una función de migración invocada al abrir la base.
- Base legada con datos migra sin pérdida; base vacía queda correcta.
- Tablas nuevas relevantes usan `STRICT` y `CHECK`; hay pruebas que fallan si se violan.
- Backup/restore verifica integridad y mantiene compatibilidad con versión 1.

**Validación**
```bash
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

---

## R-08 — Poda de `operation_receipts` y versionado/verificación de backups

**Prioridad:** P1 · **Esfuerzo:** S/M · **Depende de:** R-07

**Problema detectado**
- `operation_receipts` almacena request/response y crece sin límite (`db.rs:397,1443`); no hay TTL ni limpieza.
- Backup con `format_version == 1` único (`extended.rs:1111`); restauración borra tablas comerciales (`extended.rs:1125-1133`) sin verificar integridad más allá del parseo.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, crates/vxp-server/src/db.rs, extended.rs y lib.rs. Asume que R-07 ya introdujo migraciones user_version (si no se ejecutó, adapta la migración necesaria como una nueva versión).

Objetivo (R-08): evitar el crecimiento ilimitado de operation_receipts y endurecer el ciclo de vida de backups.

Pasos:
1. Implementa una política de retención para operation_receipts (por ejemplo, eliminar recibos con created_at más antiguos que N días, con N configurable por variable de entorno o setting y un valor por defecto seguro; documenta la ventana de idempotencia resultante). Ejecuta la poda al abrir la base y/o de forma amortizada tras las escrituras, sin degradar el rendimiento. Añade prueba con recibos antiguos y recientes.
2. Revisa backup/restore: valida integridad (PRAGMA integrity_check o equivalente) al restaurar y al generar; define claramente qué tablas se sustituyen y cuáles se conservan (usuarios/sesiones se conservan según diseño actual). Protege contra backups con format_version desconocido y contra duplicados/IDs inválidos.
3. Si cambias el formato del backup, mantén lectura de format_version 1 y documenta la migración. Añade pruebas de backup/restore con datos representativos y con un backup corrupto.
4. Actualiza la documentación del repositorio si cambia el comportamiento.

Validación: cargo fmt --all -- --check; cargo test --workspace --locked; cargo clippy --workspace --all-targets --locked -- -D warnings.

Restricciones: no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no borres datos de negocio; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- Los recibos antiguos se eliminan según la política y la idempotencia reciente sigue funcionando.
- Restore valida integridad/versión y rechaza backups inválidos con prueba.
- Documentación actualizada y suite Rust en `OK` (o `PENDIENTE` justificado).

**Validación**
```bash
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

---

## R-09 — Cobertura real y E2E de offline, roles y recuperación

**Prioridad:** P1 · **Esfuerzo:** M · **Depende de:** —

**Problema detectado**
- `vite.config.ts:30` limita `coverage.include` a `src/lib/api.ts` y `src/lib/format.ts`; el 88.49% reportado no cubre `offline.ts`, `session.ts`, `authz.ts`, `theme.ts`, componentes ni rutas.
- Solo existe un E2E (`apps/web/tests/critical-flow.spec.ts:3`), contra `scripts/dev-api.mjs` (API demo en memoria), no contra el servidor Rust.
- No hay E2E de cola offline, reenvío idempotente, conflicto que detiene la cola, restricciones por rol ni backup/restore.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, apps/web/vite.config.ts, apps/web/playwright.config.ts, apps/web/tests/, apps/web/src/lib/*.test.ts y apps/web/src/lib/offline.ts.

Objetivo (R-09): que la cobertura y el E2E midan de verdad las superficies críticas de la PWA.

Pasos:
1. Amplía coverage.include para medir todo src/lib (api, offline, session, authz, theme, format y tipos si aplica), excluyendo solo archivos de test. Mantén el umbral del 70% exigido por la especificación; añade pruebas reales para las funciones/ramas descubiertas de offline.ts, authz.ts, session.ts y theme.ts hasta superar el umbral. No bajes umbrales ni excluyas archivos para maquillar el resultado.
2. Añade pruebas E2E en Playwright usando el harness actual (scripts/dev-api.mjs + preview) para:
   - cola offline: crear una operación sin red, recuperar red y verificar reenvío idempotente sin duplicar stock/venta;
   - conflicto: forzar un 409 y verificar que la cola se detiene y conserva la operación;
   - roles: un usuario con rol limitado no accede a rutas/acciones de administración;
   - backup/restore o exportación CSV si el flujo lo permite de forma estable.
   Usa selectores accesibles (getByRole/getByLabel) y datos únicos por ejecución. Evita sleeps arbitrarios; usa expect/web-first.
3. Si algún flujo requiere el servidor Rust/SQLite, créalo como spec separado (opcional/condicional) y no lo mezcles con el E2E demo; si no es viable en este entorno, deja constancia PENDIENTE.
4. Ejecuta npm --prefix apps/web run test:coverage y npm --prefix apps/web run test:e2e; registra salida real. Si no hay Chromium, PENDIENTE con motivo.

Restricciones: no cambies el comportamiento para hacer pasar pruebas; no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- `coverage.include` cubre todo `src/lib` y el reporte muestra porcentajes reales por archivo.
- Umbral 70% cumplido en statements/branches/functions/lines sin bajar el umbral.
- Al menos los E2E de offline/conflicto y roles pasan (o `PENDIENTE` por falta de Chromium), con salida real.

**Validación**
```bash
npm --prefix apps/web run test:coverage
npm --prefix apps/web run test:e2e
```

---

## R-10 — Endurecer servidor y Desktop: apagado ordenado, timeouts y composición común

**Prioridad:** P1 · **Esfuerzo:** M · **Depende de:** R-03

**Problema detectado**
- `serve_plain` (`lib.rs:150-155`) no tiene apagado ordenado ni timeouts de cabecera/body.
- La primaria de `vxp-desktop` usa `vxp_server::handlers::router(...)` directo (`windows_app.rs:409`), sin pasar por la composición de `lib.rs` (cabeceras de seguridad, CORS, aviso de LAN sin TLS).
- Con `--allow-lan` en Desktop no se observa la advertencia de LAN sin TLS que sí emite el servidor standalone (`lib.rs:116-118`).

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, crates/vxp-server/src/lib.rs, handlers.rs, error.rs, crates/vxp-desktop/src/windows_app.rs y crates/vxp-desktop/tauri.conf.json. Si R-03 ya se ejecutó, integra sus cabeceras/middleware en la composición compartida.

Objetivo (R-10): unificar y endurecer la composición HTTP del servidor y del EXE.

Pasos:
1. Extrae una composición común del router (por ejemplo vxp_server::app(...) o función equivalente reutilizable) que aplique CORS, cabeceras de seguridad y, cuando corresponda, la advertencia/validación de LAN sin TLS. La primaria de vxp-desktop debe usarla en lugar de handlers::router directo, conservando su servicio de assets embebidos.
2. Añade apagado ordenado en serve_plain y en la ruta TLS (tokio::signal / axum::serve::with_graceful_shutdown; en axum-server usa Handle::graceful_shutdown si está disponible) con plazo máximo de espera. Añade timeouts razonables de petición/cabeceras (tower-http timeout u equivalente, activando la feature necesaria) y un límite de body explícito y suficientemente amplio para backups/restore (mide el tamaño del seed de 2 años si existe; no lo fijes por debajo).
3. En Desktop, al activar --allow-lan sin TLS, emite la misma advertencia que el servidor o exige configuración explícita equivalente. Mantén la secundaria solo en loopback.
4. Añade pruebas Rust para la composición compartida (cabeceras presentes, límites), para validación de configuración de Desktop y para que no se rompe el arranque primario/secundario. Actualiza scripts/test-desktop.ps1 si el smoke test necesita cubrir las nuevas cabeceras.

Validación: cargo fmt --all -- --check; cargo check --workspace --locked; cargo test --workspace --locked; cargo clippy --workspace --all-targets --locked -- -D warnings; npm --prefix apps/web run build; y ./scripts/test-desktop.ps1 solo si estás en Windows con Rust/WebView2.

Restricciones: no cambies el modelo de seguridad a la baja; no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- Servidor standalone y primaria Desktop comparten la misma composición de seguridad.
- Hay apagado ordenado y timeouts con pruebas o evidencia; el restore de backup grande sigue funcionando.
- `--allow-lan` sin TLS en Desktop avisa o rechaza explícitamente; secundaria sigue en loopback.
- Suite Rust y smoke Desktop `OK` o `PENDIENTE` por entorno.

**Validación**
```bash
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
./scripts/test-desktop.ps1
```

---

## R-11 — Contrato OpenAPI más estricto

**Prioridad:** P1 · **Esfuerzo:** S/M · **Depende de:** —

**Problema detectado**
- `scripts/check-api-contract.mjs:13-29` solo verifica que cada ruta Rust tenga un path documentado; no valida métodos HTTP, códigos de respuesta, seguridad/roles ni esquemas.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, scripts/check-api-contract.mjs, crates/vxp-server/src/handlers.rs, packages/api/openapi.json y docs/ARQUITECTURA.md.

Objetivo (R-11): fortalecer la verificación del contrato OpenAPI sin cambiar el comportamiento de la API.

Pasos:
1. Amplía scripts/check-api-contract.mjs (y/o añade un test Rust equivalente) para comprobar, como mínimo:
   - que cada ruta registrada en Axum tenga documentados exactamente sus métodos HTTP (GET/POST/PUT/DELETE) y no haya métodos documentados de más;
   - que cada operación tenga responses coherentes y, para rutas protegidas, security definido (Bearer) y códigos 401/403/400/409 cuando apliquen, usando una allowlist explícita de rutas públicas (/healthz, /api/auth/status, /api/auth/setup, /api/auth/login, /api/auth/owner-setup, /api/openapi.json);
   - que los requestBody de mutaciones tengan esquema o referencia válida y que los esquemas referenciados existan.
2. Si Axum no expone introspección de rutas, usa una fuente de verdad mantenida (manifiesto de rutas con métodos) que el test Rust valide contra peticiones reales al router; evita duplicar listas sin control.
3. Corrige las discrepancias que encuentres en packages/api/openapi.json; no cambies handlers salvo que el contrato revele un bug real y documentado.
4. Prueba que el script falla ante un método o security ausente (puedes hacerlo con un test temporal o una bandera --self-test; no dejes basura).

Validación: node scripts/check-api-contract.mjs; cargo test --workspace --locked. Si añades dependencia para parsear YAML/JSON, justifícala.

Restricciones: no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- El contrato detecta métodos faltantes/sobrantes, operaciones sin `security` en rutas protegidas y referencias de esquema rotas.
- `node scripts/check-api-contract.mjs` pasa con el contrato actualizado.

**Validación**
```bash
node scripts/check-api-contract.mjs
cargo test --workspace --locked
```

---

## R-12 — Paginación de listados y CRUD completo de usuarios

**Prioridad:** P1/P2 · **Esfuerzo:** L · **Depende de:** R-07, R-11

**Problema detectado**
- `list_products` y `list_sales` no tienen `LIMIT/OFFSET` (`db.rs:475,961`); la API devuelve todas las filas.
- En la UI, ventas recientes se recorta a 8 (`ventas/+page.svelte:197`) y el panel a 5 (`+page.svelte:19`).
- Solo hay listado y alta de usuarios (`handlers.rs:189,531-560`); no hay edición, desactivación, cambio de rol ni reseteo de contraseña.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, crates/vxp-server/src/handlers.rs, db.rs, extended.rs, packages/api/openapi.json y apps/web/src/lib/api.ts y las rutas de ventas/productos/usuarios.

Objetivo (R-12): añadir paginación compatible y completar la gestión de usuarios sin romper clientes existentes.

Parte A — Paginación:
1. Añade parámetros opcionales limit y offset (con máximos y límite por defecto razonables) a los listados que puedan crecer: productos, ventas, clientes, proveedores, usuarios y órdenes de compra. Mantén compatibilidad: sin parámetros, el comportamiento debe seguir siendo válido para el cliente actual (si cambias la forma de respuesta, actualiza la PWA al mismo tiempo y documenta el breaking change; si no, devuelve arrays y cabeceras de paginación o wrapper acordado).
2. En la PWA, implementa paginación o "cargar más" en ventas y productos, y muestra el total cuando esté disponible. No dejes recortes silenciosos como slice(0, 8).
3. Añade pruebas Rust y de la PWA para los límites/offsets.

Parte B — Usuarios:
4. Añade endpoints solo para admin para editar rol, desactivar/reactivar usuario y resetear contraseña; impide que un admin se desactive a sí mismo o se quite el último admin. Usa los patrones existentes de autorización, auditoría e idempotencia si aplica.
5. Actualiza packages/api/openapi.json, apps/web/src/lib/api.ts y la pantalla usuarios con acciones y diálogos accesibles (reutiliza Modal/Feedback). Añade pruebas.

Validación: cargo fmt --all -- --check; cargo test --workspace --locked; cargo clippy --workspace --all-targets --locked -- -D warnings; npm --prefix apps/web run check; npm --prefix apps/web run test:coverage; node scripts/check-api-contract.mjs. Registra salida real.

Restricciones: no rompas el modo offline ni la sesión; no permitas escalada de privilegios; no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- Listados controlan tamaño y página; la UI deja de recortar datos silenciosamente.
- CRUD de usuarios completo con protecciones del último admin y pruebas.
- Contrato OpenAPI y cliente web actualizados; todas las pruebas pasan.

**Validación**
```bash
cargo test --workspace --locked
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
node scripts/check-api-contract.mjs
```

---

# P2 — Mejoras de producto y mantenibilidad

## R-13 — UX de caja y limpieza funcional

**Prioridad:** P2 · **Esfuerzo:** M · **Depende de:** —

**Problema detectado**
- Formularios piden importes en centavos: `productos/+page.svelte:180`, `ventas/+page.svelte:176,184,185`.
- Detalle de venta muestra `Cliente: {selected.metadata.customer_id}` (`ventas/+page.svelte:215`).
- Ruta muerta `/promo` redirige a `/` (`promo/+page.ts:3-5`).
- `+layout.svelte:32-34` dispara sincronización autoritativa completa cada 30 s aunque no haya cambios.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, design-system.md, apps/web/src/routes/productos/+page.svelte, ventas/+page.svelte, +page.svelte, +layout.svelte, promo/+page.ts y apps/web/src/lib/{api,offline,format}.ts.

Objetivo (R-13): mejorar la ergonomía de caja y eliminar deuda UX sin cambiar la API del servidor.

Pasos:
1. Importes: en formularios de producto y venta, pide importes en la moneda configurada (por ejemplo 12.50) con dos decimales y parser seguro; convierte a centavos para enviar a la API y muestra formatMoney. Valida entradas inválidas y no uses floats para acumular dinero: usa aritmética entera sobre centavos o cadena/Decimal controlada. Añade pruebas unitarias del parser/conversor.
2. Detalle de venta: muestra el nombre del cliente usando la lista de clientes ya cargada o una consulta puntual; si no existe, muestra un fallback legible. No muestres UUID crudos al usuario.
3. Elimina la ruta muerta promo y cualquier enlace/referencia; verifica que no rompe el build ni el contrato de rutas.
4. Sincronización: mantén el reenvío de la cola ante online/visibility, pero evita la instantánea autoritativa completa cada 30 s si no hay cola pendiente o cambios; elige una estrategia (p. ej. intervalo mayor, solo con cola pendiente o refresco manual) y documenta el impacto en la frescura de datos. Añade prueba si aplica.
5. Verifica con svelte-check, Vitest y Playwright (si hay Chromium); revisa teclado/foco y ambos temas.

Restricciones: no cambies el diseño ni reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- El usuario introduce y ve importes en unidades monetarias; los tests verifican conversión exacta a centavos.
- El detalle de venta muestra nombre del cliente.
- `/promo` eliminada sin enlaces rotos.
- La sincronización periódica ya no hace snapshots completos innecesarios y la cola offline sigue funcionando.

**Validación**
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
npm --prefix apps/web run test:e2e
```

---

## R-14 — Migrar sintaxis legacy Svelte a runes/eventos modernos

**Prioridad:** P2 · **Esfuerzo:** M/L · **Depende de:** R-06 recomendado (coordinar para evitar conflictos)

**Problema detectado**
- Varias rutas y componentes combinan sintaxis legacy (`$:`, `on:click`) con runes/componentes modernos: `ventas/+page.svelte:33-36,169`, `productos/+page.svelte:26-28,146`, `+layout.svelte:15-18`, `AppShell.svelte:52`, entre otros.
- `modal` y otros componentes ya usan runes; la mezcla dificulta el mantenimiento y aumenta el riesgo al actualizar Svelte/SvelteKit.

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, apps/web/package.json, apps/web/src/routes/**/*.svelte, apps/web/src/lib/components/**/*.svelte y apps/web/src/lib/*.ts.

Objetivo (R-14): migrar la sintaxis legacy de Svelte a runes/eventos modernos (Svelte 5) sin cambiar visual ni funcionalmente la aplicación.

Pasos:
1. Si R-06 ya actualizó SvelteKit/Svelte, parte de ese estado; si no, verifica la versión instalada de Svelte/SvelteKit y aplica solo migraciones compatibles con la versión actual (no cambies versiones de dependencias en esta tarea).
2. Sustituye reactividad legacy `$:` por `$derived`/`$derived.by` y estado mutable local por `$state` donde aplique; eventos `on:click`/`on:input`/`on:change`/`on:submit` por props `onclick`/`oninput`/etc.; pasa el contenido con `$props()`/`children` si corresponde. Mantén stores globales compartidos solo donde tenga sentido o migra a `$app/state` si la versión de SvelteKit lo soporta y lo hace más simple.
3. No cambies estilos, textos, selectores accesibles, flujos ni tokens de diseño. Revisa que los bindings y efectos no provoquen bucles ni pérdida de estado.
4. Ejecuta svelte-check, Vitest con cobertura, build y Playwright; prueba manual/rápida de ambos temas y teclado si es posible. Registra salida real.

Restricciones: no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- Sin `$:` ni `on:*` legacy en los archivos migrados; `svelte-check` sin errores ni advertencias.
- Comportamiento y apariencia equivalentes; suite y E2E `OK`.
- Diff acotado a migración sintáctica y correcciones mínimas necesarias.

**Validación**
```bash
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
npm --prefix apps/web run test:e2e
```

---

## R-15 — Reportes diarios con zona horaria/DST correctos

**Prioridad:** P2 · **Esfuerzo:** M · **Depende de:** R-07

**Problema detectado**
- `settings` guarda `time_zone` y `utc_offset_minutes` (`extended.rs:197-200`); el resumen ("hoy") usa un offset fijo y `86_400_000` (`db.rs:977-997`). En zonas con horario de verano, el corte del día puede desviarse una hora.
- El frontend formatea con `Intl` usando `time_zone` (`format.ts:38-44`), pero `formatDay` fuerza `UTC` (`format.ts:69`).

**Prompt para arena.ai**

```text
Trabaja en el repositorio VXP. Lee AGENTE.md, crates/vxp-server/src/db.rs, extended.rs, crates/vxp-core/src/extra.rs y apps/web/src/lib/format.ts y types.ts. Asume que R-07 ya existe; si no, añade la migración correspondiente.

Objetivo (R-15): que los cortes de día ("ventas de hoy", reportes por rango) y el formato de fechas respeten la zona horaria configurada, incluyendo DST.

Pasos:
1. Decide una representación robusta de zona (por ejemplo IANA tz con chrono-tz, o guardar reglas DST si no se quiere dependencia) y añade migración/validación de settings compatible con los valores actuales (UTC, offsets fijos). Documenta la decisión.
2. Calcula el inicio/fin del día local en milisegundos UTC usando la zona configurada, en lugar de sumar 86_400_000 a un offset fijo. Aplica el mismo criterio a summary "hoy" y a reportes por rango si corresponde.
3. Revisa formatDay en apps/web/src/lib/format.ts para no forzar UTC en fechas locales de calendario; mantén coherencia con formatDate y con lo que devuelve la API.
4. Añade pruebas Rust con una zona con DST (por ejemplo Europe/Madrid o America/New_York) en días de cambio de hora, y pruebas web del formateo si aplica.

Validación: cargo fmt --all -- --check; cargo test --workspace --locked; cargo clippy --workspace --all-targets --locked -- -D warnings; npm --prefix apps/web run check; npm --prefix apps/web run test:coverage.

Restricciones: no rompas backups ni settings existentes; no introduzcas dependencias pesadas sin justificar; no reintroduzcas Docker/Compose/WSL2, Android, iOS, UniFFI ni Appetize; no hagas commit, push, merge ni cierres PR sin que se te pida.
```

**Criterios de aceptación**
- "Hoy" y los rangos de reportes son correctos en días con cambio de horario para una zona DST.
- Los settings actuales (UTC/offset fijo) siguen funcionando.
- Pruebas Rust y web en `OK`.

**Validación**
```bash
cargo test --workspace --locked
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
```

---

## Orden recomendado

1. **Ahora, sin riesgo:** R-01, R-02, R-03, R-04 y R-05.
2. **Con autorización expresa y ventana propia:** R-06 (actualización mayor). Después de R-06, revisar/ejecutar R-09 y R-14 si no se hicieron antes.
3. **Datos y plataforma:** R-07 → R-08; R-10 (tras R-03); R-11; R-09.
4. **Producto:** R-12 (tras R-07 y R-11); R-13; R-15; R-14.

> Las tareas R-02, R-03, R-07, R-10 y R-12 tocan el mismo crate Rust. Si se ejecutan en paralelo con Arena, usa ramas/workspaces separados y revisa conflictos en `lib.rs`, `handlers.rs`, `db.rs`, `extended.rs` y `Cargo.lock` antes de integrar.

---

## Anexo A — Evidencia de cierre (ejecutar en host con Rust/Windows)

Cuando el entorno de ejecución tenga las herramientas, completa la evidencia por superficie (no mezclar entornos):

```bash
# Web / contrato
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
node scripts/check-api-contract.mjs
npm --prefix apps/web audit --omit=dev
npm --prefix apps/web audit
npm --prefix apps/web run test:e2e   # requiere Chromium

# Rust
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings

# EXE portable (Windows + PowerShell + Rust + WebView2)
cargo build -p vxp-desktop --release --locked
./scripts/test-desktop.ps1

# Workflows
actionlint .github/workflows/*.yml
zizmor .github/workflows
```

Si falta una herramienta o plataforma, registrar `PENDIENTE` con el motivo exacto (`AGENTE.md`).

---

## Anexo B — Plantilla de registro de evidencia para `AGENTE.md`

```markdown
| Fecha | Commit | Tarea | Superficie | Entorno | Comando | Herramienta / versión | Resultado | Salida real (sanitizada) |
|---|---|---|---|---|---|---|---|---|
| <YYYY-MM-DD> | <commit> | <R-XX> | <Web/Rust/EXE/CI> | <SO, versiones> | `<comando>` | <herramienta y versión> | <OK/FALLO/PENDIENTE> | <resumen o primeras líneas reales> |
```

> El ejemplo anterior es solo una plantilla de formato; no es evidencia ejecutada y no debe copiarse como resultado `OK`.

- No incluir secretos, tokens, contraseñas, datos personales ni rutas con credenciales.
- No atribuir a un commit evidencia ejecutada sobre otro commit.
- Distinguir siempre sandbox, PC local y CI remota.
