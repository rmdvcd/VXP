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

## 2. Preparación

```bash
git status --short --branch
node --version
npm --version
rustc --version
cargo --version
```

Instala únicamente dependencias necesarias desde fuentes oficiales. No des por válida una compilación si el toolchain no pudo descargarse o enlazar.

## 3. Web y API demo

```bash
npm --prefix apps/web ci
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
node scripts/check-api-contract.mjs
node scripts/dev-api.mjs
```

En otra terminal:

```bash
npm --prefix apps/web run dev
```

`scripts/dev-api.mjs` es una API en memoria para desarrollo y E2E; los datos se pierden al reiniciarla. El servidor de producción es `vxp-server` con SQLite.

Prueba acceso, productos, edición, stock, venta atómica, reportes, CSV/JSON, temas, teclado/foco y cola offline. Al recuperar red, comprueba el reenvío ordenado y que un conflicto detiene la cola.

## 4. Rust y servidor web

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm --prefix apps/web run build
cargo run -p vxp-server
```

Abre `http://127.0.0.1:8787`. Para LAN de confianza:

```bash
VXP_LISTEN=0.0.0.0:8787 VXP_ALLOW_LAN=true cargo run -p vxp-server
```

Verifica que la web compilada y la API se sirvan desde el mismo origen. Si el navegador está en otro dispositivo, utiliza la IP LAN del servidor; nunca uses `localhost` del navegador para localizar el servidor del equipo de desarrollo.

## 5. EXE portable y dos instancias

En Windows, compila primero la PWA y después el ejecutable:

```powershell
npm --prefix apps/web run build
cargo build -p vxp-desktop --release
```

Abre `target/release/vxp-desktop.exe` sin argumentos para elegir primaria o secundaria en la interfaz. La release no muestra consola. Para la prueba automatizada:

```powershell
./scripts/test-desktop.ps1
```

El script copia solo el EXE a una carpeta aislada, inicia una primaria y una secundaria, comprueba el subsistema GUI del PE, la web y `/healthz`, y verifica que un producto creado en la primaria se lea mediante la secundaria. Los artefactos se guardan en `artifacts/` y no se versionan.

## 6. E2E y accesibilidad

```bash
cd apps/web && npx playwright install chromium
npm --prefix apps/web run test:e2e
```

Revisa teclado, foco visible, etiquetas, nombres accesibles, contraste, temas claro/oscuro y anchos 320/390/768/1024 px. No afirmes certificación WCAG 2.2 AA solo por capturas o una auditoría automática.

## 7. CI

`.github/workflows/ci.yml` tiene dos jobs:

- **web:** instalación, Svelte/TypeScript, Vitest/cobertura, build, contrato OpenAPI y Playwright.
- **rust:** rustfmt, check, tests y contrato OpenAPI.

`.github/workflows/desktop.yml` añade la compilación y ejecución real en Windows del EXE portable y de las dos instancias.

Revisa el log del job concreto que falló. Un workflow presente no demuestra ejecución exitosa; un job anterior fallido tampoco describe el estado actual.

## 8. Capturas y cierre

Conserva únicamente evidencia web relevante en `capturas/web/` y registros sanitizados si se generan. Los archivos brutos o grandes quedan fuera del repositorio.

Una tarea solo se cierra con comando ejecutado, salida observada y evidencia saneada. Si falta una herramienta, marca `PENDIENTE` y explica el motivo; no atribuyas resultados históricos a los cambios actuales.
