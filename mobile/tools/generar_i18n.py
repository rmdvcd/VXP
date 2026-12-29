#!/usr/bin/env python3
"""ARQ-09 — Generador determinista de cadenas i18n (es-CU) para Android e iOS."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from xml.sax.saxutils import escape as xml_escape

RAIZ = Path(__file__).resolve().parent.parent
ORIGEN_POR_DEFECTO = RAIZ / "shared" / "i18n" / "strings.es-CU.json"
SALIDA_POR_DEFECTO = RAIZ / "generated"

PATRON_CLAVE = re.compile(r"^[a-z][a-z0-9_]*$")
PATRON_PLACEHOLDER = re.compile(r"\{([a-z][a-z0-9_]*)\}")


def validar_catalogo(datos: dict) -> dict[str, str]:
    """Valida estructura, claves y placeholders del catálogo canónico."""
    if not isinstance(datos, dict) or "cadenas" not in datos:
        raise ValueError("El catálogo debe ser un objeto JSON con la propiedad 'cadenas'.")
    meta = datos.get("meta", {})
    if meta.get("idioma") != "es-CU":
        raise ValueError(f"Idioma esperado 'es-CU', recibido: {meta.get('idioma')!r}")
    cadenas = datos["cadenas"]
    if not isinstance(cadenas, dict) or not cadenas:
        raise ValueError("'cadenas' debe ser un objeto no vacío.")

    resultado: dict[str, str] = {}
    for clave, valor in cadenas.items():
        if not PATRON_CLAVE.match(clave):
            raise ValueError(f"Clave i18n inválida '{clave}': usa snake_case ASCII.")
        if not isinstance(valor, str) or not valor.strip():
            raise ValueError(f"La cadena '{clave}' debe ser un texto no vacío.")
        # Detecta llaves desbalanceadas que romperían sustituciones en runtime.
        sin_validos = PATRON_PLACEHOLDER.sub("", valor)
        if "{" in sin_validos or "}" in sin_validos:
            raise ValueError(f"Placeholder mal formado en '{clave}': {valor!r}")
        resultado[clave] = valor
    return resultado


def renderizar_android_xml(cadenas: dict[str, str]) -> str:
    """Genera Android strings.xml con placeholders posicionales %1$s, %2$s..."""
    lineas = [
        '<?xml version="1.0" encoding="utf-8"?>',
        "<!-- ARQ-09: Generado automáticamente desde shared/i18n/strings.es-CU.json. No editar a mano. -->",
        "<resources>",
    ]
    for clave in sorted(cadenas):
        texto = cadenas[clave]
        escapado = xml_escape(texto).replace("'", "\\'").replace('"', '\\"').replace("\n", "\\n")
        contador = 0

        def sustituir(_match: re.Match[str]) -> str:
            nonlocal contador
            contador += 1
            return f"%{contador}$s"

        formateado = PATRON_PLACEHOLDER.sub(sustituir, escapado)
        lineas.append(f'    <string name="{clave}">{formateado}</string>')
    lineas.append("</resources>")
    return "\n".join(lineas) + "\n"


def renderizar_ios_strings(cadenas: dict[str, str]) -> str:
    """Genera Apple Localizable.strings (es-CU) con placeholders %1$@, %2$@."""
    lineas = [
        "/* ARQ-09: Generado automáticamente desde shared/i18n/strings.es-CU.json. No editar a mano. */",
        "",
    ]
    for clave in sorted(cadenas):
        texto = cadenas[clave]
        escapado = (
            texto.replace("\\", "\\\\")
            .replace('"', '\\"')
            .replace("\n", "\\n")
            .replace("\t", "\\t")
        )
        contador = 0

        def sustituir(_match: re.Match[str]) -> str:
            nonlocal contador
            contador += 1
            return f"%{contador}$@"

        formateado = PATRON_PLACEHOLDER.sub(sustituir, escapado)
        lineas.append(f'"{clave}" = "{formateado}";')
    return "\n".join(lineas) + "\n"


def renderizar_android_kt(cadenas: dict[str, str]) -> str:
    """Genera el acceso tipado en Kotlin a los textos oficiales (ARQ-09 / G1)."""
    lineas = [
        "// ARQ-09 / G1: Generado automáticamente desde shared/i18n/strings.es-CU.json. No editar a mano.",
        "// Todo texto visible de Android pasa por aquí; no se escriben literales en las vistas.",
        "package cu.vxpm.android.textos",
        "",
        "import androidx.compose.runtime.Composable",
        "import androidx.compose.ui.res.stringResource",
        "import cu.vxpm.android.R",
        "",
        "object Textos {",
    ]
    for clave in sorted(cadenas):
        lineas.append(f"    val {clave}: Int get() = R.string.{clave}")
    lineas.append("}")
    lineas.append("")
    lineas.append("/** Resuelve un texto oficial en composición (uso: `Textos.accion_cobrar.texto()`). */")
    lineas.append("@Composable")
    lineas.append("fun Int.texto(vararg argumentos: Any): String =")
    lineas.append("    if (argumentos.isEmpty()) {")
    lineas.append("        stringResource(this)")
    lineas.append("    } else {")
    lineas.append("        stringResource(this, *argumentos)")
    lineas.append("    }")
    return "\n".join(lineas) + "\n"


def generar(origen: Path, salida: Path, verificar: bool = False) -> list[Path]:
    """Genera o verifica las salidas de Android e iOS."""
    datos = json.loads(origen.read_text(encoding="utf-8"))
    cadenas = validar_catalogo(datos)

    destinos: dict[Path, str] = {
        salida / "android" / "res" / "values" / "strings.xml": renderizar_android_xml(cadenas),
        salida / "ios" / "es-CU.lproj" / "Localizable.strings": renderizar_ios_strings(cadenas),
        salida / "android" / "textos" / "Textos.kt": renderizar_android_kt(cadenas),
    }

    desactualizados: list[Path] = []
    for ruta, contenido in destinos.items():
        if verificar:
            if not ruta.exists() or ruta.read_text(encoding="utf-8") != contenido:
                desactualizados.append(ruta)
        else:
            ruta.parent.mkdir(parents=True, exist_ok=True)
            ruta.write_text(contenido, encoding="utf-8")

    if verificar and desactualizados:
        nombres = ", ".join(str(p) for p in desactualizados)
        raise SystemExit(
            f"ERROR ARQ-09: archivos i18n desactualizados ({nombres}). "
            "Ejecuta `python3 tools/generar_i18n.py`."
        )
    return list(destinos.keys())


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Genera catálogos i18n es-CU para Android e iOS.")
    parser.add_argument("--origen", type=Path, default=ORIGEN_POR_DEFECTO)
    parser.add_argument("--salida", type=Path, default=SALIDA_POR_DEFECTO)
    parser.add_argument(
        "--verificar",
        action="store_true",
        help="Comprueba sin escribir que las salidas coinciden con el catálogo canónico.",
    )
    args = parser.parse_args(argv)
    archivos = generar(args.origen, args.salida, verificar=args.verificar)
    accion = "Verificados" if args.verificar else "Generados"
    print(f"OK ARQ-09: {accion} {len(archivos)} archivos i18n desde {args.origen}.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
