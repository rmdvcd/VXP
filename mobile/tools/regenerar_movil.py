#!/usr/bin/env python3
"""Genera y sincroniza los recursos móviles, Web y Desktop desde los catálogos canónicos."""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path

import generar_i18n
import generar_iconos
import generar_superficies
import generar_tokens

RAIZ = Path(__file__).resolve().parent.parent
GENERADO = RAIZ / "generated"


def comparar_arboles(origen: Path, destino: Path, problemas: list[str]) -> None:
    """Compara archivos y contenido, incluidos los assets de iOS."""
    if not origen.exists():
        problemas.append(f"falta el generado {origen.relative_to(RAIZ)}")
        return
    if not destino.exists():
        problemas.append(f"falta la copia {destino.relative_to(RAIZ)}")
        return
    archivos_origen = {
        p.relative_to(origen): p for p in origen.rglob("*") if p.is_file()
    }
    archivos_destino = {
        p.relative_to(destino): p for p in destino.rglob("*") if p.is_file()
    }
    for nombre in sorted(archivos_origen.keys() | archivos_destino.keys()):
        a = archivos_origen.get(nombre)
        b = archivos_destino.get(nombre)
        if a is None or b is None or a.read_bytes() != b.read_bytes():
            problemas.append(f"difiere {destino.relative_to(RAIZ) / nombre}")


def sincronizar(origen: Path, destino: Path, verificar: bool, problemas: list[str]) -> None:
    if verificar:
        comparar_arboles(origen, destino, problemas)
        return
    if origen.is_dir():
        if destino.exists():
            shutil.rmtree(destino)
        shutil.copytree(origen, destino)
    else:
        destino.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(origen, destino)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--verificar", action="store_true", help="No escribe; comprueba generar y copiar."
    )
    args = parser.parse_args(argv)
    verificar = args.verificar

    if not verificar:
        # `generated/` es salida derivada: se limpia para no conservar plataformas retiradas.
        for nombre in ("android", "ios", "iconos", "desktop"):
            ruta = GENERADO / nombre
            if ruta.exists():
                shutil.rmtree(ruta)

    generar_i18n.generar(
        RAIZ / "shared/i18n/strings.es-CU.json", GENERADO, verificar=verificar
    )
    generar_tokens.generar(
        RAIZ / "shared/design/tokens.json", GENERADO, verificar=verificar
    )
    generar_iconos.generar(
        RAIZ / "shared/design/iconos.json", GENERADO, verificar=verificar
    )
    generar_superficies.generar(
        RAIZ / "shared/design/iconos.json",
        RAIZ / "shared/design/tokens.json",
        RAIZ.parent,
        verificar=verificar,
    )

    problemas: list[str] = []
    copias = (
        (
            GENERADO / "ios/theme/VXPMTheme.swift",
            RAIZ / "ios/Sources/VXPMKit/Tema/VXPMTheme.swift",
        ),
        (
            GENERADO / "ios/es-CU.lproj/Localizable.strings",
            RAIZ / "ios/Sources/VXPMKit/Resources/es-CU.lproj/Localizable.strings",
        ),
        (
            GENERADO / "ios/IconosVXPM.swift",
            RAIZ / "ios/Sources/VXPMKit/Iconos/IconosVXPM.swift",
        ),
        (
            GENERADO / "ios/Iconos.xcassets",
            RAIZ / "ios/Sources/VXPMKit/Resources/Iconos.xcassets",
        ),
    )
    for origen, destino in copias:
        sincronizar(origen, destino, verificar, problemas)

    if (GENERADO / "desktop").exists():
        problemas.append("generated/desktop no forma parte del alcance móvil")
    if problemas:
        for problema in problemas:
            print(f"ERROR: {problema}", file=sys.stderr)
        print(
            "Ejecuta python3 tools/regenerar_movil.py desde mobile/ "
            "o python3 mobile/tools/regenerar_movil.py desde la raíz del repositorio",
            file=sys.stderr,
        )
        return 1

    accion = "Verificados" if verificar else "Generados y sincronizados"
    print(f"OK: {accion} recursos móviles y superficies Web/Desktop desde {GENERADO.relative_to(RAIZ)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
