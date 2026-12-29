#!/usr/bin/env python3
"""G2 / DP-08 — Generador determinista del set único de iconos.

Lee `shared/design/iconos.json` (fuente canónica) y emite, con una sola
definición por glifo, los artefactos de Android e iOS:

- Android: `generated/android/iconos/IconosVXPM.kt` con un
  `ImageVector` compilado a mano (sin dependencia de `material-icons`).
- iOS: `generated/ios/IconosVXPM.swift` + `Iconos.xcassets` (uno
  `imageset` por icono) para que `Image(_:bundle:)` lo resuelva
  y `generated/ios/Iconos/` con los `.svg` copiados para el Asset Catalog.

Además genera `generated/iconos/manifest.json` con la lista de nombres
(nombres semánticos) para que `verificar_arquitectura.py` pueda exigir
que la UI solo use este catálogo (G2).

Uso:
    python3 tools/generar_iconos.py            # escribe los artefactos
    python3 tools/generar_iconos.py --verificar  # comprueba sin escribir
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
ORIGEN_POR_DEFECTO = RAIZ / "shared" / "design" / "iconos.json"
SALIDA_POR_DEFECTO = RAIZ / "generated"

PATRON_NOMBRE = re.compile(r"^[a-z][a-z0-9_]*$")
PATRON_CUERPO = re.compile(r"^[MmZzLlHhVvCcSsQqTtAa0-9.,\s+-]+$")


def validar_catalogo(datos: dict) -> dict[str, dict]:
    """Valida estructura y valores del catálogo canónico de iconos."""
    if not isinstance(datos, dict) or "iconos" not in datos:
        raise ValueError("El catálogo debe tener la propiedad 'iconos'.")
    meta = datos.get("meta", {})
    if meta.get("viewBox") != 24:
        raise ValueError("viewBox debe ser 24 (rejilla común, G2).")
    iconos = datos["iconos"]
    if not isinstance(iconos, dict) or not iconos:
        raise ValueError("'iconos' debe ser un objeto no vacío.")

    resultado: dict[str, dict] = {}
    for nombre, valor in iconos.items():
        if not PATRON_NOMBRE.match(nombre):
            raise ValueError(f"Nombre de icono inválido '{nombre}': usa snake_case ASCII.")
        if not isinstance(valor, dict):
            raise ValueError(f"El icono '{nombre}' debe ser un objeto con 'etiqueta' y 'cuerpo'.")
        etiqueta = valor.get("etiqueta")
        cuerpo = valor.get("cuerpo")
        if not isinstance(etiqueta, str) or not etiqueta.strip():
            raise ValueError(f"El icono '{nombre}' necesita una 'etiqueta' no vacía.")
        if not isinstance(cuerpo, str) or not cuerpo.strip():
            raise ValueError(f"El icono '{nombre}' necesita un 'cuerpo' no vacío.")
        if not PATRON_CUERPO.match(cuerpo):
            raise ValueError(
                f"El cuerpo del icono '{nombre}' tiene caracteres no permitidos "
                "(solo comandos de trazo SVG)."
            )
        resultado[nombre] = {"etiqueta": etiqueta.strip(), "cuerpo": cuerpo.strip()}
    return resultado


def a_pascal(nombre: str) -> str:
    return "".join(parte[:1].upper() + parte[1:] for parte in nombre.split("_"))


def clave_i18n(nombre: str) -> str:
    return f"icono_{nombre}"


def renderizar_svg(nombre: str, icono: dict, meta: dict, color: str | None = None) -> str:
    """Dibuja el icono. `color=None` usa `currentColor` (web/escritorio).

    En iOS el SVG viaja dentro de un asset catalog, sin contexto CSS, así que se
    emite con un color concreto y `template-rendering-intent` deja que SwiftUI lo
    tiña con el color de primer plano.
    """
    trazo = meta.get("trazo", 1.8)
    pintura = color or "currentColor"
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" '
        f'viewBox="0 0 24 24" fill="none" stroke="{pintura}" '
        f'stroke-width="{trazo}" stroke-linecap="round" stroke-linejoin="round" '
        f'aria-hidden="true">\n'
        f"  <title>{icono['etiqueta']}</title>\n"
        f'  <path d="{icono["cuerpo"]}" />\n'
        f"</svg>\n"
    )


def renderizar_kotlin(iconos: dict[str, dict]) -> str:
    lineas = [
        "// G2 / DP-08 — Iconos generados desde shared/design/iconos.json. No editar a mano.",
        "// Set único de trazo 24x24; sustituye a `androidx.compose.material.icons`.",
        "package cu.vxpm.android.iconos",
        "",
        "import androidx.compose.ui.graphics.Color",
        "import androidx.compose.ui.graphics.SolidColor",
        "import androidx.compose.ui.graphics.vector.ImageVector",
        "import androidx.compose.ui.graphics.vector.addPathNodes",
        "import androidx.compose.ui.unit.dp",
        "",
        "enum class IconoVXPM(val nombre: String) {",
    ]
    for nombre in sorted(iconos):
        lineas.append(f'    {a_pascal(nombre)}("{nombre}"),')
    lineas.append("    ;")
    lineas.append("")
    lineas.append("    val descripcion: String")
    lineas.append('        get() = when (this) {')
    for nombre in sorted(iconos):
        etiqueta = iconos[nombre]["etiqueta"].replace('"', '\\"')
        lineas.append(f'            {a_pascal(nombre)} -> "{etiqueta}"')
    lineas.append("        }")
    lineas.append("")
    lineas.append("    val vector: ImageVector")
    lineas.append("        get() {")
    lineas.append("            val cache = CACHE[this]")
    lineas.append("            if (cache != null) return cache")
    lineas.append("            val nuevo = construir(this)")
    lineas.append("            CACHE[this] = nuevo")
    lineas.append("            return nuevo")
    lineas.append("        }")
    lineas.append("")
    lineas.append("    private companion object {")
    lineas.append("        val CACHE = mutableMapOf<IconoVXPM, ImageVector>()")
    lineas.append("")
    lineas.append("        fun construir(icono: IconoVXPM): ImageVector {")
    lineas.append("            val builder = ImageVector.Builder(")
    lineas.append("                name = icono.nombre,")
    lineas.append("                defaultWidth = 24.dp,")
    lineas.append("                defaultHeight = 24.dp,")
    lineas.append("                viewportWidth = 24f,")
    lineas.append("                viewportHeight = 24f,")
    lineas.append("            )")
    lineas.append('            return when (icono) {')
    for nombre in sorted(iconos):
        cuerpo = iconos[nombre]["cuerpo"].replace("\\", "\\\\").replace('"', '\\"')
        lineas.append(f"                IconoVXPM.{a_pascal(nombre)} -> builder")
        lineas.append("                    .addPath(")
        lineas.append(f'                        pathData = addPathNodes("{cuerpo}"),')
        lineas.append("                        stroke = SolidColor(Color.Black),")
        lineas.append("                        strokeLineWidth = 1.8f,")
        lineas.append("                    )")
        lineas.append("                    .build()")
    lineas.append("            }")
    lineas.append("        }")
    lineas.append("    }")
    lineas.append("}")
    return "\n".join(lineas) + "\n"


def renderizar_swift(iconos: dict[str, dict]) -> str:
    lineas = [
        "// G2 / DP-08 — Iconos generados desde shared/design/iconos.json. No editar a mano.",
        "// Cada nombre semántico resuelve el SVG del set único (Iconos.xcassets).",
        "import SwiftUI",
        "",
        "public enum IconoVXPM: String, CaseIterable, Sendable {",
    ]
    # SwiftLint (`redundant_string_enum_value`): el valor se omite cuando ya
    # coincide con el nombre del case, que es siempre el caso aquí.
    for nombre in sorted(iconos):
        lineas.append(f"    case {nombre}")
    lineas.append("")
    lineas.append("    public var descripcion: String {")
    lineas.append("        switch self {")
    for nombre in sorted(iconos):
        etiqueta = iconos[nombre]["etiqueta"].replace('"', '\\"')
        lineas.append(f'        case .{nombre}: return "{etiqueta}"')
    lineas.append("        }")
    lineas.append("    }")
    lineas.append("")
    lineas.append("    /// Nombre del recurso SVG en el catálogo de assets.")
    lineas.append("    public var recurso: String { \"icono_\\(rawValue)\" }")
    lineas.append("")
    lineas.append("    public var imagen: Image {")
    lineas.append("        Image(recurso, bundle: .module)")
    lineas.append("    }")
    lineas.append("}")
    return "\n".join(lineas) + "\n"


def renderizar_manifest(iconos: dict[str, dict], meta: dict) -> str:
    payload = {
        "version": meta.get("version", "1.0.0"),
        "viewBox": meta.get("viewBox", 24),
        "trazo": meta.get("trazo", 1.8),
        "nombres": sorted(iconos),
    }
    return json.dumps(payload, ensure_ascii=False, indent=2) + "\n"


def renderizar_asset_raiz() -> str:
    """Contenido raíz del asset catalog de iconos (G2)."""
    payload = {"info": {"author": "vxpm", "version": 1}}
    return json.dumps(payload, ensure_ascii=False, indent=2) + "\n"


def renderizar_asset_imageset(nombre: str) -> str:
    """`Contents.json` de un `imageset` que apunta al SVG del set único (G2)."""
    payload = {
        "images": [
            {
                "filename": f"icono_{nombre}.svg",
                "idiom": "universal",
            }
        ],
        "info": {"author": "vxpm", "version": 1},
        "properties": {"preserves-vector-representation": True, "template-rendering-intent": "template"},
    }
    return json.dumps(payload, ensure_ascii=False, indent=2) + "\n"


def generar(origen: Path, salida: Path, verificar: bool = False) -> list[Path]:
    """Genera o verifica los artefactos del set único de iconos."""
    datos = json.loads(origen.read_text(encoding="utf-8"))
    iconos = validar_catalogo(datos)
    meta = datos.get("meta", {})

    artefactos: dict[Path, str] = {
        salida / "android" / "iconos" / "IconosVXPM.kt": renderizar_kotlin(iconos),
        salida / "ios" / "IconosVXPM.swift": renderizar_swift(iconos),
        salida / "iconos" / "manifest.json": renderizar_manifest(iconos, meta),
    }
    # iOS consume los SVG a través de un asset catalog: `Image(_:bundle:)` solo
    # resuelve recursos declarados en `Assets.xcassets`, no archivos sueltos.
    artefactos[salida / "ios" / "Iconos.xcassets" / "Contents.json"] = renderizar_asset_raiz()
    for nombre, icono in iconos.items():
        artefactos[salida / "ios" / "Iconos" / f"icono_{nombre}.svg"] = renderizar_svg(
            nombre, icono, meta
        )
        ruta_set = salida / "ios" / "Iconos.xcassets" / f"icono_{nombre}.imageset"
        artefactos[ruta_set / f"icono_{nombre}.svg"] = renderizar_svg(
            nombre, icono, meta, color="#111827"
        )
        artefactos[ruta_set / "Contents.json"] = renderizar_asset_imageset(nombre)

    escritos: list[Path] = []
    desactualizados: list[Path] = []
    for ruta, contenido in artefactos.items():
        if verificar:
            if not ruta.exists() or ruta.read_text(encoding="utf-8") != contenido:
                desactualizados.append(ruta)
        else:
            ruta.parent.mkdir(parents=True, exist_ok=True)
            ruta.write_text(contenido, encoding="utf-8")
            escritos.append(ruta)

    if verificar and desactualizados:
        detalle = "\n".join(f"  - {r}" for r in desactualizados)
        raise ValueError(f"{len(desactualizados)} artefactos de iconos desactualizados:\n{detalle}")

    return escritos if not verificar else list(artefactos)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Genera el set único de iconos móvil (G2).")
    parser.add_argument("--origen", type=Path, default=ORIGEN_POR_DEFECTO)
    parser.add_argument("--salida", type=Path, default=SALIDA_POR_DEFECTO)
    parser.add_argument(
        "--verificar",
        action="store_true",
        help="Comprueba sin escribir que los artefactos coinciden con el catálogo.",
    )
    args = parser.parse_args(argv)

    try:
        archivos = generar(args.origen, args.salida, verificar=args.verificar)
    except ValueError as exc:
        print(f"ERROR G2: {exc}", file=sys.stderr)
        return 1

    if args.verificar:
        print(f"OK G2/DP-08: verificados {len(archivos)} artefactos de iconos.")
    else:
        print(f"OK G2/DP-08: generados {len(archivos)} artefactos de iconos.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
