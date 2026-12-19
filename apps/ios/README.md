# VXP iOS

Proyecto SwiftUI generado con [XcodeGen](https://github.com/yonaskolb/XcodeGen). La app puede actuar como **primario** (SQLite autoritativo + `vxp-mobile-backend`) o **secundario** (cliente HTTP del primario). El scanner QR lee el enlace nativo `vxp://pair` y también permite pegar el token manualmente.

## Generación local

Requiere macOS, Xcode, Rust stable y XcodeGen:

```bash
cd ../..
bash scripts/build-mobile-rust.sh
rustup target add aarch64-apple-ios-sim
cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios-sim
mkdir -p apps/ios/Rust
cp target/aarch64-apple-ios-sim/release/libvxp_mobile_backend.a apps/ios/Rust/
cd apps/ios
xcodegen generate
```

`project.yml` compila los wrappers de `vxp-core` y `vxp-mobile-backend` en un mismo módulo de la app y enlaza una sola vez `libvxp_mobile_backend.a`. Los dos headers se exponen mediante el módulo C compartido `VxpFFI`; `OTHER_SWIFT_FLAGS` pasa ese modulemap personalizado a Clang porque XcodeGen no lo configura automáticamente para una app. No copies ni enlaces también `libvxp_core.a`, porque duplicaría símbolos. No copies las bibliotecas como evidencia de una compilación: son artefactos locales de build.

## Compilar y probar

```bash
xcodebuild -project Vxp.xcodeproj -scheme Vxp \
  -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
  CODE_SIGNING_ALLOWED=NO build

xcrun simctl list devices available
xcodebuild test -project Vxp.xcodeproj -scheme Vxp \
  -destination 'platform=iOS Simulator,id=UDID-DISPONIBLE' \
  CODE_SIGNING_ALLOWED=NO
```

Para dispositivo físico se necesitan Device Hub, cuenta/equipo Apple, bundle ID y perfil de aprovisionamiento. Para ese destino compila `vxp-mobile-backend` con `aarch64-apple-ios`, copia su `.a` y regenera el proyecto. Un simulador no replica todas las funciones ni el rendimiento físico.

## Flujo de red

1. En el primario selecciona **Primario**, configura la ruta SQLite y pulsa **Iniciar backend**.
2. Desktop conecta a la API del primario y genera una invitación QR de un solo uso.
3. En el secundario selecciona **Secundario**, lee el QR o pega el token y registra la conexión.
4. Inicia sesión con un usuario; el token de conexión se envía en `device_token`, no como bearer comercial.
5. Revoca la conexión desde Desktop para invalidar sus sesiones.

El permiso de cámara se solicita al escanear. En redes locales sin TLS se requiere una LAN de confianza; no uses `localhost` desde un teléfono para llegar al primario.

## Estado de evidencia

Los archivos Swift, XCTest y workflows están incluidos, pero en el entorno actual no hay Xcode ni simulador. No se ejecutó una compilación iOS ni una subida Appetize; consulta `../../AGENTE.md` para el estado `OK`/`PENDIENTE`.
