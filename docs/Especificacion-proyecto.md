# VXP — Especificación del proyecto

> Fecha de simplificación: 2026-12-18.
> Alcance: una PWA SvelteKit con núcleo y servidor Rust, sin aplicaciones nativa s ni distribución Appetize.

## 1. Producto y objetivos

VXP gestiona productos, existencias, ventas y reportes desde una aplicación web instalable. El servidor Rust con SQLite conserva los datos autoritativos y la PWA conserva operaciones pendientes durante una falta de conexión.

Objetivos:

- Registrar y consultar productos, movimientos de stock, ventas, alertas y reportes.
- Mantener las reglas de dominio en Rust.
- Ejecutar web y backend con una configuración local sencilla.
- Conservar caché, cola offline y exportaciones cuando el servidor no está disponible.
- Evitar actualizaciones perdidas mediante revisiones optimistas.

## 2. Roles y permisos

| Rol | Permisos |
|---|---|
| `admin` | Todos los permisos comerciales y administración de usuarios mediante API. |
| `manager` | Productos, stock, ventas, reportes y exportaciones. |
| `operator` | Consultas autorizadas, stock y ventas. |
| `reader` | Solo lectura de recursos autorizados. |

La autenticación pertenece a una sesión de usuario. No existen roles de conexión `primary`/`secondary` ni tokens de dispositivo.

## 3. Superficies

| Superficie | Contenido |
|---|---|
| PWA | `apps/web`: SvelteKit estática, responsive e instalable. |
| Núcleo | `crates/vxp-core`: modelo, validaciones y sincronización de dominio. |
| Servidor | `crates/vxp-server`: Axum, API REST y SQLite. |
| Desarrollo | `scripts/dev-api.mjs`: API temporal en memoria, no persistencia de producción. |

No se incluyen aplicaciones Android, iOS o Desktop, binds UniFFI, emparejamiento QR, relay, VPS, base en la nube ni publicación en tiendas.

## 4. Reglas de negocio

- SKU y nombre obligatorios; precio, stock, reservas y cantidades válidas.
- El stock nunca puede quedar negativo.
- Las revisiones optimistas detectan actualizaciones perdidas.
- Una venta es atómica: valida todas las líneas antes de descontar existencias.
- Los reportes se calculan desde productos activos, stock y ventas del día.
- Las exportaciones CSV/JSON incluyen productos y ventas.

## 5. Offline PWA

La PWA guarda caché de datos y una cola persistente de mutaciones compatibles. Valida contra la caché, actualiza la copia local y reenvía en orden al recuperar red. Un error de red o un conflicto detiene la cola sin perder la operación. Las altas offline se remapan al ID autoritativo cuando el servidor responde. Cerrar sesión limpia caché, cola y remap.

## 6. Seguridad

- Contraseñas Argon2id y sesiones aleatorias con caducidad.
- Los roles comerciales se validan en cada operación protegida.
- `/api/users` exige administrador.
- Loopback por defecto; LAN solo con confirmación explícita y TLS o red de confianza.
- No guardar secretos, bases SQLite o datos personales en capturas/logs.

## 7. Pruebas y evidencia

| Nivel | Comando |
|---|---|
| Rust | `cargo fmt --all -- --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` |
| Contrato | `node scripts/check-api-contract.mjs` |
| Web | `npm --prefix apps/web run check`, `test:coverage`, `build` |
| E2E | `npm --prefix apps/web run test:e2e` con Chromium |
| Accesibilidad | axe cuando esté disponible + revisión manual de teclado, foco, etiquetas, contraste y temas |

Cobertura mínima web: 70 % en las métricas configuradas. No se atribuye una cobertura global ficticia.

## 8. Criterios de aceptación

- [x] La workspace Rust contiene solo `vxp-core` y `vxp-server`.
- [x] La aplicación de usuario es la PWA SvelteKit en `apps/web`.
- [x] Se eliminaron proyectos Android, iOS, Desktop y backend móvil.
- [x] Se eliminaron UniFFI, Tauri, Appetize y los workflows nativos.
- [x] Se retiró el emparejamiento de dispositivos y sus rutas de API.
- [x] Productos, stock, ventas, reportes, autenticación y offline conservan sus flujos web.
- [x] `Cargo.lock` regenerado con Cargo y metadatos del workspace verificados.
- [x] `rustfmt` y validación web local: Svelte, 12 pruebas, cobertura, build y E2E.
- [ ] `cargo check/test/clippy` local y CI de la workspace simplificada: pendiente por descarga de crates en este entorno.
- [ ] Revisión manual de accesibilidad posterior a la limpieza.

## 9. Ejecución y evidencia

Los comandos y resultados reales se documentan en `AGENTE.md`. La evidencia histórica de versiones anteriores no se presenta como validación de esta simplificación. Una fase se marca verificada solo después de ejecutar su comando y observar el resultado.
