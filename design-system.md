# Sistema de diseño de VXP

> Fuente de verdad para la interfaz actual. Los valores se reflejan en `apps/web/src/app.css`; este documento no reemplaza esa configuración ni autoriza un rediseño sin solicitud.

## 1. Alcance y precedencia

- La interfaz es una PWA SvelteKit con un EXE Windows que reutiliza esa compilación.
- Las referencias visuales `a`, `b` y `c` orientan el panel: `b` para el modo oscuro, `a` para tarjetas y gráficos, y `c` para el modo claro.
- Las convenciones del proyecto y las solicitudes del usuario tienen precedencia sobre reglas generales de las skills. No se reintroducen Android, iOS, UniFFI ni un backend móvil.
- Los tokens deben centralizarse en variables CSS. No copies colores sueltos en componentes nuevos.

## 2. Tokens de color

| Token | Modo oscuro | Modo claro | Uso |
|---|---|---|---|
| `--bg` | `#121212` | `#f4f5f9` | Fondo de la aplicación. |
| `--surface` | `#1e1e1e` | `#ffffff` | Tarjetas, sidebar y formularios. |
| `--surface-alt` | `#292929` | `#f0f1f5` | Inputs, tablas y estados secundarios. |
| `--surface-raised` | `#242424` | `#ffffff` | Modales y superficies elevadas. |
| `--text` | `#f5f5f5` | `#26262a` | Texto principal. |
| `--muted` | `#a3a3a3` | `#62636a` | Texto secundario y etiquetas. |
| `--border` | `#363636` | `#e4e5ea` | Bordes y separadores. |
| `--primary` | `#0189fd` | `#005fb3` | Acciones y enlaces. |
| `--primary-strong` | `#4aa8ff` | `#004b8f` | Estado hover de acciones. |
| `--primary-soft` | `#122433` | `#e8f3ff` | Navegación activa y fondos suaves. |
| `--on-primary` | `#121212` | `#ffffff` | Texto sobre acciones primarias; oscuro usa texto oscuro para AA. |
| `--chart` | `#5fb0e8` | `#08754f` | Líneas, área y barras de datos. |
| `--chart-strong` | `#0189fd` | `#075f43` | Hover y énfasis del gráfico. |
| `--chart-grid` | `#363636` | `#e7e9ee` | Guías del gráfico. |
| `--focus` | `#5fb0e8` | `#005fb3` | Foco visible y accesibilidad. |

Las tarjetas destacadas usan `--stat-featured-bg`, `--stat-featured-text` y `--stat-featured-muted`. En oscuro alternan una tarjeta clara con las superficies oscuras, como en la referencia `a`; en claro permanecen blancas, como en `c`.

Los colores semánticos de error, éxito y advertencia se definen en `app.css`. En claro, `--success` y `--warning-text` se oscurecieron a `#08754f` y `#8a5a12` para cumplir AA sobre sus fondos; `--stat-featured-muted` usa el mismo texto secundario accesible (`#62636a`).

`node scripts/check-contrast.mjs` calcula los 40 pares de uso principal desde los tokens CSS y falla si incumplen 4.5:1 para texto o 3:1 para componentes no textuales. El reporte generado está en `artifacts/contrast-report.md` (ignorado por Git); el registro histórico no se mezcla con estos valores. El color nunca es el único indicador: conserva texto, icono o estado accesible.

## 3. Tipografía, forma y movimiento

- Familia: `system-ui`, `-apple-system`, `BlinkMacSystemFont`, `Segoe UI`, sans-serif.
- Los títulos y números importantes usan tracking negativo leve y `font-variant-numeric: tabular-nums` cuando corresponde.
- Tarjetas: radio de `1rem`; controles: radio existente de `.5rem`–`.75rem`.
- Transiciones de interacción: `150ms`; respetar siempre `prefers-reduced-motion`.
- Espaciado base de 4 px y grupos coherentes; no introduzcas tamaños arbitrarios en componentes nuevos.
- Una acción primaria clara por pantalla; las acciones secundarias deben tener menor peso visual.

## 4. UX y accesibilidad

Toda interfaz debe conservar:

- Estados de carga, vacío, error y éxito parcial, con mensaje humano y recuperación cuando corresponda.
- Etiquetas persistentes sobre los campos; placeholders solo como ejemplos.
- Foco visible, encabezados semánticos, nombres accesibles y contraste suficientes.
- Alternativas a gestos y animaciones interrumpibles; `prefers-reduced-motion` respetado.
- Feedback inmediato y estados de progreso/deshabilitado durante mutaciones.
- Verificación en claro/oscuro, zoom y anchos 320/390/768/1024 px.

La guía operativa y los criterios `OK`/`FALLO`/`PENDIENTE` están en [`AGENTE.md`](AGENTE.md).
