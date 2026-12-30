# VXP — Arquitectura web y Rust

> Alcance vigente: una PWA SvelteKit, un núcleo y servidor Rust, un EXE portable de Windows que embebe la PWA actual y la extensión móvil VXP-M en `mobile/`.

## 1. Decisiones

1. `apps/web` es la interfaz comercial. Es una PWA responsive instalable desde un navegador compatible y se embebe también en el EXE de Windows.
2. `crates/vxp-core` contiene el dominio Rust sin dependencias de Axum o de la interfaz web.
3. `crates/vxp-server` expone la API REST y, con la feature `static-web`, sirve la PWA compilada.
4. SQLite en `vxp-server` es la única base autoritativa. La instancia primaria de Desktop reutiliza ese servidor; la secundaria no crea una base independiente.
5. `crates/vxp-desktop` es un envoltorio Tauri de Windows para la PWA actual. La extensión VXP-M no importa ese envoltorio ni Web-Desktop desde la fuente móvil.
6. VXP-M tiene un workspace Rust independiente en `mobile/`; el servicio y el transporte relay están deshabilitados, y no hay VPS, base de datos en la nube ni sincronización obligatoria por Internet en VXP.

## 2. Flujo

```text
+-------------------------------+
| PWA SvelteKit                 |
| apps/web                      |
| caché + cola offline          |
+---------------+---------------+
                | HTTP REST/JSON
                v
+-------------------------------+
| Servidor Axum + SQLite        |
| crates/vxp-server             |
+---------------+---------------+
                |
                v
+-------------------------------+
| Dominio Rust                  |
| crates/vxp-core               |
+-------------------------------+
```

La PWA puede servirse desde el mismo origen por `vxp-server`. También puede publicarse como archivos estáticos y usar `VXP_API_BASE_URL` para dirigirse a otro servidor, conservando CORS y autenticación bearer.

### Extensión móvil VXP-M

`mobile/android` y `mobile/ios` consumen `mobile/rust/crates/vxpm-ffi` mediante UniFFI. La interfaz no importa `vxp-core` directamente: los DTO y el adaptador nativo permanecen en esa frontera. En Rust, `vxpm-core` ya depende de `crates/vxp-core` para compartir `Permission` y los defaults de `Role`; `PermisoOperativo` es un alias del permiso canónico, no una enumeración duplicada.

```text
Android / iOS → vxpm-ffi (UniFFI) → vxpm-core → vxp-core
                                           │
                                           └── vxpm-domain y persistencia heredada

Contrato compartido actual: Permission, Role y sus códigos/defaults.
Equivalencia completa de productos/ventas: pendiente de un contrato checked.
```

No se afirma equivalencia de todos los modelos: VXP-M conserva stock en milésimas, turnos y metadatos que `vxp-core` no representa con las mismas reglas. Toda conversión futura debe rechazar o declarar explícitamente las diferencias, con migraciones y pruebas de round-trip; no se implementó un puente con pérdida silencioso ni una migración automática de bases.

El workspace móvil conserva el código como `PROPRIETARY`; la autorización de incorporación y sus limitaciones de relicenciación están documentadas en [mobile/LICENCIA.md](../mobile/LICENCIA.md). La extensión `.vxpm` es incompatible con respaldos anteriores y requiere una migración validada; no se implementó un conversor automático. Las compilaciones nativas se validan en CI cuando existen Rust, Gradle/JDK y Swift/Xcode; no se publican APK o IPA.

### EXE portable de Windows

`vxp-desktop` genera un único `.exe` con la PWA embebida y usa `windows_subsystem = "windows"` en release para no abrir consola. Sin argumentos muestra la selección de rol. En modo primario, el mismo proceso sirve la PWA y la API con SQLite en loopback; en modo secundario, sirve la PWA y reenvía solamente `/api` y `/healthz` a la URL del primario. Así las URLs relativas del cliente web funcionan sin modificarlas.

La interfaz secundaria solo acepta loopback. La primaria puede exponerse en LAN únicamente con `--allow-lan` y una red de confianza o TLS. Los datos predeterminados están en `vxp-data/vxp.db` junto al ejecutable; `--data-dir` permite elegir otra ubicación.

## 3. Responsabilidades

### `vxp-core`

- Validación de SKU, nombre, precio, cantidades y stock no negativo.
- Reservas, existencias disponibles y alertas de stock bajo.
- Totales de ventas y reglas de dominio transaccional usadas por el backend.
- Revisiones optimistas y detección de conflictos.
- Roles comerciales de usuario.

### `vxp-server`

- API REST/JSON y contrato OpenAPI.
- Sesiones de usuario con Argon2id y tokens aleatorios.
- Persistencia transaccional de productos, movimientos, stock y ventas.
- Consultas de reportes y exportaciones CSV/JSON.
- Servicio de `apps/web/build` cuando se activa `static-web`.
- TLS opcional mediante `VXP_TLS_CERT` y `VXP_TLS_KEY`.

### `apps/web`

- Acceso, resumen, productos, stock, ventas, reportes y exportaciones.
- Caché local y cola persistente para mutaciones compatibles.
- Reenvío ordenado al recuperar red; un conflicto detiene la cola.
- Exportaciones offline desde la caché cuando existen datos.
- Interfaz responsive y PWA instalable; el EXE de Windows utiliza exactamente esta misma compilación.

### `vxp-desktop`

