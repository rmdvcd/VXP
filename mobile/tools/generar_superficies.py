#!/usr/bin/env python3
"""Genera glifos semánticos y tokens compartidos para Web/PWA y Desktop.

Las fuentes canónicas son `mobile/shared/design/iconos.json` y
`mobile/shared/design/tokens.json`. El icono maestro de aplicación/launcher se
documenta aparte en `packages/design/README.md`: estos glifos no lo sustituyen.
Los archivos generated no se editan a mano: este script deriva el componente
Svelte, los glifos del launcher de Desktop y las secciones CSS marcadas con
`VXP DESIGN TOKENS`.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from generar_iconos import validar_catalogo
from generar_tokens import validar_contraste

RAIZ = Path(__file__).resolve().parents[2]
ORIGEN_ICONOS = RAIZ / "mobile" / "shared" / "design" / "iconos.json"
ORIGEN_TOKENS = RAIZ / "mobile" / "shared" / "design" / "tokens.json"
MARCADOR_INICIO = "/* VXP DESIGN TOKENS:START */"
MARCADOR_FIN = "/* VXP DESIGN TOKENS:END */"

# Compatibilidad con los nombres que ya usan las rutas y pruebas de Web. Los
# alias no contienen geometría: siempre resuelven a un icono del catálogo.
ALIAS_LEGACY = {
    "dashboard": "inicio",
    "box": "caja",
    "cart": "venta",
    "chart": "grafico",
    "users": "empleados",
    "truck": "inventario",
    "shopping-bag": "venta",
    "shield": "licencia",
    "settings": "ajustes",
    "sun": "sol",
    "moon": "luna",
    "menu": "menu",
    "logout": "salir",
    "plus": "agregar",
    "search": "buscar",
    "download": "respaldo",
    "upload": "exportar",
    "arrow": "confirmar",
    "close": "cerrar",
    "edit": "editar",
    "trash": "basura",
    "archive": "archivar",
    "wifi": "conexion",
    "wifi-off": "sin_conexion",
    "refresh": "sincronizar",
    "alert": "advertencia",
    "check": "confirmar",
    "filter": "filtrar",
    "sort": "ordenar",
    "pdf": "archivo",
    "excel": "archivo",
    "image": "imagen",
    "home": "inicio",
    "inventory": "inventario",
    "payment": "pago",
    "profit": "grafico",
    "recent": "reloj",
}


def _json(valor: object) -> str:
    return json.dumps(valor, ensure_ascii=False, indent=2)


def _validar_aliases(iconos: dict[str, dict]) -> dict[str, str]:
    aliases = {nombre: ALIAS_LEGACY[nombre] for nombre in sorted(ALIAS_LEGACY)}
    for alias, destino in aliases.items():
        if destino not in iconos:
            raise ValueError(f"El alias '{alias}' apunta a '{destino}', que no existe en el catálogo.")
    return aliases


def renderizar_web(iconos: dict[str, dict], meta: dict) -> str:
    paths = {nombre: icono["cuerpo"] for nombre, icono in sorted(iconos.items())}
    aliases = _validar_aliases(iconos)
    lineas = [
        "// Generado por mobile/tools/generar_superficies.py desde iconos.json. No editar a mano.",
        "// Catálogo semántico compartido con Android, iOS y Desktop (trazo 24x24).",
        "export const iconPaths = " + _json(paths) + " as const;",
        "",
        "export type IconName = keyof typeof iconPaths;",
        "",
        "/** Alias de compatibilidad; las rutas siempre resuelven al catálogo canónico. */",
        "export const iconAliases: Record<string, IconName> = " + _json(aliases) + ";",
        "",
        "export function resolveIconName(name: string): IconName {",
        "  if (Object.prototype.hasOwnProperty.call(iconAliases, name)) return iconAliases[name];",
        "  return Object.prototype.hasOwnProperty.call(iconPaths, name) ? name as IconName : 'caja';",
        "}",
        "",
        f"export const iconStrokeWidth = {meta.get('trazo', 1.8)};",
        "",
    ]
    return "\n".join(lineas)


def renderizar_desktop(iconos: dict[str, dict], meta: dict) -> str:
    paths = {nombre: icono["cuerpo"] for nombre, icono in sorted(iconos.items())}
    aliases = _validar_aliases(iconos)
    return f"""// Generado por mobile/tools/generar_superficies.py desde iconos.json. No editar a mano.
