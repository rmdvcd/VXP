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

## 2. Preparación en la PC con Docker Desktop

Para las pruebas web y Rust en contenedores Linux se requiere Windows compatible con WSL2, Docker Desktop en ejecución y Docker Compose v2. Node y Rust no son requisitos del host para estos servicios: las imágenes `node:22-bookworm` y `rust:1-bookworm` los proporcionan. La primera ejecución puede descargar imágenes y dependencias.

En PowerShell, desde la raíz:

```powershell
docker compose version
docker info --format "{{.ServerVersion}}"
docker compose config --quiet
```

Si falta WSL2 o Docker Desktop no está disponible, instala/habilita WSL2 y contenedores Linux antes de continuar. No uses contenedores Windows para estas pruebas: el EXE Tauri se valida aparte en Windows. Los servicios con perfil `test` no se inician con `docker compose up` ordinario.

Para desarrollo local sin Docker, comprueba las herramientas del host:

```bash
git status --short --branch
node --version
npm --version
rustc --version
cargo --version
```

Instala únicamente dependencias necesarias desde fuentes oficiales. No des por válida una compilación si el toolchain no pudo descargarse o enlazar.

## 3. Web, contrato y API demo

### Pruebas en Docker Desktop

```powershell
docker compose --profile test run --rm test-web
```

`test-web` ejecuta `npm ci`, `svelte-check`, Vitest con cobertura, build de SvelteKit y el contrato OpenAPI. Es una ejecución aislada; su resultado no incluye Playwright ni compila Rust.

Para la demo manual:

```powershell
docker compose up --build demo-api web
```

Abre `http://localhost:5173` en el navegador de la PC. `demo-api` es la API Node en memoria de `scripts/dev-api.mjs`; sus datos se pierden al reiniciarla y **no** es el servidor Rust/SQLite. Vite reenvía `/api` y `/healthz` a `demo-api:8787`. Detén la demo con `docker compose down`.

Como alternativa sin contenedores:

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

Prueba acceso, productos, edición, stock, venta atómica, reportes, CSV/JSON, temas, teclado/foco y cola offline. Al recuperar red, comprueba el reenvío ordenado y que un conflicto detiene la cola.

## 4. Rust y servidor web

### Pruebas en Docker Desktop

```powershell
docker compose --profile test run --rm test-rust
```

El servicio instala `rustfmt` y `clippy` en el contenedor y ejecuta, con `--locked`, formato, `cargo check`, tests del workspace y Clippy. En Linux el módulo `cfg(windows)` del EXE no se compila; este comando no valida el EXE.

Como alternativa con Rust instalado en el host:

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

Verifica que la web compilada y la API se sirvan desde el mismo origen. Si el navegador está en otro dispositivo, utiliza la IP LAN del servidor; nunca uses `localhost` del navegador para localizar el servidor del equipo de desarrollo. Compose de desarrollo sigue usando la demo; no lo presentes como despliegue persistente de Rust.

## 5. EXE portable y dos instancias

Esta prueba requiere el **host Windows**, PowerShell, Rust y WebView2; no se ejecuta dentro del contenedor Linux de Docker Desktop.

```powershell
npm --prefix apps/web ci --no-audit --no-fund
npm --prefix apps/web run build
cargo test --workspace --locked
cargo build -p vxp-desktop --release --locked
./scripts/test-desktop.ps1
```

Abre `target/release/vxp-desktop.exe` sin argumentos para elegir primaria o secundaria en la interfaz. La release no muestra consola. El script copia solo el EXE a una carpeta aislada, inicia una primaria y una secundaria, comprueba el subsistema GUI del PE, la web y `/healthz`, y verifica que un producto creado en la primaria se lea mediante la secundaria. Los artefactos se guardan en `artifacts/` y no se versionan. Si no se ejecuta en Windows, deja esta superficie `PENDIENTE`.

## 6. E2E y accesibilidad

En Docker Desktop:

```powershell
docker compose --profile test run --rm test-e2e
```

El servicio instala Chromium y sus dependencias en el contenedor, inicia la demo y Vite mediante Playwright y ejecuta el flujo crítico. Registra la salida real; una instalación de Chromium no equivale a un E2E pasado.

Como alternativa en el host:

```bash
cd apps/web && npx playwright install chromium
npm --prefix apps/web run test:e2e
```

Revisa teclado, foco visible, etiquetas, nombres accesibles, contraste, temas claro/oscuro y anchos 320/390/768/1024 px. No afirmes certificación WCAG 2.2 AA solo por capturas o una auditoría automática.

## 7. CI

`.github/workflows/ci.yml` tiene dos jobs:

- **web:** instalación, Svelte/TypeScript, Vitest/cobertura, build, contrato OpenAPI y Playwright.
- **rust:** rustfmt, check, tests, Clippy y contrato OpenAPI.

`.github/workflows/desktop.yml` añade la compilación y ejecución real en Windows del EXE portable y de las dos instancias.

Revisa el log del job concreto que falló. Un workflow presente no demuestra ejecución exitosa; un job anterior fallido tampoco describe el estado actual. Los servicios Docker locales son una forma de reproducción, no sustituyen los runs de CI.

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
4. Las capturas históricas de `capturas/web/` fueron retiradas. Conserva solo evidencia web relevante de la versión actual y registros sanitizados; las imágenes antiguas no validan este diff.
5. Una tarea solo se cierra con comando ejecutado, salida observada y evidencia saneada. No atribuyas resultados históricos a los cambios actuales.
