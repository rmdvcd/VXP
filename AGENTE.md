# AGENTE.md — ejecución local, móvil y evidencia

> Guía para la rama `arena/10c4966d-vxp` y el refactor aprobado el 2026-12-18.
> **No ejecutar commits, push ni merge salvo solicitud expresa del usuario.**

## 1. Decisiones y reglas de trabajo

1. Trabaja desde la raíz del repo y en la rama activa; no cambies de rama.
2. `alcance=completo`; Desktop pierde POS/inventario; IPV se limita a reglas MVP existentes de productos, stock, ventas y reportes.
3. El **móvil primario** mantiene SQLite autoritativo y el backend. El secundario se conecta a él; no hay otra base autoritativa ni relay/VPS.
4. Desktop es un panel Tauri nativo de gateway/usuarios/QR/revocación. No arranca el servidor ni empaqueta la web comercial.
5. La PWA no administra conexiones/usuarios y conserva caché/cola offline para operaciones MVP.
6. Los roles `admin/manager/operator/reader` son comerciales. `primary/secondary` describe solo la conexión. Un token de dispositivo no es bearer comercial.
7. Conserva las funciones UniFFI existentes; el adaptador `vxp-mobile-backend` es adicional.
8. No uses relay, nube ni datos móviles para sincronización. PC, PWA y móviles deben usar una LAN de confianza o TLS.
9. No guardes contraseñas, tokens, SQLite, datos personales o secretos en logs/capturas.
10. Instalar dependencias no equivale a ejecutar una prueba. Registra `OK`, `FALLO` o `PENDIENTE`, comando, versión y evidencia real.
11. No repitas las correcciones visuales, rebase ni resolución de conflictos de PR #5.

## 2. Estado de esta ejecución

| Área | Estado | Evidencia/observación |
|---|---|---|
| `svelte-check` | OK | 0 errores y 0 advertencias tras `npm --prefix apps/web run check`. |
| Vitest/cobertura | OK | 12 pruebas pasadas; 71.6 % statements/lines, umbral 70 %. |
| Build web | OK | `npm --prefix apps/web run build` completó. |
| OpenAPI | OK | `node scripts/check-api-contract.mjs`: 23 rutas Rust y 23 paths. |
| Playwright E2E actual | PENDIENTE | Debe ejecutarse con Chromium; el resultado anterior es histórico. |
| Rust workspace/FFI | PENDIENTE | Cargo temporal no pudo acceder a crates.io; workspace sin compilar. |
| Desktop Tauri nuevo | PENDIENTE | No se compiló ni capturó; no hay evidencia de la ventana de conexiones. |
| Android nuevo | PENDIENTE | No hay JDK/Android SDK/ADB; no se compiló/instaló APK. |
| iOS nuevo | PENDIENTE | No hay Xcode/simulador/dispositivo; no se ejecutó XCTest/build. |
| Appetize Android/iOS | PENDIENTE | No hay conector ni subida; workflows manual están añadidos. |
| Accesibilidad nativa nueva | PENDIENTE | No se certifica con las capturas históricas. |

## 3. Preparación

Verifica y anota las versiones reales:

```bash
node --version
npm --version
git --version
rustc --version
cargo --version
java -version
adb version
xcodebuild -version   # solo macOS
```

Instala solo lo necesario con fuentes oficiales. En Windows, si se requiere administrador, firewall o cambio de red, detente y solicita confirmación. No instales de nuevo Docker si ya funciona.

## 4. Web y API de demostración

```bash
npm --prefix apps/web install
npm --prefix apps/web run check
npm --prefix apps/web run test:coverage
npm --prefix apps/web run build
node scripts/check-api-contract.mjs
node scripts/dev-api.mjs
# Otra terminal:
npm --prefix apps/web run dev -- --port 5173
# Otra terminal, con Chromium:
npm --prefix apps/web run test:e2e
```

