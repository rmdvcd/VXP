# VXP — Arquitectura del refactor MVP

> Estado: decisiones aprobadas el 2026-12-18. Este documento describe el diseño y el código fuente; no certifica compilaciones nativas ni pruebas en dispositivos.

## 1. Alcance y decisiones vinculantes

1. **Desktop no contiene POS ni inventario.** La ventana Tauri es un panel nativo de conexión, usuarios y dispositivos. No arranca Axum, no empaqueta la web comercial y no expone productos, stock, ventas o reportes.
2. **El móvil primario es autoritativo.** Android o iOS primario ejecuta `vxp-mobile-backend` con una base SQLite propia y exposición LAN explícita. El secundario no mantiene una segunda base autoritativa.
3. **El secundario se conecta al primario.** Android e iOS usan la API HTTP del móvil primario. No hay relay, VPS ni sincronización por Internet/datos móviles.
4. **La PWA es una shell instalable con modo offline.** Conserva caché de productos/ventas/reportes y una cola local de operaciones compatibles. No administra conexiones ni usuarios y no se presenta como base autoritativa.
5. **IPV se limita a las reglas MVP existentes.** Productos, existencias/reservas, ventas y revisiones conservan las validaciones de `vxp-core`; los reportes conservan sus consultas MVP en `vxp-server`, sin módulos o funciones IPV nuevos.
6. **Se conserva la FFI existente.** `normalize_sku_ffi`, `available_stock_ffi`, `is_low_stock_ffi`, `sale_total_cents_ffi`, `next_revision_ffi` y `revisions_conflict_ffi` permanecen. El adaptador del backend es una biblioteca UniFFI adicional.
7. **Autorización y conexión son conceptos distintos.** El rol comercial pertenece al usuario; `primary`/`secondary` describe solamente la función de conexión.

## 2. Contexto

```text
                 [ Desktop Tauri nativo ]
                 usuarios · QR · revocación
                           |
                           | HTTPS o LAN de confianza
                           v
       [ Móvil primario Android/iOS ]
       vxp-mobile-backend + SQLite autoritativo
       productos · stock · ventas · reportes
                           |
             API REST/JSON del backend primario
             /                         \
            /                           \
 [ Secundario Android/iOS ]       [ PWA instalable ]
 sin SQLite autoritativo          caché + cola offline
```

Desktop se conecta al gateway del primario para administrar conexiones. La PWA puede servirse como archivos estáticos y usar `VXP_API_BASE_URL` para dirigir sus llamadas al primario; después de la primera carga puede operar offline.

## 3. Responsabilidades por crate y aplicación

### `vxp-core`

Rust independiente de Tauri, Axum y de las interfaces nativas.

- Validación de SKU, nombres, precios, cantidades y stock no negativo.
- Reservas, existencias disponibles, alertas de stock bajo y revisiones optimistas.
- Totales de ventas y reglas de descuento transaccional en el backend.
- Las consultas de reportes MVP se conservan en `vxp-server`; no se añadió una función IPV nueva.
- Bindings UniFFI existentes para Kotlin y Swift.

### `vxp-server`

Backend HTTP/SQLite reutilizable.

- API REST/JSON y contrato OpenAPI.
- Sesiones de usuario con Argon2id y tokens aleatorios.
- Persistencia transaccional de productos, stock, ventas y movimientos.
- Rutas de usuarios/dispositivos para el panel Desktop, protegidas por usuario administrador.
- En compilación `static-web`, sirve la PWA para desarrollo/escritorio; en el adaptador móvil se compila sin esa feature y solo expone API.

### `vxp-mobile-backend`

Adaptador UniFFI adicional para el móvil primario.

- `start_mobile_backend(database_path, bind_address)` abre SQLite y ejecuta el router API.
- `stop_mobile_backend()` detiene el servicio y su runtime.
- No duplica las reglas de dominio ni cambia la FFI de `vxp-core`.

### `vxp-desktop`

Tauri nativo, sin servidor ni recursos del POS.

- Inicio de sesión administrador contra el gateway del primario.
- Lista/crea usuarios comerciales.
- Genera invitaciones QR de un solo uso y lista/revoca conexiones.
- La revocación invalida las sesiones vinculada al dispositivo.

### `apps/web`

SvelteKit estática, sin administración de conexiones.

- Acceso, resumen, productos, stock, ventas, reportes y exportaciones.
- Caché local y cola persistente para mutaciones compatibles.
- Reenvío ordenado al recuperar red; un conflicto de revisión detiene la cola y no sobrescribe el servidor.
- Exportaciones offline desde la caché cuando están disponibles.

### `apps/android` y `apps/ios`

- Modos primario/secundario, lectura QR y entrada manual del token.
- Inicio/detención del backend en el primario.
- Emparejamiento, inicio de sesión de usuario, productos, ventas y reportes básicos.
- Kotlin/Compose y SwiftUI conservan las áreas seguras y el tema del sistema.

## 4. Autorización frente a administración de conexión

