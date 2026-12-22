# VXP — Arquitectura web y Rust

> Alcance vigente desde la simplificación de 2026-12-18: una PWA SvelteKit, un núcleo Rust y un servidor Rust con SQLite.

## 1. Decisiones

1. `apps/web` es la única aplicación de usuario. Es una PWA responsive instalable desde un navegador compatible.
2. `crates/vxp-core` contiene el dominio Rust sin dependencias de Axum o de la interfaz web.
3. `crates/vxp-server` expone la API REST y, con la feature `static-web`, sirve la PWA compilada.
4. SQLite en `vxp-server` es la única base autoritativa del servidor. La PWA no simula confirmaciones en el servidor.
5. No existen aplicaciones Android, iOS o Desktop, bindings UniFFI, emparejamiento de dispositivos ni distribución Appetize.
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
- Interfaz responsive y PWA instalable; no es una aplicación nativa.

## 4. Autenticación y permisos

| Concepto | Valores | Uso |
|---|---|---|
| Rol de usuario | `admin`, `manager`, `operator`, `reader` | Permisos comerciales. |
| Bearer | Sesión de usuario | Obligatorio para la API comercial. |
| Contraseña | Al menos 12 caracteres al crearla | Se almacena como hash Argon2id. |

`/api/users` exige un usuario `admin`. No existe emparejamiento ni credencial de dispositivo independiente de la sesión de usuario.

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

## 6. Red y seguridad

- Loopback es el valor seguro predeterminado de `VXP_LISTEN`.
- Escuchar en LAN exige `VXP_ALLOW_LAN=true`; en redes no confiables usa TLS o HTTPS seguro.
- CORS permite `Authorization` y `Content-Type` cuando la PWA estática usa otro origen.
- No hay cookies ni credenciales predeterminadas.
- No guardes secretos, bases SQLite o datos personales en capturas y logs.

## 7. Contrato y pruebas

`packages/api/openapi.json` documenta las rutas del servidor web. `node scripts/check-api-contract.mjs` comprueba coincidencia con los handlers Rust.

Los comandos de validación son `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo test --workspace`, las comprobaciones de `apps/web` y el E2E de Playwright. Los resultados deben ejecutarse y registrarse por separado.