`scripts/dev-api.mjs` es demo en memoria y se reinicia al detenerse. No la presentes como SQLite autoritativo del móvil primario. Para una PWA estática real usa `VXP_API_BASE_URL=http://IP-LAN-DEL-PRIMARIO:8787`.

Prueba el flujo MVP: acceso, productos, edición, stock, venta atómica, reportes, CSV/JSON, tema, teclado/foco y Cola offline. Al recuperar red, revisa que las operaciones pendientes se reenvían y que un conflicto detiene la cola.

## 5. Rust y Desktop

Requiere Rust stable, Cargo y dependencias Tauri del SO:

```bash
cargo check --workspace
cargo test --workspace
cd crates/vxp-desktop
cargo tauri dev
# Paquete local, si se solicita:
cargo tauri build
```

Verifica que la ventana se titula **VXP · Administración de conexiones**, que permite conectar al gateway del primario y que no contiene productos, stock, ventas ni reportes. Genera un QR de un solo uso y comprueba que revocar invalida la sesión del dispositivo. No uses las capturas históricas del POS como evidencia de esta ventana.

## 6. Android local

Requisitos: JDK 17, Android SDK Platform 35, Platform-Tools, Build Tools, NDK, Rust y Cargo NDK.

```bash
bash scripts/build-mobile-rust.sh
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk --locked
cargo ndk -t arm64-v8a -t x86_64 build -p vxp-mobile-backend --release
```

Copia **solo `libvxp_mobile_backend.so`** producido por ese comando a:

```text
apps/android/app/src/main/jniLibs/arm64-v8a/
apps/android/app/src/main/jniLibs/x86_64/
```

Luego:

```bash
cd apps/android
chmod +x gradlew   # si corresponde en el SO
./gradlew testDebugUnitTest assembleDebug
adb devices
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

### Prueba del primario y secundario

1. Instala la app en dos dispositivos o en emulador + teléfono.
2. En el primario, elige **Primario**, conserva la ruta SQLite y pulsa **Iniciar backend**.
3. Obtén la IP LAN del primario y configúrala en el secundario. En emulador Android el host del equipo suele ser `10.0.2.2`; en teléfono usa la IP real, nunca `localhost`.
4. Desktop conecta a ese gateway. Genera QR; el dispositivo secundario lo lee o pega el token.
5. Registra la conexión `secondary` y después inicia sesión con usuario/contraseña. Comprueba que el rol del usuario determina los permisos.
6. Prueba productos, venta básica, reportes, QR, revocación y reconexión. Captura solo pantalla/dispositivo real y oculta tokens.

Activa opciones de desarrollador y depuración USB/Wi-Fi en Android; verifica `adb devices`. Google recomienda probar en un dispositivo real antes de liberar.

## 7. iOS local

Requisitos: macOS, Xcode, simulador iOS, Rust y XcodeGen.

```bash
bash scripts/build-mobile-rust.sh
rustup target add aarch64-apple-ios-sim
cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios-sim
```

Copia `libvxp_mobile_backend.a` a `apps/ios/Rust/`, genera el proyecto y compila:

```bash
cd apps/ios
xcodegen generate
xcodebuild -project Vxp.xcodeproj -scheme Vxp \
  -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
  CODE_SIGNING_ALLOWED=NO build
```

Ejecuta XCTest seleccionando un simulador disponible:

```bash
xcrun simctl list devices available
xcodebuild test -project Vxp.xcodeproj -scheme Vxp \
  -destination 'platform=iOS Simulator,id=UDID-DISPONIBLE'
