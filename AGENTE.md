# AGENTE.md — instalación, capturas y pruebas en Windows 11

> **Para una IA en modo agente que trabaje en el PC del usuario.**
>
> Setup declarado: laptop con **Windows 11**, **Docker Desktop** ya instalado y un **teléfono Android**.
>
> Estado del documento: **guía de ejecución y registro por fase**. Los resultados se limitan a la evidencia indicada y no se extienden a iOS sin evidencia propia.

## 1. Reglas de trabajo

1. Ejecuta los comandos desde la raíz del repo salvo que se indique otra carpeta. Trabaja en la rama activa y no cambies de rama.
2. El usuario autoriza instalar las dependencias faltantes. Usa fuentes oficiales, verifica cada instalación y anota versiones y rutas. Si se necesita administrador, se modifica firewall o se cambia configuración de red, detente y solicita confirmación antes de hacerlo.
3. No des por completada una tarea por haber instalado algo: debes ejecutarla, observar el resultado y guardar evidencia. Marca `OK`, `FALLO` o `BLOQUEADO` y conserva el error.
4. El MVP es **solo LAN**. No uses relay, VPS, nube ni sincronización por datos móviles/Internet. PC y teléfono deben estar en la misma red de prueba.
5. `scripts/dev-api.mjs` y Docker Compose usan una API de demostración en memoria. No la presentes como el backend Rust/SQLite de producción; sus datos se reinician al detenerla.
6. El desktop Rust/Tauri es la aplicación principal; la web es secundaria y Android es una app Kotlin separada con núcleo Rust por UniFFI. iOS/Xcode no forma parte de esta ejecución en Windows.
7. No uses capturas ilustrativas como si fueran demostraciones reales. Los GIF deben mostrar el uso real de la aplicación después de que esta funcione.
8. No guardes contraseñas, tokens, bases SQLite, datos personales ni secretos en capturas, logs o documentos. Usa datos de prueba y enmascara cualquier valor sensible.
9. No hagas commit, push ni merge salvo que el usuario lo solicite. Deja los cambios locales revisables.

## 2. Carpetas de evidencia

Mantén esta estructura dentro del repo:

| Carpeta | Contenido |
|---|---|
| `capturas/desktop/` | Capturas y GIF reales de la ventana Tauri. |
| `capturas/web/` | Capturas reales de las vistas web, temas y tamaños responsive. |
| `capturas/android/` | Capturas y GIF reales del teléfono Android. |
| `capturas/pruebas/` | Reportes de pruebas y resúmenes sanitizados. |
| `capturas/registros/` | Logs de consola sanitizados en `.txt`, si son útiles. |
| `capturas/.tmp/` | Temporal y material en bruto; está ignorado y no debe publicarse. |

Nombra los archivos con fecha y descripción, por ejemplo `20261218-030500_productos.png`. Las capturas web numéricas existentes se conservan como excepción documentada en `capturas/README.md`. Guarda las capturas finales en las carpetas anteriores y actualiza `capturas/README.md` con un índice y enlaces. Los videos en bruto y archivos grandes deben quedar en `.tmp/` o fuera del repo; solo se conservan los artefactos finales necesarios y optimizados.

## 3. Preparación inicial — PowerShell

Abre PowerShell en la raíz del repo y ejecuta:

```powershell
Get-Location
$RepoRoot = (Get-Location).Path
git status --short --branch

New-Item -ItemType Directory -Force -Path 'capturas/desktop'
New-Item -ItemType Directory -Force -Path 'capturas/web'
New-Item -ItemType Directory -Force -Path 'capturas/android'
New-Item -ItemType Directory -Force -Path 'capturas/pruebas'
New-Item -ItemType Directory -Force -Path 'capturas/registros'
New-Item -ItemType Directory -Force -Path 'capturas/.tmp'

node --version
npm --version
git --version
rustc --version
cargo --version
java -version
docker version
docker compose version
adb version
```

Anota cada versión o el error `No reconocido`/comando no encontrado. No instales de nuevo Docker Desktop si ya funciona; simplemente verifícalo. `$RepoRoot` guarda la ruta inicial; si abres otra terminal, define de nuevo esa variable con la ruta real del repo o vuelve a la raíz antes de continuar.

