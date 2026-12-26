# VXP — Especificación del proyecto

> Fecha de simplificación: 2026-12-18.
> Alcance: una PWA SvelteKit con núcleo y servidor Rust, más un EXE portable de Windows que embebe la PWA; sin Android, iOS ni distribución Appetize.

## 1. Producto y objetivos

VXP gestiona productos, existencias, ventas y reportes desde una aplicación web instalable o desde su EXE portable de Windows. El servidor Rust con SQLite conserva los datos autoritativos y la PWA conserva operaciones pendientes durante una falta de conexión.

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

La autenticación pertenece a una sesión de usuario. En Desktop, `primary`/`secondary` describe la función de conexión: la primaria ejecuta API y SQLite; la secundaria se conecta a la primaria. No son roles comerciales ni tokens de dispositivo.

## 3. Superficies

| Superficie | Contenido |
|---|---|
| PWA | `apps/web`: SvelteKit estática, responsive e instalable. |
| EXE Windows | `crates/vxp-desktop`: PWA embebida, primaria con SQLite y secundaria conectada al primario; release sin consola. |
| Núcleo | `crates/vxp-core`: modelo, validaciones y sincronización de dominio. |
| Servidor | `crates/vxp-server`: Axum, API REST y SQLite. |
| Desarrollo | `scripts/dev-api.mjs`: API temporal en memoria, no persistencia de producción. |

No se incluyen aplicaciones Android o iOS, binds UniFFI, emparejamiento QR, relay, VPS, base en la nube ni publicación en tiendas.

## 4. Reglas de negocio

- SKU y nombre obligatorios; precio, stock, reservas y cantidades válidas.
- El stock nunca puede quedar negativo.
- Las revisiones optimistas detectan actualizaciones perdidas.
- Una venta es atómica: valida todas las líneas antes de descontar existencias.
- Los reportes se calculan desde productos activos, stock y ventas del día.
- Las exportaciones CSV/JSON incluyen productos y ventas.

## 5. Offline PWA

La PWA guarda caché de datos y una cola persistente de mutaciones compatibles. Valida contra la caché, actualiza la copia local y reenvía en orden al recuperar red. Un error de red o un conflicto detiene la cola sin perder la operación. Las altas offline se remapan al ID autoritativo cuando el servidor responde. Las mutaciones incluyen `Idempotency-Key` para evitar duplicados en reintentos; reutilizarla con otro método, ruta o cuerpo se rechaza. Los derivados offline se recalculan solo con datos completos. Cerrar sesión limpia caché, cola y remap.

## 6. Seguridad

- Contraseñas Argon2id y sesiones aleatorias con caducidad.
- Los roles comerciales se validan en cada operación protegida.
- `/api/users` exige administrador.
- Loopback por defecto; LAN solo con confirmación explícita y TLS o red de confianza.
- No guardar secretos, bases SQLite o datos personales en capturas/logs.

## 7. Pruebas y evidencia

| Nivel | Comando |
|---|---|
| Rust | `cargo fmt --all -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Contrato | `node scripts/check-api-contract.mjs` |
| Web | `npm --prefix apps/web run check`, `test:coverage`, `build` |
| E2E | `npm --prefix apps/web run test:e2e` con Chromium |
| Accesibilidad | axe cuando esté disponible + revisión manual de teclado, foco, etiquetas, contraste y temas |

Cobertura mínima web: 70 % en las métricas configuradas. No se atribuye una cobertura global ficticia. Las pruebas web, Rust y E2E se ejecutan directamente en el equipo; el EXE Windows requiere una ejecución aparte en el host Windows. Un asistente de IA puede revisar fallos y evidencia, pero no sustituye la ejecución del comando.

## 8. Criterios de aceptación

- [x] La workspace Rust contiene `vxp-core`, `vxp-server` y el destino Windows `vxp-desktop`.
- [x] La interfaz comercial es la PWA SvelteKit en `apps/web`, también embebida en el EXE.
- [x] Se eliminó el antiguo Desktop nativo y no se reintrodujeron Android, iOS ni backend móvil.
- [x] Tauri se limita al envoltorio Windows actual; no hay UniFFI ni Appetize.
- [x] Se retiró el emparejamiento de dispositivos y sus rutas de API.
- [x] Productos, stock, ventas, reportes, autenticación y offline conservan sus flujos web.
- [ ] `Cargo.lock` debe validarse con Cargo en el árbol actual; la regeneración y las comprobaciones del workspace están pendientes de reejecutarse.
- [ ] `rustfmt`, `cargo check/test/clippy`: pendientes de toolchain Rust en este entorno.
- [x] Validación web del working tree (`check`, pruebas, cobertura y build): ejecutada el `2026-12-18`; no sustituye la validación posterior al EXE.
- [ ] EXE portable actual compilado en Windows, ejecutado con primaria y secundaria, y smoke test de datos compartidos: pendiente de un host Windows y de reejecutarlo para el árbol actual.
- [ ] Revisión manual de accesibilidad posterior a la limpieza y a la revisión visual del árbol actual.

Las casillas anteriores describen la validación del árbol actual, no la evidencia histórica. `AGENTE.md` conserva resultados de PC del `2026-12-25` para Rust y EXE, pero esos resultados no marcan estas casillas como verificadas. Su fila de E2E queda pendiente de reproducibilidad porque citaba `review-modules.spec.ts`, archivo inexistente en `apps/web/tests`. En el entorno actual no hay Rust/Cargo ni Windows/PowerShell; la ejecución web sí está registrada en `AGENTE.md`, mientras Playwright no puede iniciar porque falta Chromium.

## 9. Ejecución y evidencia

Los comandos y resultados reales se documentan en `AGENTE.md`. La evidencia histórica de versiones anteriores no se presenta como validación del EXE actual. Una fase se marca verificada solo después de ejecutar su comando y observar el resultado.

La validación de esta iteración se registra con los resultados de los comandos. Los runs y artefactos históricos pertenecen a versiones anteriores y no se atribuyen a los cambios actuales.
