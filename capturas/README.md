# Capturas y evidencia de VXP

Este directorio se reserva para la ejecución descrita en [`../AGENTE.md`](../AGENTE.md).

## Índice

Capturas reales generadas el 2026-12-18 en el entorno del agente. La ejecución web no reportó errores de página (`pageErrors=[]`); esto no equivale a una auditoría completa de pruebas o accesibilidad.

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

### Desktop (`capturas/desktop/`)

| Archivo | Descripción |
|---|---|
| [20261217-051800_inicio.png](desktop/20261217-051800_inicio.png) | Ventana inicial del desktop Tauri. |

## Pendientes

- iOS mediante GitHub Actions y Appetize: no hay proyecto Xcode generado, bindings UniFFI ni bibliotecas nativas; además no hay un workflow de GitHub Actions configurado.
- Appetize: no está disponible como conector en esta sesión; no se simulará una ejecución.
- Capturas Android/desktop completas: el flujo interactivo en la ventana Tauri no se completó con automatización; el flujo web sí se validó por capturas reales.
- Conexión LAN de Android: requiere `VXP_LISTEN=0.0.0.0:8787` y `VXP_ALLOW_LAN=true`, y necesita confirmación de exposición en red.

## Convenciones

No guardes contraseñas, tokens, bases de datos ni datos personales. Los archivos temporales y en bruto quedan en `.tmp/`, que está ignorado; solo se conservan los artefactos finales necesarios y optimizados.
