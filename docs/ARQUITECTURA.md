# VXP — Arquitectura web y Rust

> Alcance vigente: una PWA SvelteKit, un núcleo y servidor Rust, y un EXE portable de Windows que embebe la PWA actual.

## 1. Decisiones

1. `apps/web` es la interfaz comercial. Es una PWA responsive instalable desde un navegador compatible y se embebe también en el EXE de Windows.
2. `crates/vxp-core` contiene el dominio Rust sin dependencias de Axum o de la interfaz web.
3. `crates/vxp-server` expone la API REST y, con la feature `static-web`, sirve la PWA compilada.
4. SQLite en `vxp-server` es la única base autoritativa. La instancia primaria de Desktop reutiliza ese servidor; la secundaria no crea una base independiente.
5. `crates/vxp-desktop` es un envoltorio Tauri de Windows para la PWA actual. No restaura el antiguo panel nativo ni las aplicaciones Android/iOS.
6. No hay relay, VPS, base de datos en la nube ni sincronización obligatoria por Internet.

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
- Serving de `apps/web/build` cuando se activa `static-web`.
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

`/api/users` exige un usuario `admin`. `primary`/`secondary` describe la función de conexión del EXE, no un rol comercial ni una credencial de dispositivo independiente de la sesión de usuario. No existe emparejamiento QR.

## 5. Offline PWA

- La caché guarda respuestas recibidas; no inventa productos ni stock.
- Las mutaciones compatibles se validan contra la caché antes de encolarse.
- Una venta offline actualiza la copia local y crea una operación propia.
- Al recuperar conexión, `syncPendingOperations()` reenvía en orden.
- Red o conflicto de revisión dejan la operación en la cola sin sobrescribir el servidor.
- Una alta offline recibe su ID autoritativo y las operaciones posteriores usan la correspondencia local→servidor.
- La caché permite consultas y exportaciones offline; una lectura en línea la actualiza.
- Al cerrar sesión se limpian caché, cola y correspondencias de IDs.
- Una operación offline no se presenta como confirmada hasta recibir respuesta del servidor.
- Las mutaciones usan `Idempotency-Key`; un reintento idéntico reutiliza el recibo y una clave reutilizada con otro método, ruta o cuerpo recibe `409`.
- Los recibos legacy sin huella de solicitud se rechazan con `409` para no repetir efectos sin poder comprobar el cuerpo original.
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

Los comandos de validación son `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, las comprobaciones de `apps/web` y el E2E de Playwright. En Docker Desktop, los servicios `test-web`, `test-rust` y `test-e2e` del perfil `test` reproducen esas comprobaciones en contenedores Linux. En Windows, `scripts/test-desktop.ps1` valida además los dos procesos del EXE y el subsistema GUI; no se valida dentro de esos contenedores. Los resultados deben ejecutarse y registrarse por separado.