## 4. Instalaciones faltantes

### 4.1 Node.js, Git y Rust

Requiere Node.js 22 o superior, Git y Rust stable con Cargo. Si `winget` está disponible y el usuario acepta la instalación, puedes revisar y usar estos instaladores oficiales:

```powershell
winget install --id Git.Git -e
winget install --id OpenJS.NodeJS.LTS -e
winget install --id Rustlang.Rustup -e
```

Si `winget` no está disponible, usa los instaladores oficiales y registra la ruta. Después de cerrar y abrir la terminal:

```powershell
node --version
npm --version
git --version
rustc --version
cargo --version
```

### 4.2 Tauri y Windows

Para el desktop necesita Rust, WebView2 y las herramientas de compilación de Windows. Instala `tauri-cli` si `cargo tauri --version` no funciona:

```powershell
cargo install tauri-cli --locked
cargo tauri --version
```

Windows 11 normalmente incluye WebView2; si Tauri no puede crear la ventana, instala el runtime oficial de Microsoft Edge WebView2. Si Cargo falla por falta de enlazador o herramientas C++, instala Visual Studio Build Tools 2022 con la carga **Desktop development with C++**. Guarda el error original si la instalación no resuelve el problema.

### 4.3 Java y Android

Android usa AGP 8.7.3, Kotlin y `compileSdk = 35`. Necesita JDK 17, Android Studio, Platform 35, Platform-Tools y un NDK compatible. Instala o verifica Android Studio y, desde **Settings → Languages & Frameworks → Android SDK**, instala:

- Android SDK Platform 35.
- Android SDK Platform-Tools.
- Android SDK Build-Tools.
- Android NDK side by side.

Verifica:

```powershell
java -version
javac -version
adb version
```

Configura `JAVA_HOME`, `ANDROID_HOME` y `ANDROID_SDK_ROOT` con las rutas reales de tu instalación. No incluyas `local.properties` en Git.

### 4.4 Docker Desktop y Playwright

Verifica Docker Desktop y Compose:

```powershell
docker version
docker compose version
```

Para las pruebas web, instala Chromium desde la carpeta web:

```powershell
Set-Location apps/web
npx playwright install chromium
Set-Location ../..
```

Si la descarga falla, guarda el error y no afirmes que Playwright pasó. Como alternativa, puedes indicar un Chrome/Chromium ya instalado mediante `$env:VXP_CHROMIUM_PATH` y repetir la prueba.

## 5. Web, API de demostración y Docker

Desde la raíz, en PowerShell:

```powershell
Set-Location $RepoRoot
npm --prefix apps/web install
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
node scripts/check-api-contract.mjs
```

Abre dos terminales:

```powershell
# Terminal 1
node scripts/dev-api.mjs
```

```powershell
# Terminal 2
npm --prefix apps/web run dev -- --port 5173
```

Verifica salud y carga de la web:

```powershell
Invoke-WebRequest http://127.0.0.1:8787/healthz
Invoke-WebRequest http://127.0.0.1:5173/
```

Ejecuta E2E desde `apps/web`:

```powershell
Set-Location apps/web
npx playwright test
Set-Location ../..
```

Prueba el flujo real: configuración/acceso, crear y editar un producto, ajustar stock, registrar una venta y comprobar el descuento, ver reportes y alertas, descargar CSV/JSON, cambiar tema y revisar teclado/foco/contraste y scrollbars. Captura solo pantallas reales en `capturas/web/`.

Para la vista previa opcional con Docker Desktop, desde la raíz:

```powershell
docker compose up
docker compose ps
docker compose logs --no-color
```

Detén los contenedores con `docker compose down` al terminar. Recordar que esta ruta usa la API en memoria, no SQLite de producción.

## 6. Rust y desktop Windows

Desde la raíz:

```powershell
Set-Location $RepoRoot
cargo check --workspace
cargo test --workspace
```

Guarda los resultados y errores sanitizados en `capturas/pruebas/`. Si falla por dependencias de Windows, instala lo indicado en la sección 4.2 y repite; no ocultes el fallo inicial.

