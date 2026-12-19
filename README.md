# VXP

Sistema portable de productos, existencias, ventas y reportes. En el refactor aprobado, **el móvil primario mantiene SQLite autoritativo y el backend LAN**; el secundario se conecta a él. Desktop es un panel Tauri de administración de conexiones, sin POS/inventario, y la PWA conserva operaciones offline.

## Estado actual

- Desktop ya no arranca Axum ni empaqueta las vistas comerciales.
- `vxp-core` conserva las reglas MVP y las funciones UniFFI existentes; IPV se limita a productos, stock, ventas y reportes.
- Los tokens de dispositivo no autentican la API comercial. El bearer pertenece a una sesión de usuario y `primary`/`secondary` describe solo la conexión.
- La PWA no administra usuarios/dispositivos; incluye caché y cola offline para mutaciones MVP.
- Se añaden adaptador de backend móvil, clientes Android/iOS, workflows CI y guía Appetize para ambas plataformas.
- **No se ejecutaron en este entorno builds Rust/Tauri/Android/iOS, dispositivos, capturas nativas, subidas Appetize ni certificación de accesibilidad.** La evidencia anterior de PR #5 es histórica.

## Arquitectura rápida

```text
Desktop Tauri (usuarios/QR/revocación)
                  |
                  v
Móvil primario Android/iOS: vxp-mobile-backend + SQLite autoritativo
                  |
        API REST del backend primario
          /                 \
Secundario Android/iOS     PWA con caché/cola offline
```

No hay relay, VPS ni sincronización por Internet/datos móviles. Consulta [ARQUITECTURA.md](docs/ARQUITECTURA.md) y [Especificacion-proyecto.md](docs/Especificacion-proyecto.md).

## Vista previa web local

Requiere Node.js 22 o superior:

```bash
npm --prefix apps/web install
node scripts/dev-api.mjs
# En otra terminal:
npm --prefix apps/web run dev -- --port 5173
```

`scripts/dev-api.mjs` es una API de demostración en memoria, no el SQLite autoritativo del móvil primario. Para una PWA estática conectada a un backend real, compila con `VXP_API_BASE_URL=http://IP-LAN-DEL-PRIMARIO:8787` o configura ese valor en el entorno de Vite.

La PWA incluye productos, stock, ventas, reportes y exportaciones, además de caché/cola offline. La administración de conexiones está exclusivamente en Desktop y las apps nativas.

## Verificación web y contrato

```bash
make web-check
npm --prefix apps/web run build
make api-check
npm --prefix apps/web run test:e2e
```

En la última ejecución local de esta rama: `svelte-check` 0 errores/advertencias, 12 pruebas Vitest pasadas, cobertura 71.6 % statements/lines y build de producción correctos; el contrato OpenAPI pasó 23/23. El E2E debe ejecutarse con Chromium disponible antes de marcarlo como verificado.

## Backend y Desktop

El servidor reutilizable está en `crates/vxp-server`; el adaptador que se ejecuta en el móvil primario está en `crates/vxp-mobile-backend`. Desktop se compila desde `crates/vxp-desktop` y se conecta al gateway del primario:

```bash
cargo check --workspace
cargo test --workspace
cd crates/vxp-desktop && cargo tauri dev
```

Estos comandos requieren Rust y las dependencias de Tauri del sistema operativo. No se ejecutaron en el entorno actual.

## Generación y pruebas móviles locales

```bash
bash scripts/build-mobile-rust.sh
```

### Android

Requiere JDK 17, Android SDK 35, Platform-Tools, NDK, Rust y Cargo NDK:

```bash
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 build -p vxp-mobile-backend --release
# Copia libvxp_mobile_backend.so a apps/android/app/src/main/jniLibs/{arm64-v8a,x86_64}/
cd apps/android
./gradlew testDebugUnitTest assembleDebug
adb devices
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

En el emulador, el host del equipo suele ser `10.0.2.2`; en un teléfono físico usa la IP LAN del primario. Activa depuración USB/Wi-Fi y prueba primero en un dispositivo real antes de liberar.

### iOS

Requiere macOS, Xcode, Rust y XcodeGen:

```bash
rustup target add aarch64-apple-ios-sim
cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios-sim
# Copia las .a generadas a apps/ios/Rust/
cd apps/ios
xcodegen generate
xcodebuild -project Vxp.xcodeproj -scheme Vxp -sdk iphonesimulator \
  -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO build
```

Para dispositivo físico se necesitan Device Hub, cuenta/equipo Apple, bundle ID y perfil de aprovisionamiento. Para compilar el destino de dispositivo usa `aarch64-apple-ios` y copia la biblioteca correspondiente. Un simulador no replica todas las funciones ni el rendimiento físico.

## GitHub Actions y Appetize

- `.github/workflows/ci.yml`: web, Rust/FFI, Android e iOS simulator/XCTest.
- `.github/workflows/appetize.yml`: ejecución manual con `workflow_dispatch`, eligiendo `android` o `ios`.
- Android sube `app-debug.apk`; iOS sube `Vxp-app.zip` con un `.app` de simulador, nunca `.ipa`.
- Configura `APPETIZE_API_TOKEN` y, si actualizas apps, `APPETIZE_ANDROID_PUBLIC_KEY` o `APPETIZE_IOS_PUBLIC_KEY`.
- La acción oficial `appetizeio/github-action-appetize@v1.1.0` usa `node24`; en runner autoalojado requiere `v2.327.1` o posterior.

No se realizó ninguna subida Appetize desde esta sesión.

## Documentación y evidencia

- [Guía de ejecución y registro](AGENTE.md)
- [Capturas e historial de evidencia](capturas/README.md)
- [Contrato OpenAPI](packages/api/openapi.json)
- [Identidad visual](packages/design/README.md)

Las capturas y builds antiguos no deben presentarse como evidencia del refactor actual. Las nuevas capturas nativas y la revisión manual de accesibilidad quedan pendientes hasta disponer de los toolchains y dispositivos.
