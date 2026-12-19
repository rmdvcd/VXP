# Capturas y evidencia de VXP

Este directorio se reserva para la ejecución descrita en [`../AGENTE.md`](../AGENTE.md).

## Índice

**Evidencia histórica de la base (PR #5), no del refactor actual.** Capturas reales generadas el 2026-12-18 y 2026-12-19 en el entorno del agente. La ejecución web y de escritorio registrada no reportó errores de página (`pageErrors=[]`). Las ocho capturas web numéricas se regeneraron el 2026-12-19 con `fullPage: true`; las demás imágenes conservan su evidencia original. Las capturas Desktop muestran el POS que esta rama retira y no representan la nueva ventana de conexiones. Esto no equivale a una certificación de accesibilidad o evidencia de tests iOS.

### Web (`capturas/web/`)

| Archivo | Descripción | Dimensión real |
|---|---|---:|
| [01-acceso.png](web/01-acceso.png) | Acceso/configuración inicial de la demo. | 1280 × 800 |
| [02-resumen.png](web/02-resumen.png) | Resumen desktop con identificadores completos y valor de inventario. | 1280 × 829 |
| [03-productos.png](web/03-productos.png) | Catálogo, existencias y buscador. | 1280 × 800 |
| [04-ventas.png](web/04-ventas.png) | Formulario de venta y tres ventas en el historial. | 1280 × 800 |
| [05-reportes.png](web/05-reportes.png) | Reportes, indicadores y gráfica sin solapamiento de textos. | 1280 × 822 |
| [06-promocion.png](web/06-promocion.png) | Sitio promocional con estado nativo distinguido: desktop/Android con evidencia; iOS pendiente. | 1280 × 3029 |
| [07-movil-claro.png](web/07-movil-claro.png) | Resumen móvil, tema claro. | 390 × 1625 |
| [08-movil-oscuro.png](web/08-movil-oscuro.png) | Resumen móvil, tema oscuro. | 390 × 1625 |
| [20261217-234600_resumen-claro.png](web/20261217-234600_resumen-claro.png) | Resumen claro generado en la captura real del flujo de pruebas. | 1280 × 800 |
| [20261217-234600_productos.png](web/20261217-234600_productos.png) | Catálogo con producto de prueba, existencias y acciones. | 1280 × 800 |
| [20261217-234600_ventas.png](web/20261217-234600_ventas.png) | Formulario de venta con producto seleccionado. | 1280 × 800 |
| [20261217-234600_reportes.png](web/20261217-234600_reportes.png) | Reportes con producto en stock bajo. | 1280 × 800 |
| [20261217-234600_ajustes-oscuro.png](web/20261217-234600_ajustes-oscuro.png) | Ajustes en tema oscuro. | 1280 × 800 |
| [20261217-234600_resumen-oscuro.png](web/20261217-234600_resumen-oscuro.png) | Resumen en tema oscuro. | 1280 × 800 |
| [20261217-234600_movil-claro.png](web/20261217-234600_movil-claro.png) | Resumen móvil claro. | 780 × 1688 |
| [20261217-234600_movil-oscuro.png](web/20261217-234600_movil-oscuro.png) | Resumen móvil oscuro. | 780 × 1688 |
| [20261217-234600_promo.png](web/20261217-234600_promo.png) | Sitio promocional. | 1280 × 800 |
| [20261219-resumen-stock-bajo.png](web/20261219-resumen-stock-bajo.png) | Resumen con stock bajo y nombre/SKU separados. | 1280 × 800 |

**Viewport de referencia de las capturas numéricas regeneradas:** desktop 1280 × 800 y móvil 390 × 844. Las imágenes se capturaron con `fullPage: true`, por eso su altura puede superar el viewport.

**Correcciones verificadas visualmente:** identificadores de venta completos, SKU separado del nombre, tarjetas sin superposición, gráfica sin textos pegados, buscador legible y marca vectorial actualizada. No se afirma cumplimiento WCAG 2.2 AA solo por estas capturas.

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
| [20261219-e2e-auth-race.txt](registros/20261219-e2e-auth-race.txt) | Fallo inicial E2E por carrera de autenticación, corrección y ejecución final 1/1; registro sanitizado. |

## Pendientes del refactor actual

- **Rust/Tauri:** se instaló un Cargo temporal fuera del repo, pero crates.io falló con `SSL unexpected eof`; no se regeneró el lock ni se ejecutó `cargo check/test`, y Desktop no se compiló.
- **Android:** no hay JDK/Android SDK/ADB disponible; no se compiló ni instaló el APK nuevo, ni se ejecutó el scanner QR o el backend primario.
- **iOS:** no hay Xcode/simulador/dispositivo; no se ejecutó XCTest ni se compiló el `.app`. Se añadieron workflows, pero su configuración no es evidencia de éxito.
- **Appetize:** el conector no está disponible y no se realizó ninguna subida; el workflow manual está documentado para ambas plataformas.
- **Accesibilidad:** la auditoría histórica de 0 violaciones en 16 vistas/temas/tamaños (`capturas/registros/20261219-wcag-axe.json`) no certifica la nueva interfaz. Queda revisión manual y automatizada del Desktop/nativo.
- **Capturas:** no se generaron capturas nuevas. Las imágenes históricas de Desktop muestran el POS retirado y deben etiquetarse como tal.

## Convenciones

No guardes contraseñas, tokens, bases de datos ni datos personales. Los archivos temporales y en bruto quedan en `.tmp/`, que está ignorado; solo se conservan los artefactos finales necesarios y optimizados.

Se conservan los nombres numéricos existentes para mantener estables los enlaces del índice. Las nuevas capturas deben usar fecha y descripción o documentarse como excepción en este archivo.
