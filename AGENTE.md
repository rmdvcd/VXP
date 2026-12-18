# AGENTE.md — instalación, capturas y pruebas en Windows 11

> **Para una IA en modo agente que trabaje en el PC del usuario.**
>
> Setup declarado: laptop con **Windows 11**, **Docker Desktop** ya instalado y un **teléfono Android**.
>
> Estado al crear este documento: **plan pendiente de ejecución**. No hay capturas ni resultados nuevos que dar por válidos.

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

Nombra los archivos con fecha y descripción, por ejemplo `20261218-030500_productos.png`. Guarda las capturas finales en las carpetas anteriores y actualiza `capturas/README.md` con un índice y enlaces. Los videos en bruto y archivos grandes deben quedar en `.tmp/` o fuera del repo; solo se conservan los artefactos finales necesarios y optimizados.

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

La política TLS local sigue pendiente: HTTP en una red no confiable no está autorizado por esta guía. Obtén la IPv4 del PC con `ipconfig` y usa `http://<IPv4-del-PC>:8787` en Android, nunca `localhost` desde el teléfono.

## 7. Android y núcleo Rust/UniFFI

Hay dos brechas que deben resolverse o documentarse antes de compilar:

- No hay wrapper Gradle (`gradlew`) en el scaffold.
- Faltan los bindings `com.vxp.core` y las bibliotecas nativas generadas. `scripts/build-mobile-rust.sh` es Bash y solo imprime instrucciones para copiar las librerías; no las copia automáticamente.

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

| Prueba | Evidencia requerida | Estado inicial |
|---|---|---|
| Versiones e instalaciones | Salida de versiones y rutas | `[ ]` |
| `svelte-check`, Vitest y cobertura ≥ 70 % | Reporte de `test:coverage` | `[ ]` |
| Build web y E2E crítico | Salida de build y Playwright | `[ ]` |
| Rust `cargo check` y `cargo test` | Logs sanitizados | `[ ]` |
| Desktop Tauri: productos, stock, venta, reportes, CSV/JSON | Ventana real y capturas | `[ ]` |
| Web secundaria y responsive | Capturas de escritorio/móvil y temas | `[ ]` |
| Docker Compose demo | `docker compose ps` y logs | `[ ]` |
| Android: bindings, librerías, APK y conexión LAN | Logs, APK y capturas reales | `[ ]` |
| Accesibilidad: teclado, foco, etiquetas, contraste y scrollbars | Revisión manual/automatizada documentada | `[ ]` |
| GIF reales de uso de la aplicación | Archivo real en la carpeta correspondiente | `[ ]` |

No marques una casilla si la funcionalidad no existe todavía en el scaffold; anota la brecha como pendiente.

## 9. Actualización obligatoria de este documento

Al terminar cada fase y al finalizar todo, **actualiza este mismo `AGENTE.md`** con una tabla real. No crees un informe separado en su lugar. Reemplaza la fila `Pendiente de ejecución` por una fila por fase o comando y completa el resumen final.

### Registro de ejecución

| Fecha | Tarea | Comando / versión | Resultado | Evidencia | Observaciones |
|---|---|---|---|---|---|
| 2026-12-18 | Capturas web de demostración | Playwright + Chromium; SvelteKit + API demo | OK (solo captura) | `capturas/web/01-acceso.png` a `08-movil-oscuro.png` | Entorno del agente Linux; `pageErrors=[]`; no valida Windows ni iOS |
| Pendiente | iOS mediante GitHub Actions y Appetize | — | BLOQUEADO | — | Appetize no está disponible como conector; no hay workflow, proyecto Xcode, bindings ni bibliotecas nativas |

### Resumen final

- Instalaciones realizadas: dependencias web instaladas en el entorno del agente; no equivalen a instalaciones en el PC Windows del usuario.
- Builds ejecutados: vista previa web iniciada; no hay builds nativos nuevos.
- Pruebas superadas: captura web completada sin errores de página; no se ejecutó la suite completa en esta pasada.
- Pruebas fallidas o bloqueadas: iOS mediante GitHub Actions/Appetize bloqueado por la integración no disponible y el scaffold nativo incompleto.
- Capturas guardadas: ocho PNG de web en `capturas/web/`.
- Pendientes y siguiente acción: preparar el workflow iOS con bindings y proyecto Xcode, resolver el acceso externo a Appetize y revisar la separación nombre/SKU detectada visualmente.

Actualiza también `capturas/README.md` con el índice de archivos, fecha, descripción y si son capturas reales. Conserva los fallos y las barreras; no borres evidencia para parecer completado.

## 10. Condición de finalización

La tarea solo se puede dar por terminada cuando las instalaciones y pruebas ejecutadas estén registradas, las capturas reales estén en las carpetas del repo y este documento refleje resultados y pendientes. Si algo quedó bloqueado, el informe debe decir `BLOQUEADO` y explicar el motivo, no declarar éxito.
