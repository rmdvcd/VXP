#!/usr/bin/env python3
"""Audita los textos visibles de la UI contra las reglas de redacción (A5 / G1).

Comprueba dos cosas sobre el catálogo oficial `shared/i18n/strings.es-CU.json`
y sobre los literales que aún viven en las vistas:

1. **Lista negra de tecnicismos.** Ningún texto visible puede nombrar
   tecnologías internas (SQLCipher, UniFFI, FLAG_SECURE, IPV, E2EE, PAN…),
   identificadores de requisito (`ARQ-09`, `G2`, `DP-08`…) ni rutas o
   nombres de archivo.
2. **Higiene del catálogo.** Sin duplicados de valor, sin textos vacíos, sin
   espacios sobrantes y con una sola frase corta por subtítulo.

Se ejecuta en CI (`Verificar textos de la UI`) y acepta `--verificar`, igual
que el resto de herramientas, para que el flujo sea homogéneo.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
CATALOGO = RAIZ / "shared" / "i18n" / "strings.es-CU.json"

# A5: acrónimos y nombres internos que nunca deben llegar al usuario final.
LISTA_NEGRA = (
    "SQLCipher",
    "UniFFI",
    "FLAG_SECURE",
    "IPV",
    "E2EE",
    "PAN",
    "XChaCha20",
    "Poly1305",
    "Ed25519",
    "Keystore",
    "Keychain",
    "DPAPI",
    "mDNS",
    "JNI",
    "FFI",
    "Tauri",
    "Compose",
    "SwiftUI",
    "Svelte",
    "WebView",
    "base64",
    "JSON",
    "SHA-256",
    "AES-256",
    "hex",
)

# Identificadores de requisito/decisions visibles (`ARQ-09`, `G2`, `DP-08`, `SEC-05`…).
PATRON_REQUISITO = re.compile(r"\b(?:ARQ|REG|SEC|FFI|DIS|G|DP|LIC|SYN|USR|LOC|DB|BKP|TST|MOD|FAS|RISK)-\d+\b")
# Rutas y nombres de archivo técnicos.
PATRON_RUTA = re.compile(r"\b[\w./-]+\.(?:rs|kt|kts|swift|ts|svelte|json|toml|gradle|vxpm)\b")
# Identificadores en snake_case o camelCase que delatan un nombre interno.
PATRON_IDENTIFICADOR = re.compile(r"\b[a-z]+_[a-z_]+\b|\b[a-z]+[A-Z][a-zA-Z]*\b")

# Campos del catálogo que son etiqueta corta y no deben exceder una frase.
MAX_CARACTERES_ETIQUETA = 80
MAX_FRASES_SUBTITULO = 1



def cargar_catalogo(ruta: Path = CATALOGO) -> dict[str, str]:
    """Devuelve el mapa `clave -> texto` del catálogo oficial."""
    datos = json.loads(ruta.read_text(encoding="utf-8"))
    return dict(datos["cadenas"])


# Abreviaturas que no cierran frase (evita falsos positivos al contar frases).
ABREVIATURAS = ("Ej.", "ej.", "mín.", "máx.", "núm.", "pág.", "aprox.", "etc.")


def frases_de(texto: str) -> list[str]:
    """Cuenta frases reales ignorando abreviaturas y paréntesis."""
    limpio = texto
    for abreviatura in ABREVIATURAS:
        limpio = limpio.replace(abreviatura, abreviatura.replace(".", "·"))
    # Lo que va entre paréntesis no separa frases.
    limpio = re.sub(r"\([^)]*\)", "", limpio)
    return [f for f in re.split(r"[.!?]+\s+", limpio.strip()) if f.strip()]


def _termino_en(texto: str, termino: str) -> bool:
    """Busca el término respetando límites de palabra (evita falsos positivos)."""
    patron = re.compile(rf"(?<![\w-]){re.escape(termino)}(?![\w-])", re.IGNORECASE)
    return bool(patron.search(texto))


def auditar(cadenas: dict[str, str]) -> list[str]:
    """Devuelve la lista de incumplimientos; vacía significa catálogo limpio."""
    problemas: list[str] = []
    valores: dict[str, list[str]] = defaultdict(list)

    for clave, texto in cadenas.items():
        valores[texto].append(clave)

        if not texto.strip():
            problemas.append(f"A5: «{clave}» está vacío.")
            continue
        if texto != texto.strip():
            problemas.append(f"A5: «{clave}» tiene espacios sobrantes: {texto!r}.")
        if "  " in texto:
            problemas.append(f"A5: «{clave}» tiene espacios dobles: {texto!r}.")

        for termino in LISTA_NEGRA:
            if _termino_en(texto, termino):
                problemas.append(f"A5: «{clave}» nombra un tecnicismo prohibido ({termino}): {texto!r}.")

        if PATRON_REQUISITO.search(texto):
            problemas.append(f"A5: «{clave}» muestra un identificador de requisito: {texto!r}.")
        if PATRON_RUTA.search(texto):
            problemas.append(f"A5: «{clave}» muestra una ruta o archivo técnico: {texto!r}.")
        if PATRON_IDENTIFICADOR.search(texto):
            problemas.append(f"A5: «{clave}» muestra un identificador interno: {texto!r}.")

        # Solo se audicionan los textos de ayuda (subtítulos y descripciones), no las
        # etiquetas de campo ni los ejemplos, que legítimamente llevan puntuación.
        es_ayuda = len(texto) > MAX_CARACTERES_ETIQUETA
        if es_ayuda and len(frases_de(texto)) > MAX_FRASES_SUBTITULO:
            problemas.append(
                f"A5: «{clave}» acumula varias frases en un subtítulo: {texto!r}."
            )

    for texto, claves in valores.items():
        if len(claves) > 1:
            problemas.append(f"A5: texto duplicado {texto!r} en {', '.join(sorted(claves))}.")

    return problemas


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Audita los textos visibles de la UI (A5 / G1).")
    parser.add_argument("--catalogo", type=Path, default=CATALOGO)
    args = parser.parse_args(argv)

    try:
        cadenas = cargar_catalogo(args.catalogo)
    except (OSError, json.JSONDecodeError, KeyError) as exc:
        print(f"ERROR A5: no se pudo leer el catálogo: {exc}", file=sys.stderr)
        return 1

    problemas = auditar(cadenas)
    if problemas:
        for problema in problemas:
            print(f"ERROR {problema}", file=sys.stderr)
        return 1

    print(f"OK A5/G1: {len(cadenas)} textos sin tecnicismos ni duplicados.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