- Embebe `apps/web/build` en el ejecutable y sirve los assets desde loopback.
- Primaria: abre SQLite y expone la API autoritativa; secundaria: proxy local al primario.
- No abre consola en release y no genera un instalador: el entregable es el `.exe` portable.

## 4. Autenticación y permisos

| Concepto | Valores | Uso |
|---|---|---|
| Rol de usuario | `admin`, `manager`, `operator`, `reader` | Permisos comerciales. |
| Bearer | Sesión de usuario | Obligatorio para la API comercial. |
| Contraseña | Al menos 12 caracteres al crearla | Se almacena como hash Argon2id. |

`/api/users` y `PUT /api/users/{id}` exigen un usuario `admin`. La actualización admite rol, `active` y contraseña opcional; no permite desactivar la cuenta propia ni dejar cero administradores activos. Al desactivar un usuario o cambiar su contraseña se cierran sus sesiones. `primary`/`secondary` describe la función de conexión del EXE, no un rol comercial ni una credencial de dispositivo independiente de la sesión de usuario. No existe emparejamiento QR.

### Límites de autenticación

El limitador de `login` y `setup` es **en memoria y por proceso**; no persiste bloqueos entre reinicios ni confía en `X-Forwarded-For`. La clave es el nombre de usuario normalizado. De forma predeterminada permite 5 fallos, bloquea durante 300 segundos con backoff exponencial (máximo 1 hora) y reinicia el estado tras 24 horas sin actividad; `VXP_AUTH_MAX_ATTEMPTS` y `VXP_AUTH_BLOCK_SECONDS` permiten ajustarlo. Las respuestas de bloqueo incluyen `Retry-After`; los fallos y el bloqueo que alcanzan se registran en `audit_events` sin guardar credenciales.

Los cuerpos de autenticación están limitados a 4096 bytes. El nombre admite 1–64 caracteres y la contraseña como máximo 128; al crear o restablecerla se exige un mínimo de 12. Para usuarios inexistentes se ejecuta un hash Argon2id dummy válido antes de responder `401`, con el mismo mensaje que una contraseña incorrecta.

### Paginación compatible

Los listados de productos, ventas, clientes, proveedores, usuarios y órdenes de compra aceptan `limit` y `offset` opcionales. Sin parámetros devuelven el array completo por compatibilidad; al solicitar una página, el límite predeterminado es 50 y el máximo 100. La respuesta sigue siendo un array y las cabeceras `X-Total-Count`, `X-Limit` y `X-Offset` exponen el total y la página efectiva. La PWA usa «cargar más» y no recorta listas sin aviso; las páginas parciales offline se guardan por separado de las colecciones completas.

## 5. Offline PWA

- Los respaldos emitidos son v3 (milésimas). v1/v2 legacy se normalizan antes de deserializar con una multiplicación checked de unidades a milésimas; los subtotales se validan y las mezclas de contratos se rechazan.
- Las cachés y colas legacy se adaptan dentro de su propia clave de sucursal. Los campos `null` de cachés parciales se conservan y una caché ya convertida no se multiplica otra vez.
- La caché guarda respuestas recibidas; no inventa productos ni stock.
- Las mutaciones compatibles se validan contra la caché antes de encolarse.
- Una venta offline actualiza la copia local y crea una operación propia.
- Al recuperar conexión, `syncPendingOperations()` reenvía en orden.
- Red o conflicto de revisión dejan la operación en la cola sin sobrescribir el servidor.
- Una alta offline recibe su ID autoritativo y las operaciones posteriores usan la correspondencia local→servidor.
- La caché permite consultas y exportaciones offline; una lectura en línea la actualiza.
- Al cerrar sesión se conservan caché, cola y correspondencias de IDs; solo el descarte explícito de datos offline las elimina.
- Una operación offline no se presenta como confirmada hasta recibir respuesta del servidor.
- Las mutaciones usan `Idempotency-Key`; un reintento idéntico reutiliza el recibo y una clave reutilizada con otro método, ruta o cuerpo recibe `409`.
- Los recibos legacy sin huella de solicitud se rechazan con `409` para no repetir efectos sin poder comprobar el cuerpo original.
- Las páginas con `limit`/`offset` se guardan por URL y su total desde `X-Total-Count`.
- Sin una página parcial correspondiente, un offset offline se deriva solo de una colección completa; si no existe, la lectura offline falla en lugar de inventar datos.
- Los resúmenes y alertas derivados se recalculan solo con caché completa; si faltan datos, se invalidan en lugar de mostrar cifras obsoletas.
- Una caché llena no impide lecturas online ni encolar la cola; se descarta la copia de caché obsoleta sin perder la operación.

## 6. Red y seguridad

- Loopback es el valor seguro predeterminado de `VXP_LISTEN`.
- Escuchar en LAN exige `VXP_ALLOW_LAN=true`; en redes no confiables usa TLS o HTTPS seguro.
- CORS permite `Authorization`, `Content-Type` e `Idempotency-Key` cuando la PWA estática usa otro origen.
- No hay cookies ni credenciales predeterminadas.
- No guardes secretos, bases SQLite o datos personales en capturas y logs.

## 7. Contrato y pruebas

`packages/api/openapi.json` documenta las rutas del servidor web. `node scripts/check-api-contract.mjs` comprueba coincidencia con los handlers Rust.

Los comandos de validación son `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, las comprobaciones de `apps/web` y el E2E de Playwright, ejecutados directamente en el equipo. En Windows, `scripts/test-desktop.ps1` valida además los dos procesos del EXE y el subsistema GUI. Los resultados deben ejecutarse y registrarse por separado.