// Glifos semánticos del launcher; no son el icono de aplicación/launcher.
(() => {{
  const paths = {_json(paths)};
  const aliases = {_json(aliases)};
  const strokeWidth = {meta.get('trazo', 1.8)};
  const svgNS = 'http://www.w3.org/2000/svg';

  function resolve(name) {{
    if (Object.prototype.hasOwnProperty.call(aliases, name)) return aliases[name];
    return Object.prototype.hasOwnProperty.call(paths, name) ? name : 'caja';
  }}

  function createIcon(name, size = 18) {{
    const resolved = resolve(name);
    const svg = document.createElementNS(svgNS, 'svg');
    svg.setAttribute('class', 'icon vxp-icon');
    svg.setAttribute('width', String(size));
    svg.setAttribute('height', String(size));
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('fill', 'none');
    svg.setAttribute('stroke', 'currentColor');
    svg.setAttribute('stroke-width', String(strokeWidth));
    svg.setAttribute('stroke-linecap', 'round');
    svg.setAttribute('stroke-linejoin', 'round');
    svg.setAttribute('aria-hidden', 'true');
    svg.setAttribute('focusable', 'false');
    const path = document.createElementNS(svgNS, 'path');
    path.setAttribute('d', paths[resolved]);
    svg.append(path);
    return svg;
  }}

  function hydrateIcons(root = document) {{
    for (const element of root.querySelectorAll('[data-icon]')) {{
      const first = element.firstElementChild;
      if (first?.classList.contains('vxp-icon')) continue;
      const size = Number(element.getAttribute('data-icon-size')) || 18;
      element.prepend(createIcon(element.getAttribute('data-icon'), size));
    }}
  }}

  window.VXPIcons = {{ createIcon, hydrateIcons, resolve, paths }};
}})();
"""


def _colores(paleta: dict[str, str]) -> list[tuple[str, str]]:
    """Adapta los nombres semánticos móviles a los tokens CSS existentes."""
    return [
        ("bg", paleta["fondo"]),
        ("surface", paleta["superficie"]),
        ("surface-alt", paleta["superficieSutil"]),
        ("surface-raised", paleta["superficieElevada"]),
        ("text", paleta["textoPrimario"]),
        ("muted", paleta["textoSecundario"]),
        ("muted-subtle", paleta["textoApagado"]),
        ("border", paleta["borde"]),
        ("border-subtle", paleta["bordeSutil"]),
        ("primary", paleta["acento"]),
        ("primary-strong", paleta["acentoHover"]),
        ("primary-soft", paleta["acentoContenedor"]),
        ("on-primary", paleta["sobreAcento"]),
        ("on-primary-soft", paleta["sobreAcentoContenedor"]),
        ("accent", paleta["acento"]),
        ("chart", paleta["acento"]),
        ("chart-strong", paleta["acentoHover"]),
        ("chart-grid", paleta["bordeSutil"]),
        ("stat-featured-bg", paleta["superficieElevada"]),
        ("stat-featured-text", paleta["textoPrimario"]),
        ("stat-featured-muted", paleta["textoSecundario"]),
        ("warning-text", paleta["advertencia"]),
        ("warning-bg", paleta["advertenciaFondo"]),
        ("danger", paleta["error"]),
        ("danger-bg", paleta["errorFondo"]),
        ("danger-soft", paleta["errorFondo"]),
        ("success", paleta["exito"]),
        ("success-bg", paleta["exitoFondo"]),
        ("success-soft", paleta["exitoFondo"]),
        ("info", paleta["info"]),
        ("info-bg", paleta["infoFondo"]),
        ("offline", paleta["offline"]),
        ("offline-bg", paleta["offlineFondo"]),
        ("focus", paleta["bordeFoco"]),
        ("selection-bg", paleta["acentoContenedor"]),
        ("selection-text", paleta["sobreAcentoContenedor"]),
    ]


def _bloque_colores(paleta: dict[str, str], indent: str = "  ") -> str:
    return "\n".join(f"{indent}--{nombre}: {valor};" for nombre, valor in _colores(paleta))


def renderizar_tokens(tokens: dict) -> str:
    """Emite las paletas para ambos consumidores, incluidos los modos del sistema."""
    claro = tokens["colores"]["claro"]
    oscuro = tokens["colores"]["oscuro"]
    tipografia = tokens["tipografia"]
    movimiento = tokens["movimiento"]
    transicion = f"{movimiento['microMs']}ms ease"
    transicion_contenido = f"{movimiento['contenidoMs']}ms ease-out"
    transicion_pantalla = f"{movimiento['pantallaMs']}ms ease-out"
    comun = [
        f"  --font-sans: {tipografia['familiaBase']};",
        f"  --font-mono: {tipografia['familiaMonoespacio']};",
        f"  --transition: {transicion};",
        f"  --transition-content: {transicion_contenido};",
        f"  --transition-screen: {transicion_pantalla};",
    ]
    claro_comun = "\n".join(comun)
    # Sombras y overlay son presentación neutra, no colores semánticos móviles.
    claro_adicional = "\n".join(
        [
            "  --overlay: rgba(18, 26, 23, .35);",
            "  --shadow: 0 8px 24px rgba(18, 26, 23, .06), 0 2px 6px rgba(18, 26, 23, .04);",
        ]
    )
    oscuro_adicional = "\n".join(
        [
            "  --overlay: rgba(0, 0, 0, .72);",
            "  --shadow: 0 1px 2px rgba(0, 0, 0, .35), 0 8px 24px rgba(0, 0, 0, .18);",
        ]
    )
    oscuro_adicional_media = "\n".join(f"  {linea}" for linea in oscuro_adicional.splitlines())
    base = (
        "  font-family: var(--font-sans);\n"
        "  font-size: 100%;\n"
        "  line-height: 1.5;\n"
        "  color: var(--text);\n"
        "  background: var(--bg);\n"
        "  font-synthesis: none;"
    )
    return f"""/* Generado por mobile/tools/generar_superficies.py desde tokens.json. No editar a mano. */