```

Para dispositivo físico usa Device Hub, cuenta/equipo Apple, bundle ID y perfil de aprovisionamiento. Para dispositivo compila `vxp-mobile-backend` con `aarch64-apple-ios` y copia su `.a` correspondiente. Un simulador no replica todas las funciones o el rendimiento físico.

Prueba los mismos modos primario/secundario, QR con permiso de cámara, sesión de usuario, productos/ventas/reportes y revocación. No afirmes éxito si solo existe el scaffold Swift.

## 8. GitHub Actions

`.github/workflows/ci.yml` contiene jobs para:

- web: check, Vitest/cobertura, build, OpenAPI y Playwright;
- Rust: `cargo check/test --workspace` y contrato;
- Android: bindings, bibliotecas Rust, XCTest/Gradle y APK;
- iOS en `macos-26` (ARM64): bindings, bibliotecas simulador, XCTest y `.app`.

Los runners se eligen explícitamente. En iOS el composite selecciona un simulador disponible en lugar de asumir un nombre. Revisa los logs de cada job; un workflow añadido no demuestra que pasó.

## 9. Appetize para Android e iOS

El workflow `.github/workflows/appetize.yml` se activa manualmente desde GitHub → Actions → **Appetize upload** → elige `android` o `ios`. Requiere el secreto `APPETIZE_API_TOKEN`; las public keys opcionales permiten actualizar apps existentes.

La acción oficial es `appetizeio/github-action-appetize@v1.1.0`, usa `node24` y en runners autoalojados exige `v2.327.1` o posterior. Si la action no es compatible con el runner ARM64, usa un runner Intel compatible y compila el simulador con la arquitectura documentada.

Formatos verificados en la documentación oficial:

- **Android:** APK (`app-debug.apk`) o APKS; no subas AAB directamente.
- **iOS:** `.zip` o `.tar.gz` conteniendo `.app` de **simulador**; no IPA.

Equivalentes curl para subir manualmente, sin registrar el token en el repo:

```bash
# Android
export APPETIZE_API_TOKEN='token-de-organizacion'
curl -X POST https://api.appetize.io/v1/apps \
  -H "X-API-KEY: $APPETIZE_API_TOKEN" \
  -F "file=@app-debug.apk" -F "platform=android"

# iOS
curl -X POST https://api.appetize.io/v1/apps \
  -H "X-API-KEY: $APPETIZE_API_TOKEN" \
  -F "file=@Vxp-app.zip" -F "platform=ios"
```

Para actualizar, usa `https://api.appetize.io/v1/apps/PUBLICKEY`. La subida no equivale a ejecutar una sesión de prueba; abre el preview con el publicKey/buildId y registra el resultado por plataforma.

## 10. Accesibilidad y capturas

Revisa teclado, foco visible, etiquetas, nombres accesibles, contraste, temas claro/oscuro, áreas seguras y tamaños 320/390/768/1024 px. Automatiza axe cuando esté disponible y haz revisión manual nativa. No uses maquetas como capturas reales ni afirmes WCAG 2.2 AA solo por una auditoría automática.

Conserva capturas en `capturas/{desktop,web,android,ios}/` y registros sanitizados en `capturas/registros/`. Los archivos brutos/grandes quedan en `.tmp/` o fuera del repo.

## 11. Historial de PR #5 — no evidencia actual

La base registró web check/build/E2E, 18 tests Rust, bundles Tauri MSI/NSIS, APK Android, conexión LAN y capturas web/Desktop/Android. Esas ejecuciones pertenecen a commits anteriores y al POS Desktop que esta rama retira. No se repitieron correcciones visuales ni se atribuyen a este refactor.

Índice histórico: [`capturas/README.md`](capturas/README.md). Los registros incluyen `20261219-cargo-test-final.txt`, `20261219-tauri-build-final.txt`, `20261218-gradle-assemble.txt` y `20261219-wcag-axe.json`; consúltalos solo como historial.

## 12. Condición de finalización

Una fase solo se cierra con comando ejecutado, salida observada y evidencia saneada (sin secretos ni datos personales). Si falta toolchain o dispositivo, marca `PENDIENTE` y explica el motivo; conserva la evidencia histórica por separado. El refactor no debe declararse validado nativamente mientras Rust/Tauri, Android, iOS, Appetize o accesibilidad estén pendientes.
