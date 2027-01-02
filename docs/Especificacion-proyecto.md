# VXP — Especificación del proyecto

> Fecha de simplificación: 2026-12-18.
> Alcance: una PWA comercial SvelteKit con núcleo y servidor Rust, un Desktop portable para Windows y Linux con icono tray y la extensión móvil VXP-M para Android/iOS en `mobile/`; sin distribución Appetize.

## 1. Producto y objetivos

VXP gestiona productos, existencias, ventas y reportes desde su PWA instalable. Desktop para Windows y Linux es únicamente el launcher del servidor del sistema; su ventana nativa administra conexiones y la PWA principal se abre en el navegador del sistema. Las PWA y las apps móviles se conectan a ese servidor y conservan sus API comerciales. El servidor Rust con SQLite conserva los datos autoritativos y la PWA conserva operaciones pendientes durante una falta de conexión.

Objetivos:

- Registrar y consultar productos, movimientos de stock, ventas, alertas y reportes.
- Mantener las reglas de dominio en Rust.
- Ejecutar web y backend con una configuración local sencilla.
- Conservar caché, cola offline y exportaciones cuando el servidor no está disponible.
- Evitar actualizaciones perdidas mediante revisiones optimistas.
- Ofrecer VXP-M como extensión móvil aislada, sin afirmar equivalencia completa con `vxp-core` mientras falten las migraciones de dominio y datos.

## 2. Roles y permisos

| Rol | Permisos |
|---|---|
| `admin` | Cuenta técnica del desarrollador; capacidades técnicas y gestión de cuentas Admin. |
| `jefe` | Dueño del negocio; administra empleados y operaciones comerciales dentro de sus sucursales. |
| `supervisor`, `economico`, `contador`, `auditor`, `almacenero`, `vendedor` | Capacidades comerciales según la matriz de roles. |
| `manager`, `operator`, `reader` | Roles legacy conservados para sesiones y respaldos existentes. |

La autenticación pertenece a una sesión de usuario. La base nueva crea `admin/910409` y el primer uso crea una cuenta Jefe separada; Admin no se convierte en Jefe. En Desktop, `primary`/`secondary` describe la función de conexión: la primaria ejecuta API y SQLite; la secundaria se conecta a la primaria. No son roles comerciales ni tokens de dispositivo. Las capacidades y los permisos legacy se aplican por el servidor a la PWA y los clientes móviles; el launcher conserva su permiso local para gestionar servidores, sin una superficie comercial Desktop que exija permisos distintos ni que excluya auditoría o respaldos de las APIs.

## 3. Superficies

| Superficie | Contenido |
|---|---|
| PWA | `apps/web`: SvelteKit estática, responsive e instalable. |
| Desktop Windows/Linux | `crates/vxp-desktop`: launcher del servidor con una sola WebView local, primaria con SQLite, secundaria conectada al primario, PWA externa en el navegador y icono tray; EXE sin consola en Windows y AppImage en Linux. |
| Núcleo | `crates/vxp-core`: modelo, validaciones y sincronización de dominio. |
| Servidor | `crates/vxp-server`: Axum, API REST y SQLite. |
| VXP-M | `mobile/android`, `mobile/ios` y `mobile/rust`: Android/iOS, UniFFI y recursos generados. |
| Desarrollo | `scripts/dev-api.mjs`: API temporal en memoria, no persistencia de producción. |

VXP-M no importa Web-Desktop, Tauri, CLI ni el puente PWA/WASM de la fuente. El servicio relay no se incorporó y el transporte relay heredado está deshabilitado; solo se permiten Wi-Fi/LAN y hotspot. No se publican APK/IPA ni se incluyen VPS, base en la nube o publicación en tiendas. El FFI móvil conserva su fachada heredada; `Principal` y `Secundaria` son roles de dispositivo que derivan de `Jefe` y `Manager`, respectivamente, no la cuenta técnica Admin del servidor. `Principal` no recibe el umbrella `administration`: sus operaciones de administración local se autorizan por el rol y un override vacío sigue revocando el acceso operativo. Una Secundaria con overrides conserva únicamente el alcance de `local_asignado`; `administration` no le concede administración del dispositivo, una sesión Admin, el autoascenso a `Principal` ni la configuración global de sincronización. La re-vinculación local no permite a una Secundaria cambiar de rol o de local; esas operaciones pertenecen al Principal. Los permisos, capacidades y defaults comparten el contrato de `vxp-contracts`, pero la delegación granular nativa y la equivalencia completa de modelos y datos siguen pendientes de validación nativa.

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
- `/api/users` y `PUT /api/users/{id}` exigen `users_manage`; sólo la cuenta técnica Admin puede crear o modificar otras cuentas Admin.
- Desktop no aplica una allowlist administrativa al router: la primaria sirve el servidor completo y la secundaria proxifica API, PWA y assets sin crear SQLite local. Los permisos se validan en cada API según el usuario autenticado.
- Loopback por defecto; LAN solo con confirmación explícita y TLS o red de confianza.
- No guardar secretos, bases SQLite o datos personales en capturas/logs.

## 7. Pruebas y evidencia

