# Capturas y evidencia de VXP

Este directorio se reserva para la ejecución descrita en [`../AGENTE.md`](../AGENTE.md).

## Índice

Capturas reales generadas el 2026-12-18 y 2026-12-19 en el entorno del agente. La ejecución web y de escritorio no reportó errores de página (`pageErrors=[]`); esto no equivale a una auditoría completa de pruebas o accesibilidad.

### Web (`capturas/web/`)

| Archivo | Descripción |
|---|---|
| [01-acceso.png](web/01-acceso.png) | Acceso/configuración inicial de la demo. |
| [02-resumen.png](web/02-resumen.png) | Resumen desktop, 1280 × 800. |
| [03-productos.png](web/03-productos.png) | Catálogo y existencias. |
| [04-ventas.png](web/04-ventas.png) | Formulario de venta. |
| [05-reportes.png](web/05-reportes.png) | Reportes e indicadores. |
| [06-promocion.png](web/06-promocion.png) | Sitio promocional web. |
| [07-movil-claro.png](web/07-movil-claro.png) | Resumen móvil, 390 × 844, tema claro. |
| [08-movil-oscuro.png](web/08-movil-oscuro.png) | Resumen móvil, 390 × 844, tema oscuro. |
| [20261217-234600_resumen-claro.png](web/20261217-234600_resumen-claro.png) | Resumen claro generado en la captura real del flujo de pruebas. |
| [20261217-234600_productos.png](web/20261217-234600_productos.png) | Catálogo con producto de prueba, existencias y acciones. |
| [20261217-234600_ventas.png](web/20261217-234600_ventas.png) | Formulario de venta con producto seleccionado. |
| [20261217-234600_reportes.png](web/20261217-234600_reportes.png) | Reportes con producto en stock bajo. |
| [20261217-234600_ajustes-oscuro.png](web/20261217-234600_ajustes-oscuro.png) | Ajustes en tema oscuro. |
| [20261217-234600_resumen-oscuro.png](web/20261217-234600_resumen-oscuro.png) | Resumen en tema oscuro. |
| [20261217-234600_movil-claro.png](web/20261217-234600_movil-claro.png) | Resumen móvil claro. |
| [20261217-234600_movil-oscuro.png](web/20261217-234600_movil-oscuro.png) | Resumen móvil oscuro. |
| [20261217-234600_promo.png](web/20261217-234600_promo.png) | Sitio promocional. |

### Android (`capturas/android/`)

| Archivo | Descripción |
|---|---|
| [20261217-051500_inicio.png](android/20261217-051500_inicio.png) | Pantalla inicial de la app Android instalada (scaffold de conexión/listado). |
| [20261218-183119_lan-conectado.png](android/20261218-183119_lan-conectado.png) | App conectada por LAN a `http://10.154.59.76:8787`; muestra dos productos. Token oculto. |
| [20261218-191919_uso.gif](android/20261218-191919_uso.gif) | GIF real de la app Android: pulsación de «Conectar y cargar productos» y listado. Token oculto en todos los frames. |

### Desktop (`capturas/desktop/`)

| Archivo | Descripción |
|---|---|
| [20261217-051800_inicio.png](desktop/20261217-051800_inicio.png) | Ventana inicial del desktop Tauri. |
| [20261218-190744_resumen-inicial-oscuro.png](desktop/20261218-190744_resumen-inicial-oscuro.png) | Resumen inicial en la ventana Tauri, tema oscuro. |
| [20261218-190744_productos.png](desktop/20261218-190744_productos.png) | Productos tras crear, editar y ajustar stock. |
| [20261218-190744_ventas.png](desktop/20261218-190744_ventas.png) | Ventas recientes tras registrar una venta. |
| [20261218-190744_reportes.png](desktop/20261218-190744_reportes.png) | Reportes con stock bajo y botones de exportación. |
| [20261218-190744_resumen-oscuro.png](desktop/20261218-190744_resumen-oscuro.png) | Resumen en tema oscuro. |
| [20261218-190744_ajustes-oscuro.png](desktop/20261218-190744_ajustes-oscuro.png) | Ajustes con QR de emparejamiento en tema oscuro. |
| [20261218-190744_resumen-final.png](desktop/20261218-190744_resumen-final.png) | Resumen final en la ventana Tauri, tema claro. |
| [20261218-190744_ventana-tauri.png](desktop/20261218-190744_ventana-tauri.png) | Captura real de la ventana Tauri con barra de título (PrintWindow). |
| [20261218-190744_uso.gif](desktop/20261218-190744_uso.gif) | GIF real de uso de la ventana Tauri: navegación y cambio de tema (52 frames). |

