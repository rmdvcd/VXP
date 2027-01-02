# VXP — Arquitectura web y Rust

> Alcance vigente: una PWA comercial SvelteKit, un núcleo y servidor Rust, un Desktop portable para Windows y Linux con icono tray y la extensión móvil VXP-M en `mobile/`.

## 1. Decisiones

1. `apps/web` es una única interfaz responsive e instalable. Desktop de Windows y Linux conserva el launcher del servidor del sistema y abre la PWA principal en el navegador del sistema; la PWA y las apps móviles consumen las mismas rutas y API.
2. `crates/vxp-core` contiene el dominio Rust sin dependencias de Axum o de la interfaz web.
3. `crates/vxp-server` expone la API REST y, con la feature `static-web`, sirve la PWA compilada.
4. SQLite en `vxp-server` es la única base autoritativa. La instancia primaria de Desktop reutiliza ese servidor; la secundaria no crea una base independiente.
5. `crates/vxp-desktop` es un envoltorio Tauri para Windows y Linux que lanza el servidor y ofrece un launcher de conexiones y tray. Su única WebView es el launcher; no crea ventanas para Panel, Ajustes o Usuarios. La extensión VXP-M no importa ese envoltorio ni Web-Desktop desde la fuente móvil.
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

La PWA puede servirse desde el mismo origen por `vxp-server`. También puede publicarse como archivos estáticos y usar `VXP_API_BASE_URL` para dirigirse a otro servidor, conservando CORS y autenticación bearer. En ese caso el build incorpora el origen de API a `connect-src` y el servidor debe admitir el origen de la PWA mediante `VXP_ALLOW_ORIGINS`.

### Extensión móvil VXP-M

`mobile/android` y `mobile/ios` consumen `mobile/rust/crates/vxpm-ffi` mediante UniFFI. La interfaz no importa `vxp-contracts` directamente: los DTO y el adaptador nativo permanecen en esa frontera. En Rust, `vxpm-core` ya depende de `crates/vxp-contracts` para compartir `Permission`, `Capability` y los defaults de `Role`; `PermisoOperativo` es un alias del permiso canónico, no una enumeración duplicada.

```text
Android / iOS → vxpm-ffi (UniFFI) → vxpm-core → vxp-contracts
                                           │
                                           └── vxpm-domain y persistencia heredada

Contrato compartido actual: Permission, Capability, Role y sus códigos/defaults.
Equivalencia completa de productos/ventas: pendiente de un contrato checked.
```

No se afirma equivalencia de todos los modelos: VXP-M conserva stock en milésimas, turnos y metadatos que `vxp-core` no representa con las mismas reglas. Toda conversión futura debe rechazar o declarar explícitamente las diferencias, con migraciones y pruebas de round-trip; no se implementó un puente con pérdida silencioso ni una migración automática de bases.

El workspace móvil conserva el código como `PROPRIETARY`; la autorización de incorporación y sus limitaciones de relicenciación están documentadas en [mobile/LICENCIA.md](../mobile/LICENCIA.md). La extensión `.vxpm` es incompatible con respaldos anteriores y requiere una migración validada; no se implementó un conversor automático. Las compilaciones nativas se validan en CI cuando existen Rust, Gradle/JDK y Swift/Xcode; no se publican APK o IPA.

### Desktop portable de Windows y Linux

`vxp-desktop` está configurado para generar un `.exe` en Windows y un AppImage en Linux con la interfaz del launcher embebida; en Windows usa `windows_subsystem = "windows"` en release para no abrir consola. Sin argumentos muestra el launcher de conexiones. En modo primario, el proceso sirve la PWA completa y la API con SQLite en loopback; en modo secundario, proxifica todas las peticiones —API, PWA y assets— a la URL del primario y no abre SQLite local. La PWA principal se abre en el navegador del sistema, no en una WebView comercial.