Para ejecutar el desktop real, desde `crates/vxp-desktop`:

```powershell
Set-Location crates/vxp-desktop
cargo tauri dev
```

Verifica que se abre la ventana nativa y realiza el flujo principal allí. Captura la ventana real con Snipping Tool, Game Bar u otra herramienta disponible en Windows y guárdala en `capturas/desktop/`. Para generar el paquete local:

```powershell
cargo tauri build
```

Anota la ruta del bundle generado; no lo publiques en tiendas.

El servidor Rust usa loopback por defecto. Para una prueba Android en una LAN de confianza, el usuario debe confirmar antes de exposición y se pueden usar estas variables en la terminal del desktop:

```powershell
$env:VXP_LISTEN = '0.0.0.0:8787'
$env:VXP_ALLOW_LAN = 'true'
```

El servidor admite TLS opcional con `VXP_TLS_CERT` y `VXP_TLS_KEY`, que deben configurarse juntos. El procedimiento de certificados y la política TLS local siguen pendientes: HTTP en una red no confiable no está autorizado por esta guía. Obtén la IPv4 del PC con `ipconfig` y usa `http://<IPv4-del-PC>:8787` en Android cuando no uses TLS, nunca `localhost` desde el teléfono.

## 7. Android y núcleo Rust/UniFFI

La base ya incluye el wrapper Gradle (`gradlew`), los bindings `com.vxp.core` y las librerías Android por ABI en el árbol del repositorio. `scripts/build-mobile-rust.sh` es Bash: compila la biblioteca host y genera bindings Kotlin/Swift; no compila ni copia las librerías nativas para cada ABI. La evidencia de builds y conexión LAN está registrada en la sección 9 y no equivale a una ejecución nueva de esta PR.

### 7.1 Generar bindings

El script Bash debe ejecutarse en Git Bash o WSL2, no como si fuera un script nativo de PowerShell. Elige un entorno y registra cuál usaste; si usas WSL2, instala allí Rust o usa una instalación compatible y comprueba las rutas del repo montada.

Desde la raíz en el entorno Bash elegido:

```bash
bash scripts/build-mobile-rust.sh
```

Verifica que se generaron las fuentes Kotlin en `apps/android/app/src/main/java/com/vxp/core/`. No continues como si la generación hubiera éxito si el comando falló.

### 7.2 Librerías Android y APK

Vuelve a la raíz del repo y, con Rust, Cargo NDK y el NDK de Android configurados:

```powershell
Set-Location $RepoRoot
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 build -p vxp-core --release
```

Comprueba las librerías generadas y copia las ABI correspondientes a `apps/android/app/src/main/jniLibs/arm64-v8a/` y `apps/android/app/src/main/jniLibs/x86_64/`, según el dispositivo o emulador. `arm64-v8a` suele corresponder al teléfono físico; `x86_64` al emulador. No inventes una librería si la compilación no la produjo.

En `apps/android`, verifica Gradle y genera el wrapper si es necesario, usando una versión compatible con AGP 8.7.3 (Gradle 8.9 o posterior según la documentación del plugin):

```powershell
Set-Location apps/android
gradle --version
# Si no existe wrapper y Gradle está instalado y es compatible:
gradle wrapper --gradle-version 8.9
.\gradlew.bat assembleDebug
```

Si Android Studio genera o compila el proyecto, usa esa vía y registra los comandos/cambios realizados. Instala el APK en el teléfono con ADB:

