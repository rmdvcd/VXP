# Identidad visual de VXP

## Icono maestro

- Fuente importada: la ilustración de teléfono e inventario de MIPVentaX, en
  `mobile/android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png` (ruta heredada
  `android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png` del commit
  `bdb04806689961e63b175bf76d75bcfcdd176cbe`).
- PNG maestro: [`vxp-icon.png`](./vxp-icon.png) (512 × 512 px), derivado de esa
  imagen sin cambiar su geometría.
- [`vxp-icon.svg`](./vxp-icon.svg) es un contenedor SVG autocontenido que incrusta
  los píxeles originales. No es una vectorización: se conserva la ilustración
  rasterizada y el favicon no depende de archivos externos.

La ilustración representa un teléfono junto a cajas de inventario. La paleta de
la interfaz no se modifica con este cambio de icono.

## Derivados por superficie

| Superficie | Recursos | Tratamiento |
|---|---|---|
| Web y PWA | `apps/web/static/favicon.svg`, `icon-192.png`, `icon-512.png` | `favicon.svg` y `icon-192.png` reutilizan los bytes de Android `mipmap-xxxhdpi/ic_launcher.png`; `icon-512.png` reutiliza el máster derivado de esa misma ilustración. La transparencia original se conserva. |
| PWA maskable | `apps/web/static/icon-maskable-192.png`, `icon-maskable-512.png` | Fondo blanco opaco y arte reducido al 80 % para la zona segura. |
| Apple Web | `apps/web/static/apple-touch-icon.png` (180 × 180) | Fondo blanco opaco. |
| Desktop | `crates/vxp-desktop/icons/icon.png` (512 × 512) e `icon.ico` | `icon.png` es byte-idéntico al máster Web; el ICO conserva las densidades 16, 24, 32, 48, 64 y 256 px de la misma ilustración. |
| VXP-M Android | `mobile/android/app/src/main/res/mipmap-*` | Conserva las densidades, el launcher redondo y el monocromo del set importado. |
| VXP-M iOS | `mobile/ios/App/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png` | Misma ilustración, 1024 × 1024 y fondo blanco opaco. |

## Regla de reutilización

No cambiar la geometría ni añadir letras, gradientes, sombras o elementos
decorativos al icono. Generar cada tamaño o máscara desde la fuente importada,
sin reutilizar el antiguo símbolo hexagonal de red. El favicon y la marca visible
de la web usan esta versión.

## Iconos de interfaz

El set semántico de acciones y estados no es el icono maestro: su fuente canónica es
`mobile/shared/design/iconos.json`. Web, Desktop, Android y iOS lo regeneran desde
ese catálogo con `mobile/tools/regenerar_movil.py`; no se deben copiar geometrías
legacy en cada superficie.