:root,
:root[data-theme='light'] {{
{claro_comun}
{_bloque_colores(claro)}
{claro_adicional}
{base}
  color-scheme: light;
}}

:root[data-theme='dark'] {{
{_bloque_colores(oscuro)}
{oscuro_adicional}
  color-scheme: dark;
}}

@media (prefers-color-scheme: dark) {{
  :root:not([data-theme='light']) {{
{_bloque_colores(oscuro, "    ")}
{oscuro_adicional_media}
    color-scheme: dark;
  }}
}}
"""


def renderizar_design_tokens(tokens: dict) -> str:
    colores = tokens["colores"]

    def paleta(valor: dict[str, str]) -> dict[str, str]:
        return {
            "background": valor["fondo"],
            "surface": valor["superficie"],
            "surfaceAlt": valor["superficieSutil"],
            "surfaceRaised": valor["superficieElevada"],
            "primary": valor["acento"],
            "primaryStrong": valor["acentoHover"],
            "primarySoft": valor["acentoContenedor"],
            "onPrimary": valor["sobreAcento"],
            "onPrimarySoft": valor["sobreAcentoContenedor"],
            "text": valor["textoPrimario"],
            "muted": valor["textoSecundario"],
            "mutedSubtle": valor["textoApagado"],
            "border": valor["borde"],
            "borderSubtle": valor["bordeSutil"],
            "focus": valor["bordeFoco"],
            "success": valor["exito"],
            "successBackground": valor["exitoFondo"],
            "warning": valor["advertencia"],
            "warningBackground": valor["advertenciaFondo"],
            "danger": valor["error"],
            "dangerBackground": valor["errorFondo"],
            "info": valor["info"],
            "infoBackground": valor["infoFondo"],
            "offline": valor["offline"],
            "offlineBackground": valor["offlineFondo"],
        }

    payload = {"light": paleta(colores["claro"]), "dark": paleta(colores["oscuro"])}
    theme = {"light": payload["light"]["background"], "dark": payload["dark"]["background"]}
    return (
        "// Generado por mobile/tools/generar_superficies.py desde tokens.json. No editar a mano.\n"
        + "export const designTokens = "
        + _json(payload)
        + " as const;\n\n"
        + "export const themeColors = "
        + _json(theme)
        + " as const;\n"
    )


def css_con_tokens(css: str, tokens_css: str) -> str:
    """Sustituye solo la sección marcada; conserva el resto del stylesheet."""
    inicio = css.find(MARCADOR_INICIO)
    fin = css.find(MARCADOR_FIN)
    if inicio < 0 or fin < 0 or fin < inicio:
        raise ValueError(f"Faltan los marcadores {MARCADOR_INICIO} / {MARCADOR_FIN}.")
    prefix_end = inicio + len(MARCADOR_INICIO)
    return css[:prefix_end] + "\n" + tokens_css.rstrip() + "\n" + css[fin:]


def generar(origen_iconos: Path, origen_tokens: Path, raiz: Path, verificar: bool = False) -> list[Path]:
    """Genera o verifica los artefactos derivados de los catálogos."""
    datos_iconos = json.loads(origen_iconos.read_text(encoding="utf-8"))
    iconos = validar_catalogo(datos_iconos)
    meta = datos_iconos.get("meta", {})
    tokens = json.loads(origen_tokens.read_text(encoding="utf-8"))
    errores_contraste = validar_contraste(tokens)
    if errores_contraste:
        raise ValueError("Tokens móviles con contraste insuficiente:\n  - " + "\n  - ".join(errores_contraste))

    artefactos: dict[Path, str] = {
        raiz / "apps" / "web" / "src" / "lib" / "iconCatalog.ts": renderizar_web(iconos, meta),
        raiz / "apps" / "web" / "src" / "lib" / "designTokens.ts": renderizar_design_tokens(tokens),
        raiz / "crates" / "vxp-desktop" / "frontend" / "icons.js": renderizar_desktop(iconos, meta),
    }
    tokens_css = renderizar_tokens(tokens)
    for relatif in (
        "apps/web/src/app.css",
        "crates/vxp-desktop/frontend/style.css",
    ):
        ruta = raiz / relatif
        css = ruta.read_text(encoding="utf-8")
        artefactos[ruta] = css_con_tokens(css, tokens_css)

    escritos: list[Path] = []
    desactualizados: list[Path] = []
    for ruta, contenido in artefactos.items():
        if verificar:
            if not ruta.exists() or ruta.read_text(encoding="utf-8") != contenido:
                desactualizados.append(ruta)
        elif not ruta.exists() or ruta.read_text(encoding="utf-8") != contenido:
            ruta.parent.mkdir(parents=True, exist_ok=True)
            ruta.write_text(contenido, encoding="utf-8")
            escritos.append(ruta)
    if verificar and desactualizados:
        detalle = "\n".join(f"  - {ruta}" for ruta in desactualizados)
        raise ValueError(f"{len(desactualizados)} artefactos de superficies desactualizados:\n{detalle}")
    return escritos if not verificar else list(artefactos)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--origen-iconos", type=Path, default=ORIGEN_ICONOS)
    parser.add_argument("--origen-tokens", type=Path, default=ORIGEN_TOKENS)
    parser.add_argument("--raiz", type=Path, default=RAIZ)
    parser.add_argument("--verificar", action="store_true", help="Comprueba sin escribir los artefactos.")
    args = parser.parse_args(argv)
    try:
        archivos = generar(args.origen_iconos, args.origen_tokens, args.raiz, verificar=args.verificar)
    except (ValueError, OSError, json.JSONDecodeError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    accion = "verificados" if args.verificar else "generados"
    print(f"OK: {accion} {len(archivos)} artefactos de diseño para Web y Desktop.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