```powershell
adb devices
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Conecta la app al desktop usando la IPv4 del PC en la misma LAN y una credencial autorizada. La pantalla actual es un scaffold de conexión/listado de productos; no marques CRUD móvil, ventas, QR o sincronización completa como implementados si la app no los ejecuta.

Captura el teléfono real, volviendo primero a la raíz del repo:

```powershell
Set-Location $RepoRoot
adb shell screencap -p /sdcard/vxp-captura.png
adb pull /sdcard/vxp-captura.png capturas/android/vxp-android.png
adb shell rm /sdcard/vxp-captura.png
```

Para un GIF real, graba el uso efectivo de la app y conviértelo con una herramienta disponible; guarda el resultado final en `capturas/android/`. No uses maquetas.

## 8. Matriz mínima de pruebas

| Prueba | Evidencia requerida | Estado actual |
|---|---|---|
| Versiones e instalaciones | Salida de versiones y rutas | `[x]` OK (`capturas/registros/20261218-versiones.txt`) |
| `svelte-check`, Vitest y cobertura ≥ 70 % | Reporte de `test:coverage` | `[x]` OK (8 pruebas, cobertura ≥ 78.57 %) |
| Build web y E2E crítico | Salida de build y Playwright | `[x]` OK (build y 1 prueba E2E) |
| Contrato OpenAPI y rutas Rust | Salida de `check-api-contract.mjs` | `[x]` OK (23 rutas Rust y 23 paths OpenAPI; `capturas/registros/20261218-api-contract.txt`) |
| Rust `cargo check` y `cargo test` | Logs sanitizados | `[x]` OK (check y 18 pruebas: 10 + 8; incluye regresión de autenticación) |
| Desktop Tauri: productos, stock, venta, reportes, CSV/JSON | Ventana real y capturas | `[x]` OK (flujo completo en ventana real; capturas, ventana y GIF) |
| Web secundaria y responsive | Capturas de escritorio/móvil y temas | `[x]` OK (capturas reales desktop/móvil y temas) |
| Docker Compose demo | `docker compose ps` y logs | `[x]` OK (contenedores arriba; logs guardados) |
| Android: bindings, librerías, APK y conexión LAN | Logs, APK y capturas reales | `[x]` OK (bindings, libs, APK, instalación y conexión LAN; scaffold de listado) |
| Accesibilidad: teclado, foco, etiquetas, contraste y scrollbars | Revisión automatizada documentada | `[x]` OK: 0 violaciones axe-core en 16 vistas/temas/tamaños; primer Tab enfoca "Saltar al contenido" |
| GIF reales de uso de la aplicación | Archivo real en la carpeta correspondiente | `[x]` OK (`capturas/desktop/20261218-190744_uso.gif` y `capturas/android/20261218-191919_uso.gif`) |

No marques una casilla si la funcionalidad no existe todavía en el scaffold; anota la brecha como pendiente.

## 9. Actualización obligatoria de este documento

Al terminar cada fase y al finalizar todo, **actualiza este mismo `AGENTE.md`** con una tabla real. No crees un informe separado en su lugar. Actualiza o añade una fila por fase o comando y completa el resumen final.

### Registro de ejecución

| Fecha | Tarea | Comando / versión | Resultado | Evidencia | Observaciones |
|---|---|---|---|---|---|
| 2026-12-18 | Versiones e instalaciones | node 26.15.0, npm 12.2.3, git 2.56.1, rustc/cargo 1.100.1, JDK 17 y 25, Docker 29.10.2, tauri-cli 2.13.1, Gradle 8.9 | OK | `capturas/registros/20261218-versiones.txt` | Entorno Windows 11 (Git Bash); versiones verificadas en esta máquina |
| 2026-12-18 | Web: svelte-check, Vitest y cobertura | `npm --prefix apps/web run check`, `npm --prefix apps/web run test:coverage` | OK | `capturas/registros/20261218-web-check.txt`, `capturas/registros/20261218-web-coverage.txt` | svelte-check 0 errores; 8 pruebas; cobertura 78.57% stmts, 90.76% branches, 89.47% funcs, 78.57% lines (umbral 70%) |
| 2026-12-18 | Web: build y contrato API | `npm --prefix apps/web run build`, `node scripts/check-api-contract.mjs` | OK | `capturas/registros/20261218-web-build.txt`, `capturas/registros/20261218-api-contract.txt` | Contrato OK: 23 rutas Rust y 23 paths OpenAPI |
| 2026-12-18 | Web: E2E crítico | `npx playwright test` con `VXP_CHROMIUM_PATH` (chromium-1255) | OK | `capturas/registros/20261218-web-e2e.txt` | 1 prueba pasada; el headless shell de Chromium 161 no descargó, se usó Chromium existente |
| 2026-12-18 | Capturas web reales | Playwright (Chromium 1255) con API demo | OK | `capturas/web/20261217-234600_*.png`, `capturas/web/01-*.png` a `08-movil-oscuro.png` | 10 capturas nuevas + 8 previas; downloads CSV/JSON verificados |
| 2026-12-18 | Docker Compose demo | `docker compose up -d`, `docker compose ps`, `docker compose logs --no-color` | OK | `capturas/registros/20261217-docker-ps.txt`, `capturas/registros/20261217-docker-logs.txt` | Fix aplicado: volumen anónimo para `apps/web/node_modules` |
| 2026-12-19 | Corrección de autenticación Rust | Edición de `crates/vxp-server/src/handlers.rs`; `cargo test -p vxp-server` | OK | `capturas/registros/20261219-cargo-test-final.txt` | `authorize()` pasaba el token ya sin `Bearer ` a `authenticate()`, que volvía a quitar el prefijo; ahora pasa la cabecera `Authorization` completa; prueba de regresión `bearer_token_authorizes_session` |
| 2026-12-19 | Rust: cargo check y cargo test final | `cargo check --workspace`, `cargo test --workspace` | OK | `capturas/registros/20261219-cargo-check-final.txt`, `capturas/registros/20261219-cargo-test-final.txt` | check sin errores; 18 pruebas (10 + 8) pasando |
| 2026-12-18 | Desktop Tauri: build | `cargo tauri build` desde `crates/vxp-desktop` | OK | `capturas/registros/20261219-tauri-build-final.txt` | Bundles: `target/release/bundle/msi/VXP_0.1.0_x64_en-US.msi`, `target/release/bundle/nsis/VXP_0.1.0_x64-setup.exe`; build final sin `additionalBrowserArgs` |
| 2026-12-19 | Desktop Tauri: flujo real en ventana | Playwright `connectOverCDP` a WebView2 con puerto de depuración temporal; build final restaurado sin ese puerto | OK | `capturas/desktop/20261218-190744_*.png`, `capturas/desktop/20261218-190744_ventana-tauri.png`, `capturas/registros/20261219-desktop-flow-result.json` | Producto, edición, stock +1, venta de 3 uds, reporte de stock bajo, 4 descargas CSV/JSON y temas verificados; `pageErrors=[]`; `consoleErrors=[]` |
| 2026-12-19 | GIF reales de uso | Captura real de la ventana Tauri vía CDP y de la pantalla Android vía `adb`; ensamblado con Pillow | OK | `capturas/desktop/20261218-190744_uso.gif`, `capturas/android/20261218-191919_uso.gif` | Desktop: 52 frames; Android: 18 frames; token Android oculto en todos los frames |
| 2026-12-18 | Android: bindings, librerías y APK | `bash scripts/build-mobile-rust.sh`, `cargo ndk -t arm64-v8a -t x86_64 build -p vxp-core --release`, `./gradlew assembleDebug`, `adb install -r` | OK | `capturas/registros/20261218-adb-install.txt`, `capturas/registros/20261218-gradle-assemble.txt` | Bindings Kotlin en `apps/android/app/src/main/java/com/vxp/core/`; libs en `jniLibs`; APK `app-debug.apk` instalada en dispositivo |
| 2026-12-19 | Android: conexión LAN real | Servidor con `VXP_LISTEN=0.0.0.0:8787` y `VXP_ALLOW_LAN=true`; `adb shell curl` y app Android | OK | `capturas/registros/20261219-android-lan.txt`, `capturas/android/20261218-183119_lan-conectado.png`, `capturas/android/20261218-191919_uso.gif` | PC 10.154.59.76 y teléfono 10.154.59.241 en 10.154.59.0/24; healthz desde el teléfono OK; app mostró AND-001 y DESK-001; token oculto en capturas |
| 2026-12-19 | Corrección visual nombre/SKU y colisión `.stack` de daisyUI | Edición de `apps/web/src/routes/+page.svelte` y `apps/web/src/app.css`; renombrado de `.stack` a `.vxp-stack` en 4 vistas | OK | `capturas/web/20261219-resumen-stock-bajo.png` | Separación nombre/SKU corregida; solapamiento de tarjetas por daisyUI `.stack` eliminado |
| 2026-12-19 | Auditoría WCAG 2.2 AA automatizada | Playwright Chromium 1255 + axe-core inyectado en 16 vistas/temas/tamaños | OK | `capturas/registros/20261219-wcag-axe.json`, `capturas/web/20261219-resumen-stock-bajo.png` | 0 violaciones WCAG 2.0/2.1/2.2 A+AA y best-practice; teclado OK; sin desbordamiento horizontal en móvil tras la corrección |
| 2026-12-19 | Rebuild final de Tauri (web + bundles) | `npm --prefix apps/web run build` y `cargo tauri build` | OK | `target/release/bundle/msi/VXP_0.1.0_x64_en-US.msi`, `target/release/bundle/nsis/VXP_0.1.0_x64-setup.exe` | Bundles actualizados con las correcciones web |
| 2026-12-19 | Revisión web adicional y capturas regeneradas | svelte-check; Vitest; Vite; OpenAPI; Playwright | OK | `capturas/web/01-acceso.png` a `08-movil-oscuro.png`; `capturas/registros/20261219-e2e-auth-race.txt` | 0 errores/advertencias; 8 tests; cobertura 78,57 % statements/lines, 90,76 % branches y 89,47 % functions; build correcto; 23 rutas API; E2E final 1/1; `pageErrors=[]` |
| 2026-12-19 | E2E crítico inicial | Playwright | FALLO corregido; ejecución final OK | `capturas/registros/20261219-e2e-auth-race.txt` | Carrera de autenticación en la prueba; se añadió la espera y la ejecución final pasó 1/1 |
| Pendiente | iOS mediante GitHub Actions y Appetize | — | BLOQUEADO | — | No hay workflow de GitHub Actions ni evidencia de tests iOS; Appetize no está disponible como conector. Los archivos Swift/UniFFI no equivalen a una compilación iOS |

### Resumen final

- Instalaciones realizadas: versiones, tauri-cli, JDK 17, Android SDK/NDK/Gradle wrapper y Playwright Chromium (parcial). En la revisión web adicional se instalaron dependencias web y Chromium temporal en el entorno del agente Linux.
- Builds ejecutados: web (SvelteKit/Vite), workspace Rust, Tauri final (MSI + NSIS) y Android debug APK. La revisión web adicional también ejecutó un build de producción web; los builds nativos registrados pertenecen a la base y no se atribuyen a esta PR.
- Pruebas superadas: svelte-check (0 errores/advertencias en la revisión web), 8 Vitest (cobertura ≥ 70 %), E2E crítico (1 prueba), contrato API 23/23, 18 pruebas Rust, APK Android (assembleDebug + install), flujo completo de escritorio y conexión LAN de Android.
- Pruebas fallidas o bloqueadas: la primera E2E de la revisión web falló por una carrera de autenticación en la prueba y se corrigió; la instalación del headless shell de Playwright falló y se usó Chromium existente; iOS mediante GitHub Actions/Appetize sigue BLOQUEADO. La auditoría WCAG automatizada registró 0 violaciones en 16 vistas/temas/tamaños, pero no sustituye una revisión manual completa.
- Capturas guardadas: web (19 archivos indexados; las ocho capturas numéricas se regeneraron en página completa), Android (inicial, LAN con token oculto y GIF real) y desktop (inicial, flujo completo, ventana real y GIF real).
- Pendientes y siguiente acción: preparar workflow iOS con proyecto Xcode y resolver Appetize; hacer una revisión manual adicional de teclado, foco, etiquetas y contraste. La corrección visual de nombre/SKU y tarjetas está registrada, pero no se afirma certificación de accesibilidad ni tests iOS.

## 10. Condición de finalización

Una fase se puede marcar como terminada cuando sus instalaciones y pruebas ejecutadas estén registradas, las capturas reales estén en las carpetas del repo y este documento refleje resultados y pendientes. El MVP completo permanece abierto mientras queden fases nativas bloqueadas. Si algo quedó bloqueado, el informe debe decir `BLOQUEADO` y explicar el motivo, no declarar éxito.