| Concepto | Valores | Uso |
|---|---|---|
| Rol de usuario | `admin`, `manager`, `operator`, `reader` | Permisos comerciales de productos, stock, ventas y reportes. |
| Rol de dispositivo | `primary`, `secondary` | Función de red: backend autoritativo o cliente conectado. |
| Bearer | Sesión de usuario | Obligatorio para la API comercial. |
| `device_token` | Credencial de conexión | Solo se envía en el campo del cuerpo durante emparejamiento/inicio de sesión vinculado; nunca como bearer comercial. |

Un token de dispositivo ya no autenticará lectura, ventas ni administración. Las rutas `/api/users` y `/api/devices` exigen un usuario `admin` y están destinadas al panel Desktop; la PWA no las invoca. Al revocar un dispositivo se eliminan sus sesiones asociado.

## 5. Offline PWA

- La caché guarda las respuestas MVP ya recibidas; no se inventan productos ni stock cuando no hay datos.
- Las altas, ediciones, bajas, ajustes y ventas se validan contra la caché antes de encolarse.
- La venta offline descuenta existencias en la copia local y crea una operación con identificador propio.
- Al recuperar conexión, `syncPendingOperations()` reenvía en orden. Si falla la red o hay un conflicto, la operación permanece en la cola.
- Cuando una alta offline recibe un ID del servidor, se conserva la correspondencia local→servidor y las operaciones posteriores usan ese ID; no se reenvía el ID temporal.
- La caché permanece disponible después de sincronizar para consultas y exportaciones offline; una lectura en línea la actualiza.
- El servidor y la API demo permiten preflight CORS para `Authorization` y `Content-Type`, necesario si la PWA estática se sirve desde otro origen. No se usan cookies.
- Al cerrar sesión se limpian caché, cola y correspondencias de IDs para evitar que un siguiente usuario herede operaciones de otro.
- La PWA no afirma que una venta offline ya esté confirmada por el servidor hasta recibir la respuesta.

## 6. Generación y enlace móvil

```bash
bash scripts/build-mobile-rust.sh
```

El script genera bindings de `vxp-core` y `vxp-mobile-backend` desde una única biblioteca host de `vxp-mobile-backend`, que enlaza ambos componentes UniFFI. Después debe compilarse esa misma biblioteca para cada destino:

```bash
# Android: .so por ABI
cargo ndk -t arm64-v8a -t x86_64 build -p vxp-mobile-backend --release

# iOS simulador: .a ARM64
cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios-sim

# iOS dispositivo: .a ARM64
cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios
```

Android copia `libvxp_mobile_backend.so` a `jniLibs/arm64-v8a` y `jniLibs/x86_64`; ambos wrappers Kotlin cargan esa biblioteca. iOS copia `libvxp_mobile_backend.a` a `apps/ios/Rust` y enlaza ese archivo una sola vez, mientras los wrappers Swift se compilan en un mismo módulo con el módulo C `VxpFFI`. No enlazes también `libvxp_core.a`, porque duplicaría símbolos. Los binarios generados no deben commitearse como evidencia de una compilación.

## 7. Pruebas locales y CI

- **Android local:** JDK 17, SDK 35, Platform-Tools, NDK y Rust/Cargo NDK. Comprueba `adb devices`, instala el APK y prueba emulador y teléfono físico. En emulador el host del PC se representa habitualmente como `10.0.2.2`; en un teléfono usa la IP LAN del primario.
- **iOS local:** macOS con Xcode, simulador ARM64 y Rust `aarch64-apple-ios-sim`. Para dispositivo físico se requieren Device Hub, cuenta/equipo Apple, bundle ID y perfil de aprovisionamiento. Un simulador no replica todas las funciones o el rendimiento físico.
- **GitHub Actions:** `.github/workflows/ci.yml` compila web/Rust, genera bindings, prueba Android y compila/prueba el simulador iOS. Los runners macOS `macos-26` son ARM64 según la referencia de GitHub; se selecciona un simulador disponible en el runner.
- **Appetize:** `.github/workflows/appetize.yml` se ejecuta manualmente con `workflow_dispatch`. Android sube APK; iOS sube un `.zip` con `.app` de simulador, nunca IPA. La acción oficial es `appetizeio/github-action-appetize@v1.1.0` y usa `node24`.
- **Dispositivos físicos:** Android requiere opciones de desarrollador/depuración USB o Wi-Fi y `adb devices`. iOS requiere emparejamiento en Device Hub y firma de desarrollo.

## 8. Seguridad y límites

- LAN de confianza o TLS con `VXP_TLS_CERT`/`VXP_TLS_KEY`; no se expone la API a Internet.
- No hay credenciales predeterminadas ni secretos en el QR. El QR contiene token y servidor, no contraseña.
- iOS permite HTTP local para el MVP mediante ATS; en redes no confiables debe configurarse TLS.
- No se ejecutaron builds nativos, simuladores, ADB, capturas nuevas ni certificación de accesibilidad en el entorno actual. Los workflows son configuración entregada, no resultados de ejecución.

## 9. Contrato

`packages/api/openapi.json` mantiene las 23 rutas del MVP y las rutas de administración necesarias para Desktop. `node scripts/check-api-contract.mjs` comprueba que coincidan con los handlers Rust. La ausencia de controles de administración en la PWA es una decisión de interfaz y no elimina las rutas protegidas necesarias para el panel nativo.
