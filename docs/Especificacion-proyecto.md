# VXP — Especificación del proyecto MVP

> **Fecha:** 2026-12-18
> **Alcance aprobado:** refactor completo del MVP multiplataforma, LAN y distribución local.
> **Estado de evidencia:** código y pruebas web actualizados; builds nativos y pruebas en dispositivos pendientes de ejecución.

## 1. Producto y objetivos

VXP es un sistema portable de productos, existencias, ventas y reportes. El móvil primario mantiene SQLite autoritativo y el backend LAN; el secundario se conecta a él. Desktop administra conexiones sin incluir POS. La PWA conserva operaciones offline y no administra dispositivos.

Objetivos del MVP:

- Registrar y consultar productos, movimientos de stock, ventas, alertas y reportes.
- Mantener las reglas y la FFI compartidas en Rust.
- Emparejar Android/iOS por QR en una LAN de confianza, con tokens de un solo uso.
- Separar la autorización del usuario de la función `primary`/`secondary` del dispositivo.
- Permite a la PWA registrar operaciones offline y reenviarlas al recuperar conexión.
- Entregar guía local y workflows de GitHub Actions/Appetize para Android e iOS.

## 2. Roles y permisos

| Rol comercial | Permisos MVP |
|---|---|
| `admin` | Todos los permisos comerciales y administración de usuarios/conexiones desde Desktop. |
| `manager` | Productos, stock, ventas, reportes y exportaciones. |
| `operator` | Consultas autorizadas, stock y ventas. |
| `reader` | Solo lectura de recursos autorizados. |

| Rol de conexión | Significado |
|---|---|
| `primary` | El dispositivo ejecuta el backend y su SQLite autoritativo. |
| `secondary` | El dispositivo se conecta al backend del primario. |

Ningún rol de dispositivo concede permisos comerciales. El bearer de la API es una sesión de usuario; `device_token` se usa exclusivamente para vincular la conexión durante el emparejamiento/inicio de sesión.

## 3. Plataformas

| Superficie | Respuesta |
|---|---|
| Desktop Tauri | Panel nativo de gateway, usuarios, QR y revocación. Sin POS, catálogo, stock, ventas ni reportes. |
| Móvil primario Android/iOS | `vxp-mobile-backend` + SQLite autoritativo + API LAN. |
| Móvil secundario Android/iOS | Cliente nativo conectado al primario; sin otra base autoritativa. |
| PWA | Shell estática instalable, caché y cola offline; sin administración de conexiones/usuarios. |
| Backend Rust | `vxp-server` reutilizable y `vxp-mobile-backend` como adaptador UniFFI. |
| Núcleo | `vxp-core`: reglas MVP existentes y FFI conservada. |

No se incluyen relay, VPS, base de datos en la nube, publicación en tiendas ni sincronización por datos móviles/Internet.

## 4. Reglas de calidad IPV dentro del MVP

IPV no añade una funcionalidad comercial nueva. Aplica las reglas ya existentes:

- SKU y nombre obligatorios; precio, stock, reservas y cantidades válidas; stock nunca negativo.
- Revisiones optimistas para evitar pérdida de actualizaciones.
- Venta atómica: valida todas las líneas y desconta existencias solo si toda la operación es válida.
- Reportes calculados con las consultas MVP existentes desde productos activos, stock disponible y ventas del día.
- Exportaciones CSV/JSON de productos y ventas.
- Pruebas de dominio, FFI, API, web y clientes nativos cuando sus toolchains estén disponibles.

## 5. Offline PWA

La PWA guarda caché de datos MVP y una cola persistente de mutaciones compatibles. Valida contra la caché, actualiza la copia local y reenvía en orden al recuperar red. Un error de red o un conflicto de revisión detiene la cola sin perder la operación. Las altas offline se remapan al ID autoritativo cuando el backend responde, de modo que stock y ventas posteriores no reenvían el ID temporal. Cerrar sesión limpia caché, cola y remap.