## Registros y pruebas (`capturas/registros/`)

| Archivo | Descripción |
|---|---|
| [20261218-versiones.txt](registros/20261218-versiones.txt) | Versiones de herramientas instaladas. |
| [20261218-web-check.txt](registros/20261218-web-check.txt) | Resultado de `svelte-check`. |
| [20261218-web-coverage.txt](registros/20261218-web-coverage.txt) | Resultado de Vitest y cobertura. |
| [20261218-web-build.txt](registros/20261218-web-build.txt) | Build web. |
| [20261218-api-contract.txt](registros/20261218-api-contract.txt) | Contrato de API (23 rutas Rust y 23 paths OpenAPI). |
| [20261218-web-e2e.txt](registros/20261218-web-e2e.txt) | Resultado del E2E crítico. |
| [20261218-cargo-check.txt](registros/20261218-cargo-check.txt) | `cargo check --workspace` inicial. |
| [20261218-cargo-test.txt](registros/20261218-cargo-test.txt) | `cargo test --workspace` inicial. |
| [20261218-tauri-build.txt](registros/20261218-tauri-build.txt) | Build de Tauri y bundles MSI/NSIS inicial. |
| [20261218-gradle-assemble.txt](registros/20261218-gradle-assemble.txt) | Build del APK Android. |
| [20261218-adb-install.txt](registros/20261218-adb-install.txt) | Instalación del APK en el dispositivo. |
| [20261218-build-mobile-rust.txt](registros/20261218-build-mobile-rust.txt) | Generación de bindings UniFFI. |
| [20261217-docker-ps.txt](registros/20261217-docker-ps.txt) | Contenedores Docker de la demo. |
| [20261217-docker-logs.txt](registros/20261217-docker-logs.txt) | Logs de los contenedores de la demo. |
| [20261219-cargo-check-final.txt](registros/20261219-cargo-check-final.txt) | `cargo check --workspace` final. |
| [20261219-cargo-test-final.txt](registros/20261219-cargo-test-final.txt) | `cargo test --workspace` final (18 pruebas, incluida la regresión de autenticación). |
| [20261219-tauri-build-final.txt](registros/20261219-tauri-build-final.txt) | Build final de Tauri sin puerto de depuración. |
| [20261219-desktop-flow-result.json](registros/20261219-desktop-flow-result.json) | Resultado del flujo real en la ventana Tauri. |
| [20261219-capture-desktop-cdp-resume.txt](registros/20261219-capture-desktop-cdp-resume.txt) | Log del flujo de escritorio por CDP. |
| [20261219-record-desktop-gif.txt](registros/20261219-record-desktop-gif.txt) | Log de la grabación del GIF de escritorio. |
| [20261219-gif-desktop-result.json](registros/20261219-gif-desktop-result.json) | Metadatos de los frames del GIF de escritorio. |
| [20261219-android-lan.txt](registros/20261219-android-lan.txt) | Evidencia de la conexión Android por LAN (sin token). |
| [20261219-wcag-axe.json](registros/20261219-wcag-axe.json) | Auditoría WCAG 2.2 AA con axe-core: 0 violaciones en 16 vistas/temas/tamaños. |

## Pendientes

- iOS mediante GitHub Actions y Appetize: no hay proyecto Xcode generado, bindings UniFFI ni bibliotecas nativas; además no hay un workflow de GitHub Actions configurado.
- Appetize: no está disponible como conector en esta sesión; no se simulará una ejecución.
- Accesibilidad: auditoría WCAG 2.2 AA automatizada completada con 0 violaciones en 16 vistas/temas/tamaños (`capturas/registros/20261219-wcag-axe.json`). Puede quedar una revisión manual adicional si se desea.
- Visual: corregida la separación entre nombre y SKU y el solapamiento de tarjetas causado por daisyUI `.stack` en la web; los bundles Tauri se recompilaron con la corrección.
- La app Android es un scaffold de conexión/listado; no implementa CRUD, ventas, QR ni sincronización completa.

## Convenciones

No guardes contraseñas, tokens, bases de datos ni datos personales. Los archivos temporales y en bruto quedan en `.tmp/`, que está ignorado; solo se conservan los artefactos finales necesarios y optimizados.