| Nivel | Comando |
|---|---|
| Rust | `cargo fmt -p vxp-server -p vxp-desktop -- --check`, `cargo check --workspace --locked`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| VXP-M | `cd mobile && python3 tools/regenerar_movil.py --verificar && python3 -m unittest discover -s tools -p 'test_*.py'`; Rust/Gradle/Swift pendientes de CI |
| Contrato | `node scripts/check-api-contract.mjs` |
| Web | `npm --prefix apps/web run check`, `test:coverage`, `build` |
| E2E | `npm --prefix apps/web run test:e2e` con Chromium |
| Accesibilidad | axe cuando esté disponible + revisión manual de teclado, foco, etiquetas, contraste y temas |

Cobertura mínima web: 70 % en las métricas configuradas. Las pruebas web, Rust y E2E se ejecutan directamente en el equipo; el EXE requiere una ejecución aparte en Windows y el AppImage una ejecución aparte en Linux. Un asistente de IA puede revisar fallos y evidencia, pero no sustituye la ejecución del comando.

## 8. Criterios de aceptación

- [x] La workspace Rust contiene `vxp-core`, `vxp-server` y el destino multiplataforma `vxp-desktop`.
- [x] La interfaz comercial es la PWA SvelteKit en `apps/web`; Desktop conserva el launcher del servidor y abre la PWA principal en el navegador del sistema.
- [x] La base web y el envoltorio Desktop se conservan; VXP-M se incorporó como extensión móvil separada.
- [x] Tauri admite los envoltorios Desktop de Windows y Linux; VXP-M usa UniFFI aislado en `mobile/` y no Appetize.
- [x] Las rutas de emparejamiento web se retiraron; el flujo QR heredado de VXP-M queda aislado y pendiente de validación nativa.
- [x] Productos, stock, ventas, reportes, autenticación y offline conservan sus flujos web.
- [x] `Cargo.lock` actualizado y validado con Cargo (`--locked`) en el árbol de trabajo del `2026-12-31` y revalidado el `2027-01-01` en HEAD `8e74faf`.
- [x] `rustfmt`, `cargo check/test/clippy`: ejecutados el `2026-12-31` y revalidados el `2027-01-01` en Windows con Rust `1.100.1`; 88/88 pruebas, Clippy con `-D warnings` OK y advertencia `missing_docs` solo en la dependencia de ruta móvil `vxpm-core`.
- [x] Validación web (`check`, 149/149 pruebas con cobertura, build, contrato OpenAPI 53/53, contraste 40 pares y E2E Playwright) ejecutada el `2026-12-31` y revalidada el `2027-01-01`.
- [x] Servidor Rust/SQLite ejecutado en Windows con base temporal, seed demo de dos años (`applied=True`, 14 productos, 1648 ventas), PWA mismo origen y 5 proxies Node demo contra la API autenticada; no sustituye la validación del EXE.
- [x] EXE portable release actual compilado en Windows y ejecutado con una primaria y cinco secundarias (`artifacts/desktop-smoke.json`); smoke de autenticación compartida, producto compartido, PWA, ausencia de SQLite local y venta idempotente sin duplicar stock. El icono y la bandeja requieren revisión manual.
- [ ] AppImage actual compilado en Linux y smoke test de primaria/secundaria: pendiente de ejecutar en un host con Rust y dependencias GUI.
- [ ] Icono tray, menú **Abrir PWA en el navegador, Abrir launcher y Salir** y cierre a tray verificados visualmente en Windows y Linux: pendientes de validación nativa.
- [ ] Revisión manual de accesibilidad posterior a la limpieza y a la revisión visual del árbol actual.
- [x] Contrato de permisos y defaults de rol compartido entre `vxpm-core` y `crates/vxp-core`, conservando la frontera UniFFI.
- [ ] Equivalencia verificada de todos los modelos y datos entre el FFI de VXP-M y `crates/vxp-core`, con migraciones y contratos documentados.
- [ ] Compilación y pruebas Rust, Gradle/Kotlin y Swift/Xcode ejecutadas en CI o hosts nativos. El `2027-01-01` el `cargo check/test` del workspace `mobile/` falló por `MAGIC_RESPALDO` (4 bytes en un tipo de 9), fixtures golden ausentes y enlazado Windows de OpenSSL; Android quedó pendiente por falta de SDK/NDK/JDK 17/emulador y Gradle sin caché.
- [ ] Migración validada de respaldos a `.vxpm`, conservando copias de seguridad y verificación de integridad.

Las casillas anteriores describen la validación ejecutada el `2027-01-01` sobre `main` en HEAD `8e74faff599c26b5fa1389d326b793d8ba81eedf` (árbol limpio): PWA, API demo Node + Vite, servidor Rust/SQLite, 5 proxies Node demo y EXE Desktop con una primaria y cinco secundarias se compilaron y ejecutaron con resultado `OK`; el workspace Rust móvil falló y Android no pudo compilarse, instalarse ni ejecutarse. La evidencia del `2026-12-31` (HEAD `c603931d6733932c24586642b70923403e88f5ef` con cambios sin confirmar) se conserva como histórica. El detalle de entorno, comandos y salidas saneadas está en `AGENTE.md`. AppImage, icono/bandeja, revisión manual de accesibilidad, compilaciones nativas Android/iOS y migración a `.vxpm` siguen pendientes de validación nativa.

## 9. Ejecución y evidencia

Los comandos y resultados reales se documentan en `AGENTE.md`. La evidencia histórica de versiones anteriores no se presenta como validación del Desktop actual. Una fase se marca verificada solo después de ejecutar su comando y observar el resultado.

La validación de esta iteración se registra con los resultados de los comandos. Los runs y artefactos históricos pertenecen a versiones anteriores y no se atribuyen a los cambios actuales.
