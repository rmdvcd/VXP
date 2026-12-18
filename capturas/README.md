# Capturas y evidencia de VXP

Este directorio se reserva para la ejecución descrita en [`../AGENTE.md`](../AGENTE.md).

## Índice

Capturas reales generadas el 2026-12-18 desde SvelteKit y la API de demostración en el entorno del agente. Son capturas de **web**, no de iOS, Android o desktop. La ejecución de captura no reportó errores de página (`pageErrors=[]`); esto no equivale a una auditoría completa de pruebas o accesibilidad.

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

**Observación visual pendiente:** en la tarjeta de inventario el nombre del producto y el SKU aparecen demasiado juntos en algunas capturas. Revisar la separación antes de dar por terminada la revisión visual. No se afirma cumplimiento WCAG 2.2 AA solo por estas capturas.

## Pendientes

- Capturas iOS: no hay proyecto Xcode generado, bindings UniFFI ni bibliotecas nativas; además no hay un workflow de GitHub Actions configurado.
- Appetize: no está disponible como conector en esta sesión; no se simulará una ejecución.
- Capturas Android/desktop: requieren las toolchains y runtimes nativos correspondientes.

## Convenciones

No guardes contraseñas, tokens, bases de datos ni datos personales. Los archivos temporales y en bruto quedan en `.tmp/`, que está ignorado; solo se conservan los artefactos finales necesarios y optimizados.