En Windows, el icono de la barra de tareas abre un menú al clic derecho con **Abrir PWA en el navegador, Abrir launcher y Salir**, y el clic izquierdo abre la PWA activa en el navegador. Tauri 2.13 no permite configurar los botones del menú en Linux: allí el menú contextual nativo usa el clic derecho, mientras que el evento de clic izquierdo solo está disponible con la feature `linux-ksni`, que no se activa automáticamente. El comportamiento visual de Linux queda pendiente de validación. **Abrir launcher** reutiliza la pantalla nativa de primaria/secundaria; **Abrir PWA** utiliza la URL raíz del servidor activo. Cerrar el launcher la envía al tray; **Salir** termina el proceso.

Desktop no define una superficie administrativa comercial ni una allowlist: sólo administra el launcher y delega la PWA al navegador. El editor de usuarios de la PWA administra capacidades granulares y conserva la proyección legacy; `users_manage` protege la gestión de empleados y las capacidades comerciales protegen sus módulos en la PWA y los clientes móviles. `Admin` es la cuenta técnica del desarrollador y `Jefe` la del dueño: sólo Admin gestiona cuentas Admin y delegar `cash_reopen`/`license_delete`; Jefe y los empleados conservan el aislamiento por sucursal. La lista de usuarios oculta únicamente la cuenta técnica bootstrap `admin` para actores no Admin, también al paginar; Admin conserva su gestión y los permisos no cambian. La primaria autentica cada operación contra su base SQLite; la secundaria no tiene SQLite propio y simplemente proxifica al primario. `/ventas`, `/productos`, `/reportes`, `/api/sync/changes`, `/api/audit`, `/api/backup` y los demás recursos disponibles responden según el contrato del servidor, no con un `403` específico de Desktop. El service worker, el manifest y el fallback SPA se sirven sin modificar el HTML.

La interfaz secundaria solo acepta loopback. La primaria puede exponerse en LAN únicamente con `--allow-lan` y una red de confianza o TLS. `VXP_DATA_DIR` tiene prioridad para el directorio de datos; sin esa variable, Windows usa `%APPDATA%\VXP` o `%LOCALAPPDATA%\VXP`, y Linux/Unix usa `$XDG_DATA_HOME/vxp` o `~/.local/share/vxp`. `--data-dir` permite elegir otra ubicación; la secundaria no abre SQLite local.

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
- Interfaz responsive y PWA instalable; Desktop de Windows y Linux conserva el launcher y abre esta PWA en el navegador del sistema.
- La PWA conserva el service worker, la caché y la sincronización de sus operaciones compatibles; Desktop no aplica restricciones comerciales diferentes.

### `vxp-desktop`

- Embebe la interfaz del launcher en el binario; el servidor sirve los assets de la PWA desde loopback para su apertura externa.
- Crea el icono tray y el menú **Abrir PWA en el navegador, Abrir launcher y Salir** con Tauri `2.13.1`.
- Primaria: abre SQLite y expone la API completa y la PWA autoritativas.
- Secundaria: proxy local de todas las peticiones al primario, sin SQLite ni una segunda allowlist.
- En Windows no abre consola en release y genera el `.exe` portable; en Linux el flujo de CI genera un AppImage.

## 4. Autenticación y permisos

| Concepto | Valores | Uso |
|---|---|---|
| Rol de usuario | `admin`, `jefe`, `supervisor`, `economico`, `contador`, `auditor`, `almacenero`, `vendedor` | Roles canónicos; `manager`, `operator` y `reader` se conservan para bases legacy. |
| Bearer | Sesión de usuario | Obligatorio para la API comercial. |
| PIN | 6 dígitos para Admin/Jefe; 4 para los demás roles nuevos | Se almacena como hash Argon2id; las contraseñas legacy existentes siguen aceptando el login. |

