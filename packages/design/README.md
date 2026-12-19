# Identidad visual de VXP

## Icono maestro

- Fuente vectorial: [`vxp-icon.svg`](./vxp-icon.svg).
- Vista previa PNG: [`vxp-icon.png`](./vxp-icon.png) (512 × 512 px).
- Concepto: un **nodo hexagonal central conectado a tres nodos externos**, con trazos angulares tipo circuito. Representa el sistema local de VXP y su sincronización LAN entre desktop, web y móvil. Es un símbolo abstracto, simplista y futurista, sin letras ni tipografía externa.

## Paleta

| Color | Valor | Uso |
|---|---|---|
| Azul petróleo | `#0D5078` | Fondo principal. |
| Azul profundo | `#093E60` | Plano diagonal y relleno del nodo central. |
| Blanco | `#FFFFFF` | Contorno hexagonal, diamante central y centros de los nodos. |
| Cian | `#71B7E6` | Conexiones, hexágono interior y nodos externos. |

## Regla de reutilización

Usar el mismo SVG como fuente para web, desktop, Android e iOS. No cambiar la geometría ni añadir letras, gradientes, sombras o elementos decorativos al icono. Generar los tamaños y máscaras específicos de cada plataforma a partir de este archivo, sin alterar el diseño maestro.

El favicon y la marca visible de la web usan esta versión. Las exportaciones específicas de iconos adaptativos de Android, App Icon de iOS y paquetes de Tauri quedan como tareas de integración nativa cuando esos proyectos estén listos para compilar.
