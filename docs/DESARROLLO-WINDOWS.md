# Desarrollo en Windows con Docker Desktop y emulador Android

Esta guía reúne comandos para preparar una PC Windows sin presentar como
verificado algo que todavía no se ha ejecutado en ese host. Las comprobaciones
estáticas se ejecutan con Python; Docker, Gradle y el emulador requieren sus
propias herramientas y deben registrarse por separado.

## Estado actual

| Superficie | Estado en este árbol |
| --- | --- |
| API de demostración con Node en Docker Desktop | Comandos documentados; la ejecución en Windows queda pendiente. |
| PWA en Windows con proxy hacia esa API | Comandos documentados; la ejecución en Windows queda pendiente. |
| Pruebas estáticas de `mobile/` | Pueden ejecutarse con Python, sin Docker ni Android SDK. |
| Pruebas Kotlin/JVM y Robolectric | Requieren JDK 17, Gradle y los bindings y librerías nativas generados. |
| APK de Android en un emulador | Requiere compilar el APK y crear un AVD; la aplicación actual funciona offline. |
| Android conectado al API de Docker Desktop | **PENDIENTE y bloqueado actualmente**: falta el adaptador HTTP y el manifest no declara `INTERNET`. |
| iOS Simulator | No está disponible en Windows; requiere macOS, Xcode y las herramientas Apple. |

La API del comando siguiente es `scripts/dev-api.mjs`: usa memoria, es solo para
desarrollo y se reinicia al detener el contenedor. **No inicia `vxp-server` Rust
ni crea una base SQLite persistente.** El servidor Rust se compila y ejecuta con
Cargo en Windows según [README.md](../README.md).

## 1. Preparar Docker Desktop con WSL2

Instala Docker Desktop y selecciona el backend WSL2 en sus ajustes. Si WSL no
está instalado, ábrelo como administrador y ejecuta:

```powershell
wsl --install
```

Reinicia si Windows lo solicita y comprueba que Docker puede acceder al daemon:

```powershell
wsl --status
docker info
docker version
```

Para compilar los artefactos nativos Android desde los scripts Bash, instala
además una distribución Ubuntu desde WSL con `build-essential`, `curl`, `tar` y
Rust 1.100.1 mediante `rustup`. Docker Desktop no sustituye al SDK de Android ni
al emulador.

## 2. API demo en Docker Desktop y PWA en Windows

Abre PowerShell desde la raíz del repositorio. El montaje bind hace que el
contenedor lea el código de esta copia local; no copies una imagen ni una base
de datos al repositorio.

```powershell
docker run --rm -d `
  --name vxp-api-demo `
  -p 8787:8787 `
  --mount "type=bind,source=$PWD,target=/app" `
  -w /app `
  node:22 node scripts/dev-api.mjs

curl.exe --fail http://127.0.0.1:8787/healthz
docker logs vxp-api-demo
```

El servidor de demostración escucha en `0.0.0.0` dentro del contenedor y el
puerto se publica en `127.0.0.1` de Windows. En otra terminal, instala las
dependencias web y apunta Vite al puerto publicado:

```powershell
npm --prefix apps/web ci --no-audit --no-fund
$env:VXP_API_PROXY = "http://127.0.0.1:8787"
npm --prefix apps/web run dev
```

Abre la URL que muestra Vite. Si cambias el puerto publicado, cambia también
`VXP_API_PROXY`. Para detener la demo:

```powershell
docker rm -f vxp-api-demo
```

No uses `localhost` dentro del contenedor para referirse a la PC: desde un
contenedor, el host se resuelve normalmente como `host.docker.internal`. En
este flujo la PWA está en Windows y sí debe usar `127.0.0.1:8787` porque es el
puerto publicado en esa PC.

## 3. Pruebas estáticas desde PowerShell

Desde la raíz del repositorio, sin necesidad de Docker, Java o Android SDK:

```powershell
py -m unittest discover -s mobile/tools -p "test_*.py" -v
py mobile/tools/regenerar_movil.py --verificar
py mobile/tools/verificar_arquitectura.py
py mobile/tools/verificar_textos.py
```

El verificador de arquitectura omite los artefactos locales ignorados por Git,
como `android/local.properties`, `build/`, `target/` y los bindings y librerías
nativas generados. Así, ejecutar Android Studio o Gradle no debe convertir esos
archivos en un falso fallo de los tests estáticos. Los artefactos de compilación,
las credenciales y los secretos reales siguen sin versionarse.

## 4. Preparar Android Studio, Gradle y el emulador

Instala en Android Studio SDK Manager:

- Android SDK Platform 35 y Build Tools 35.0.0.
- Android NDK `27.0.12077973`.
- Platform Tools y Emulator.
- Una imagen de sistema Android 35 para `x86_64` (por ejemplo,
  `google_apis`/`x86_64`) para el emulador.
- JDK 17 para Gradle. El proyecto compila Kotlin con JVM target 17 y usa el
  wrapper Gradle 8.11.1; en Windows se invoca `gradlew.bat`, no `./gradlew`.

Crea un AVD con esa imagen x86_64 desde Android Studio Virtual Device Manager.
El Gradle del proyecto ya incluye `x86_64` entre sus ABIs, además de
`arm64-v8a` y `armeabi-v7a` para dispositivos físicos.

### Generar las dependencias nativas antes de Gradle

Una copia local limpia no contiene `android/app/src/main/jniLibs/` ni el paquete
generado `cu/vxpm/core/`: ambos se ignoran y se producen con Rust/UniFFI. Los
scripts de OpenSSL/Android usan Bash y los binarios de Linux del NDK; en una PC
Windows se ejecutan desde WSL2 Ubuntu, no desde PowerShell.

En Android Studio confirma primero las rutas del SDK. Después, en WSL2 Ubuntu,
sustituye las rutas de ejemplo por las de tu PC y el repositorio:

```bash
cd /mnt/c/ruta/VXP/mobile
export ANDROID_HOME="/mnt/c/Users/TU_USUARIO/AppData/Local/Android/Sdk"
export ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/27.0.12077973"
cargo install --locked cargo-ndk
bash tools/compilar_openssl_android.sh /tmp/vxpm-android-openssl
export ANDROID_OPENSSL_ROOT=/tmp/vxpm-android-openssl
bash tools/construir_android_jnilibs.sh \
  android/app/src/main/jniLibs android/app/src/main/java debug