`/api/users` y `PUT /api/users/{id}` exigen la capacidad `users_manage`; Admin y Jefe la heredan por defecto, pero un override explícito puede concederla o retractarla. Sólo Admin (desarrollador) puede crear o modificar cuentas Admin y delegar `cash_reopen`/`license_delete`. Las demás capacidades administrativas granulares —incluidos `users_manage`, `settings_manage`, `audit_read`, `backup_create`, `backup_restore` y `license_manage`— son delegables. El umbrella legacy `administration` no se expone como permiso efectivo a no-Admin y su proyección retira `cash_reopen`/`license_delete`; los valores granulares reservados escritos explícitamente por un no-Admin se rechazan al guardar. Los overrides reservados ya persistidos se sanean al actualizar la cuenta, sin bloquearla, y al promocionarla sin un override nuevo no reintroducen capacidades reservadas. Las altas de un Jefe heredan sus sucursales activas; los listados y actualizaciones de empleados se limitan a usuarios cuyo ámbito activo está contenido en el del actuante, y las asignaciones no pueden salir de ese ámbito. La actualización admite rol, `active`, capacidades y PIN opcional; no permite desactivar la cuenta propia ni dejar cero cuentas Admin activas con `users_manage`. Al desactivar un usuario o cambiar su PIN se cierran sus sesiones. `primary`/`secondary` describe la función de conexión de Desktop, no un rol comercial ni una credencial de dispositivo independiente de la sesión de usuario. No existe emparejamiento QR.

### Límites de autenticación

El limitador de `login`, `setup` y `owner-setup` es **en memoria y por proceso**; no persiste bloqueos entre reinicios ni confía en `X-Forwarded-For`. La clave es el nombre de usuario normalizado. De forma predeterminada permite 5 fallos, bloquea durante 300 segundos con backoff exponencial (máximo 1 hora) y reinicia el estado tras 24 horas sin actividad; `VXP_AUTH_MAX_ATTEMPTS` y `VXP_AUTH_BLOCK_SECONDS` permiten ajustarlo. Las respuestas de bloqueo incluyen `Retry-After`; los fallos y el bloqueo que alcanzan se registran en `audit_events` sin guardar credenciales.

Los cuerpos de autenticación están limitados a 4096 bytes. El nombre admite 1–64 caracteres y la contraseña como máximo 128. Las altas nuevas exigen el PIN exacto de cada rol (6 dígitos para Admin/Jefe y 4 para los demás); las contraseñas legacy almacenadas pueden seguir usándose para iniciar sesión. Para usuarios inexistentes se ejecuta un hash Argon2id dummy válido antes de responder `401`, con el mismo mensaje que una contraseña incorrecta.

### Respaldos y restauración

`GET /api/backup` requiere `backup_create`. La proyección de cuentas, incluidos `password_hash` y los recibos de operación, se limita a Admin con `users_manage`; Jefe puede descargar los datos comerciales con `users` y `operation_receipts` vacíos. En `/api/backup/restore`, un Backup con `users: []` conserva las cuentas existentes y reactiva sólo las sucursales y asignaciones necesarias para esas cuentas. Si el Backup incluye cuentas, se exige Admin con `users_manage`, se conserva la sesión del actuante y la transacción debe dejar al menos un Admin activo con `users_manage`. Los backups importados a SQLite usan `users` como ámbito autoritativo cuando está no vacío, no añaden cuentas demo de fallback y rechazan transaccionalmente cualquier Backup que no deje al menos un Admin activo con `users_manage`.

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
- No hay cookies. La base nueva crea `admin` con PIN inicial `910409`; el cliente crea después su cuenta Jefe separada y debe cambiar el PIN técnico.
- No guardes secretos, bases SQLite o datos personales en capturas y logs.

## 7. Contrato y pruebas

`packages/api/openapi.json` documenta las rutas del servidor web. `node scripts/check-api-contract.mjs` comprueba coincidencia con los handlers Rust.

Los comandos de validación son `cargo fmt -p vxp-server -p vxp-desktop -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, las comprobaciones de `apps/web` y el E2E de Playwright, ejecutados directamente en el equipo. En Windows, `scripts/test-desktop.ps1` valida además los procesos del EXE y el subsistema GUI; en Linux, `scripts/test-desktop.sh` valida el AppImage y las instancias primaria/secundaria. Los resultados deben ejecutarse y registrarse por separado.
