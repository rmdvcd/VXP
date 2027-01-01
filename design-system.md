# Sistema de diseño de VXP

> Fuente de verdad para la interfaz actual. Los catálogos canónicos son
> `mobile/shared/design/iconos.json` y `mobile/shared/design/tokens.json`; las
> secciones `VXP DESIGN TOKENS` de Web y Desktop son salidas generadas, no valores
> que deban editarse manualmente.

## 1. Alcance y precedencia

- La interfaz es una PWA SvelteKit con un EXE Windows y un frontend Tauri para
  Windows/Linux en `crates/vxp-desktop`; Android e iOS conservan VXP-M en `mobile/`.
- Las referencias visuales `a`, `b` y `c` orientan la estructura del panel, no una
  paleta independiente. La paleta y los glifos compartidos tienen precedencia sobre
  valores heredados de cada superficie.
- Las convenciones del proyecto y las solicitudes del usuario tienen precedencia
  sobre reglas generales de las skills. Se conservan las fronteras existentes de
  VXP-M, UniFFI y del servidor; no se introduce un backend móvil nuevo.
- Los tokens deben centralizarse en las variables CSS generadas. No copies colores
  sueltos en componentes nuevos; los recursos de la tarjeta promocional y el
  manifiesto también consumen los tokens generados.

## 2. Tokens de color

| Token | Modo oscuro | Modo claro | Uso |
|---|---|---|---|
| `--bg` | `#0D1513` | `#F4F6F5` | Fondo de la aplicación. |
| `--surface` | `#14201D` | `#FBFCFB` | Tarjetas, sidebar y formularios. |
| `--surface-alt` | `#233631` | `#E6ECE9` | Inputs, tablas y estados secundarios. |
| `--surface-raised` | `#1C2C28` | `#FFFFFF` | Modales y superficies elevadas. |
| `--text` | `#E6EEEC` | `#121A17` | Texto principal. |
| `--muted` | `#AEC0BA` | `#3D4C46` | Texto secundario y etiquetas. |
| `--border` | `#678079` | `#74827C` | Bordes y controles. |
| `--border-subtle` | `#2D423C` | `#C9D3CE` | Separadores y guías. |
| `--primary` | `#4DD0B4` | `#0F6E5C` | Acciones, enlaces y acento de la interfaz. |
| `--primary-strong` | `#6ADDC5` | `#0B5648` | Estado hover de acciones. |
| `--primary-soft` | `#133F36` | `#D7F0E9` | Navegación activa y fondos suaves. |
| `--on-primary` | `#08241E` | `#FBFCFB` | Texto sobre acciones primarias. |
| `--chart` / `--chart-strong` | `#4DD0B4` / `#6ADDC5` | `#0F6E5C` / `#0B5648` | Líneas, área y barras de datos con el acento canónico. |
| `--chart-grid` | `#2D423C` | `#C9D3CE` | Guías del gráfico. |
| `--focus` | `#4DD0B4` | `#0F6E5C` | Foco visible y accesibilidad. |

Los colores semánticos de error, éxito, advertencia, información y offline se
derivan de los mismos tokens móviles para ambos modos. Las barras y líneas usan
el acento y su hover; la dona usa colores categóricos distinguibles para sus
segmentos, sin reutilizar el mismo acento en varias categorías. Las tarjetas destacadas usan
`--stat-featured-bg`, `--stat-featured-text` y `--stat-featured-muted`; ya no
introducen una segunda paleta azul o una inversión especial en Desktop.

`node scripts/check-contrast.mjs` calcula los 40 pares de uso principal desde las
secciones generadas de `apps/web/src/app.css` y falla si incumplen 4.5:1 para texto
o 3:1 para componentes no textuales. El reporte generado está en
`artifacts/contrast-report.md` (ignorado por Git); el registro histórico no se
mezcla con estos valores. El color nunca es el único indicador: conserva texto,
iconos semánticos o estado accesible.

## 3. Iconos compartidos

- `mobile/shared/design/iconos.json` define los glifos semánticos en una rejilla
  `24×24`, trazo `1.8`, sin relleno. Android, iOS, Web y Desktop consumen esa misma
  geometría; el componente Web ya no mantiene un set SVG legacy independiente.
- Los nombres legacy de Web (`home`, `box`, `cart`, `chart`, `edit`, `logout`, etc.)
  se conservan como aliases en `apps/web/src/lib/iconCatalog.ts`. Un nombre
  desconocido resuelve al glifo `caja`, sin romper las acciones existentes.
- `mobile/tools/generar_superficies.py` deriva `iconCatalog.ts`, `designTokens.ts`,
  `crates/vxp-desktop/frontend/icons.js` y las dos secciones CSS marcadas.
  `mobile/tools/regenerar_movil.py` ejecuta también esta generación; con
  `--verificar` no escribe y detecta artefactos desactualizados.
- El icono maestro/launcher está documentado aparte en `packages/design/README.md`;
  no forma parte de este set de iconos de interfaz y no se modifica al cambiar los
  glifos.

## 4. Tipografía, forma y movimiento

- La familia base, la monoespaciada y las transiciones provienen de `tokens.json` y se
  exponen como `--font-sans`, `--font-mono`, `--transition` (150 ms),
  `--transition-content` (240 ms) y `--transition-screen` (320 ms).
- Las transiciones de pantalla, modales y menús usan esos tokens. Web y Desktop
  respetan `prefers-reduced-motion: reduce`; Android observa las escalas globales
  de animación e iOS lee `accessibilityReduceMotion`, desactivando el movimiento
  personalizado cuando el sistema lo solicita.
- Los títulos y números importantes usan tracking negativo leve y
  `font-variant-numeric: tabular-nums` cuando corresponde.
- Tarjetas: radio de `1rem`; controles: radio existente de `.5rem`–`.75rem`, sin
  alterar el layout para aplicar la paleta.
- Espaciado base de 4 px y grupos coherentes; no introduzcas tamaños arbitrarios en
  componentes nuevos.
- Una acción primaria clara por pantalla; las acciones secundarias deben tener menor
  peso visual. Respetar siempre `prefers-reduced-motion`.

## 5. UX y accesibilidad

Toda interfaz debe conservar:

- Estados de carga, vacío, error y éxito parcial, con mensaje humano, iconos
  semánticos y recuperación cuando corresponda.
- Etiquetas persistentes sobre los campos; placeholders solo como ejemplos.
- Foco visible, encabezados semánticos, nombres accesibles y contraste suficientes.
- Alternativas a gestos y animaciones interrumpibles; `prefers-reduced-motion`
  respetado.
- Feedback inmediato y estados de progreso/deshabilitado durante mutaciones.
- Verificación en claro/oscuro, zoom y anchos 320/390/768/1024 px, tanto en Web como
  en el frontend Desktop. La ejecución visual y la revisión manual deben registrarse
  por separado; una comprobación automática de contraste no las sustituye.

La guía operativa y los criterios `OK`/`FALLO`/`PENDIENTE` están en [`AGENTE.md`](AGENTE.md).