## 6. Seguridad

- Contraseñas Argon2id y sesiones aleatorias de corta duración.
- Tokens de emparejamiento de un solo uso y caducidad; el QR no contiene contraseñas.
- Los tokens de dispositivo no aceptan la API comercial como bearer.
- Las rutas de usuarios/dispositivos exigen usuario administrador y se consumen desde Desktop.
- Revocar una conexión invalida sus sesiones asociadas.
- LAN de confianza o TLS; no exposición pública ni relay.
- No guardar secretos, bases SQLite o datos personales en capturas/logs.

## 7. Pruebas y evidencia requerida

| Nivel | Comando/herramienta | Evidencia |
|---|---|---|
| Rust/FFI/API | `cargo check --workspace`, `cargo test --workspace`, `node scripts/check-api-contract.mjs` | Salidas y tests de dominio/servidor/adaptador. |
| Web | `npm --prefix apps/web run check`, `test:coverage`, `build` | TypeScript/Svelte, cobertura mínima 70 % y build. |
| E2E web | `npm --prefix apps/web run test:e2e` | Flujo crítico de productos, venta, reportes y descargas. |
| Android local | Gradle, Rust/Cargo NDK, emulador o teléfono con ADB | `testDebugUnitTest`, `assembleDebug`, instalación y flujo LAN/QR. |
| iOS local | Xcode, Rust simulator/device, XCTest | Build simulador, XCTest y, si hay dispositivo, prueba física firmada. |
| CI | `.github/workflows/ci.yml` | Jobs web/Rust/Android/iOS en GitHub-hosted runners. |
| Appetize | `.github/workflows/appetize.yml` | APK Android y `.app` iOS comprimido, upload manual con token de organización. |
| Accesibilidad | axe + revisión manual | Teclado, foco, etiquetas, contraste, temas y tamaños; no se certifica solo con capturas. |

**Cobertura mínima web:** 70 % en las métricas configuradas; no se atribuye una cobertura global ficticia.

## 8. Criterios de aceptación del refactor

- [x] Desktop ya no arranca el backend ni empaqueta/rutas el POS o inventario.
- [x] El código distingue roles de usuario y `primary`/`secondary` de conexión.
- [x] Los tokens de dispositivo ya no autentican la API comercial.
- [x] IPV se limita a reglas MVP de productos, stock, ventas y reportes.
- [x] La PWA no contiene administración de usuarios/dispositivos y conserva cola offline.
- [x] Se conservan las funciones UniFFI existentes y se añade el adaptador del backend primario.
- [x] Existen guías locales y workflows GitHub Actions/Appetize para Android e iOS.
- [ ] `cargo check/test --workspace` ejecutado en un entorno con Rust.
- [ ] Desktop Tauri compilado y probado sin POS.
- [ ] Android compilado, instalado y probado en emulador/teléfono.
- [ ] iOS compilado, XCTest y prueba en simulador/dispositivo ejecutados.
- [ ] Subidas y sesiones Appetize de Android/iOS ejecutadas.
- [ ] Capturas nativas nuevas y revisión manual de accesibilidad completadas.

## 9. Ejecución Appetize

El workflow manual requiere el secreto `APPETIZE_API_TOKEN` y, opcionalmente, las public keys para actualizar aplicaciones existentes. Android usa `assembleDebug` y sube `.apk`; iOS usa `iphonesimulator`, empaqueta `.app` en `.zip` y sube ese archivo, no `.ipa`. La acción oficial requiere `node24`; en runners autoalojados se exige runner `v2.327.1` o posterior.

## 10. Estado actual de la ejecución

Las comprobaciones web y de contrato se ejecutan en el entorno de desarrollo cuando sus dependencias están disponibles. No se afirman builds Rust/Tauri/Android/iOS, capturas nativas, uploads Appetize ni certificación WCAG para este refactor. La evidencia histórica de PR #5 se conserva como historial, no como resultado de esta rama.