```

Los scripts escriben en la ruta Windows montada por WSL, de modo que los
archivos quedan disponibles para Gradle en Windows. Si WSL informa que no
encuentra `bash\r`, la copia local tiene saltos CRLF en scripts Bash; normaliza
los scripts antes de repetir la compilación. No edites a mano los bindings ni
las librerías generadas.

Desde PowerShell, en `mobile/android`, ejecuta las pruebas JVM y compila el APK:

```powershell
Set-Location C:\ruta\VXP\mobile\android
.\gradlew.bat ktlintCheck testDebugUnitTest assembleDebug --no-daemon
```

Las pruebas Kotlin/JVM y Robolectric no necesitan un emulador. No hay una suite
instrumentada `androidTest` versionada; el emulador se usa para una prueba de
humo manual del APK compilado.

### Instalar y abrir el APK en el AVD

Con el emulador iniciado desde Android Studio:

```powershell
$adb = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"
& $adb devices
& $adb wait-for-device
$apk = (Resolve-Path "app\build\outputs\apk\debug\app-debug.apk").Path
& $adb install -r $apk
& $adb shell am start -W -n "cu.vxpm.android.debug/.MainActivity"
```

El `applicationIdSuffix` de debug explica el paquete
`cu.vxpm.android.debug`. La apertura correcta del launcher y el funcionamiento
visual deben registrarse como validación manual en Windows; no se infieren de
las pruebas estáticas.

## 5. Conexión al API: qué falta y por qué no funciona todavía

La aplicación Android actual no tiene permiso INTERNET en el manifest. Su prueba
`ComposeUiYA11yTest` exige esa ausencia porque la aplicación está pensada como
offline. Además, `RepositorioNucleoFfi` usa el núcleo local VXP-M; no hay un
adaptador HTTP que traduzca esas operaciones al contrato del servidor VXP. Por
tanto, **no hay que declarar conectada la app al API de Docker Desktop** y no
basta con configurar una URL.

Cuando se implemente ese adaptador, el emulador debe usar `10.0.2.2` para
alcanzar los servicios publicados en la PC, no `localhost` ni `127.0.0.1`. Esa
dirección es una indicación para el trabajo futuro, no una prueba de conexión
disponible hoy. También serán necesarios el permiso de red, la configuración
segura de la URL, CORS cuando corresponda y pruebas de autenticación/permisos.

## 6. iOS Simulator

Windows no puede ejecutar iOS Simulator. Para esa superficie se necesita un Mac
con Xcode, Swift, XcodeGen y los targets Rust de dispositivo/simulador; los
comandos correspondientes están en [mobile/README.md](../mobile/README.md). No se
debe marcar como validado desde este flujo de Windows.

## Evidencia que debe registrarse en la PC

Registra por separado: versión de Windows/WSL/Docker, salida de `docker info`,
resultado de `curl.exe /healthz`, versión de JDK/Gradle, salida de
`testDebugUnitTest`, AVD y salida de `adb devices`, y el resultado manual de
abrir el APK. Si alguna herramienta falta, deja esa superficie `PENDIENTE` en
lugar de copiar un resultado de CI o de otro host.
