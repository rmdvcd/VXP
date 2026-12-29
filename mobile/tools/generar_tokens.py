#!/usr/bin/env python3
"""ARQ-10 / UI-13 — Generador determinista de tokens de diseño + verificación WCAG 2.2 AA."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
ORIGEN_POR_DEFECTO = RAIZ / "shared" / "design" / "tokens.json"
SALIDA_POR_DEFECTO = RAIZ / "generated"

PATRON_HEX = re.compile(r"^#[0-9A-Fa-f]{6}$")

PARES_TEXTO_AA = [
    ("textoPrimario", "fondo"),
    ("textoPrimario", "superficie"),
    ("textoPrimario", "superficieElevada"),
    ("textoSecundario", "fondo"),
    ("textoSecundario", "superficie"),
    ("textoApagado", "fondo"),
    ("textoApagado", "superficie"),
    ("sobreAcento", "acento"),
    ("sobreAcentoContenedor", "acentoContenedor"),
    ("exito", "exitoFondo"),
    ("advertencia", "advertenciaFondo"),
    ("error", "errorFondo"),
    ("info", "infoFondo"),
    ("offline", "offlineFondo"),
]

PARES_UI_AA = [
    ("borde", "fondo"),
    ("borde", "superficie"),
    ("bordeFoco", "fondo"),
    ("bordeFoco", "superficie"),
    ("acento", "superficie"),
    ("error", "superficie"),
]


def hex_a_rgb(hex_color: str) -> tuple[int, int, int]:
    if not PATRON_HEX.match(hex_color):
        raise ValueError(f"Color hexadecimal inválido: {hex_color!r} (esperado #RRGGBB).")
    valor = hex_color[1:]
    return int(valor[0:2], 16), int(valor[2:4], 16), int(valor[4:6], 16)


def luminancia_relativa(hex_color: str) -> float:
    """Luminancia relativa según WCAG 2.2."""
    canales = []
    for componente in hex_a_rgb(hex_color):
        srgb = componente / 255.0
        if srgb <= 0.04045:
            canales.append(srgb / 12.92)
        else:
            canales.append(((srgb + 0.055) / 1.055) ** 2.4)
    return 0.2126 * canales[0] + 0.7152 * canales[1] + 0.0722 * canales[2]


def ratio_contraste(color_a: str, color_b: str) -> float:
    lum_a = luminancia_relativa(color_a)
    lum_b = luminancia_relativa(color_b)
    mas_claro = max(lum_a, lum_b)
    mas_oscuro = min(lum_a, lum_b)
    return (mas_claro + 0.05) / (mas_oscuro + 0.05)


def validar_contraste(tokens: dict) -> list[str]:
    """Verifica todos los pares de color WCAG 2.2 AA y reglas de modo oscuro."""
    errores: list[str] = []
    min_texto = float(tokens["accesibilidad"]["contrasteTextoMinimo"])
    min_ui = float(tokens["accesibilidad"]["contrasteUiMinimo"])

    if tokens["colores"]["oscuro"]["fondo"].upper() == "#000000":
        errores.append("Modo oscuro no debe usar #000000 puro en fondo (design-system.md).")

    for tema in ("claro", "oscuro"):
        paleta = tokens["colores"][tema]
        for fg, bg in PARES_TEXTO_AA:
            ratio = ratio_contraste(paleta[fg], paleta[bg])
            if ratio < min_texto:
                errores.append(
                    f"[{tema}] Contraste texto insuficiente {fg}({paleta[fg]}) "
                    f"sobre {bg}({paleta[bg]}): {ratio:.2f}:1 < {min_texto:.1f}:1"
                )
        for fg, bg in PARES_UI_AA:
            ratio = ratio_contraste(paleta[fg], paleta[bg])
            if ratio < min_ui:
                errores.append(
                    f"[{tema}] Contraste UI insuficiente {fg}({paleta[fg]}) "
                    f"sobre {bg}({paleta[bg]}): {ratio:.2f}:1 < {min_ui:.1f}:1"
                )
    return errores


def camel_a_kebab(nombre: str) -> str:
    return re.sub(r"([a-z0-9])([A-Z])", r"\1-\2", nombre).lower()


def hex_a_kotlin(hex_color: str) -> str:
    r, g, b = hex_a_rgb(hex_color)
    return f"Color(0xFF{r:02X}{g:02X}{b:02X})"


def hex_a_swift(hex_color: str) -> str:
    r, g, b = hex_a_rgb(hex_color)
    return f"Color(red: {r / 255:.4f}, green: {g / 255:.4f}, blue: {b / 255:.4f})"


def renderizar_kotlin(tokens: dict) -> str:
    claro = tokens["colores"]["claro"]
    oscuro = tokens["colores"]["oscuro"]
    esp = tokens["espaciado"]
    rad = tokens["radios"]
    tac = tokens["tactil"]
    mov = tokens["movimiento"]
    esc = tokens["tipografia"]["escala"]

    lineas = [
        "// ARQ-10: Generado automáticamente desde shared/design/tokens.json. No editar a mano.",
        "package cu.vxpm.designsystem",
        "",
        "import androidx.compose.foundation.isSystemInDarkTheme",
        "import androidx.compose.foundation.shape.RoundedCornerShape",
        "import androidx.compose.material3.MaterialTheme",
        "import androidx.compose.material3.Shapes",
        "import androidx.compose.material3.Typography",
        "import androidx.compose.material3.darkColorScheme",
        "import androidx.compose.material3.lightColorScheme",
        "import androidx.compose.runtime.Composable",
        "import androidx.compose.runtime.CompositionLocalProvider",
        "import androidx.compose.runtime.Immutable",
        "import androidx.compose.runtime.staticCompositionLocalOf",
        "import androidx.compose.ui.graphics.Color",
        "import androidx.compose.ui.text.TextStyle",
        "import androidx.compose.ui.text.font.FontWeight",
        "import androidx.compose.ui.unit.Dp",
        "import androidx.compose.ui.unit.dp",
        "import androidx.compose.ui.unit.em",
        "import androidx.compose.ui.unit.sp",
        "",
        "@Immutable",
        "data class VXPMColoresEstado(",
        "    val exito: Color,",
        "    val exitoFondo: Color,",
        "    val advertencia: Color,",
        "    val advertenciaFondo: Color,",
        "    val info: Color,",
        "    val infoFondo: Color,",
        "    val offline: Color,",
        "    val offlineFondo: Color,",
        "    val bordeFoco: Color,",
        "    val textoApagado: Color,",
        ")",
        "",
        f"val ColoresEstadoClaro = VXPMColoresEstado(",
        f"    exito = {hex_a_kotlin(claro['exito'])},",
        f"    exitoFondo = {hex_a_kotlin(claro['exitoFondo'])},",
        f"    advertencia = {hex_a_kotlin(claro['advertencia'])},",
        f"    advertenciaFondo = {hex_a_kotlin(claro['advertenciaFondo'])},",
        f"    info = {hex_a_kotlin(claro['info'])},",
        f"    infoFondo = {hex_a_kotlin(claro['infoFondo'])},",
        f"    offline = {hex_a_kotlin(claro['offline'])},",
        f"    offlineFondo = {hex_a_kotlin(claro['offlineFondo'])},",
        f"    bordeFoco = {hex_a_kotlin(claro['bordeFoco'])},",
        f"    textoApagado = {hex_a_kotlin(claro['textoApagado'])},",
        ")",
        "",
        f"val ColoresEstadoOscuro = VXPMColoresEstado(",
        f"    exito = {hex_a_kotlin(oscuro['exito'])},",
        f"    exitoFondo = {hex_a_kotlin(oscuro['exitoFondo'])},",
        f"    advertencia = {hex_a_kotlin(oscuro['advertencia'])},",
        f"    advertenciaFondo = {hex_a_kotlin(oscuro['advertenciaFondo'])},",
        f"    info = {hex_a_kotlin(oscuro['info'])},",
        f"    infoFondo = {hex_a_kotlin(oscuro['infoFondo'])},",
        f"    offline = {hex_a_kotlin(oscuro['offline'])},",
        f"    offlineFondo = {hex_a_kotlin(oscuro['offlineFondo'])},",
        f"    bordeFoco = {hex_a_kotlin(oscuro['bordeFoco'])},",
        f"    textoApagado = {hex_a_kotlin(oscuro['textoApagado'])},",
        ")",
        "",
        "val LocalVXPMColoresEstado = staticCompositionLocalOf { ColoresEstadoClaro }",
        "",
        "val EsquemaClaro = lightColorScheme(",
        f"    primary = {hex_a_kotlin(claro['acento'])},",
        f"    onPrimary = {hex_a_kotlin(claro['sobreAcento'])},",
        f"    primaryContainer = {hex_a_kotlin(claro['acentoContenedor'])},",
        f"    onPrimaryContainer = {hex_a_kotlin(claro['sobreAcentoContenedor'])},",
        f"    background = {hex_a_kotlin(claro['fondo'])},",
        f"    onBackground = {hex_a_kotlin(claro['textoPrimario'])},",
        f"    surface = {hex_a_kotlin(claro['superficie'])},",
        f"    onSurface = {hex_a_kotlin(claro['textoPrimario'])},",
        f"    surfaceVariant = {hex_a_kotlin(claro['superficieSutil'])},",
        f"    onSurfaceVariant = {hex_a_kotlin(claro['textoSecundario'])},",
        f"    surfaceContainerHigh = {hex_a_kotlin(claro['superficieElevada'])},",
        f"    outline = {hex_a_kotlin(claro['borde'])},",
        f"    outlineVariant = {hex_a_kotlin(claro['bordeSutil'])},",
        f"    error = {hex_a_kotlin(claro['error'])},",
        f"    onError = {hex_a_kotlin(claro['sobreAcento'])},",
        f"    errorContainer = {hex_a_kotlin(claro['errorFondo'])},",
        f"    onErrorContainer = {hex_a_kotlin(claro['error'])},",
        ")",
        "",
        "val EsquemaOscuro = darkColorScheme(",
        f"    primary = {hex_a_kotlin(oscuro['acento'])},",
        f"    onPrimary = {hex_a_kotlin(oscuro['sobreAcento'])},",
        f"    primaryContainer = {hex_a_kotlin(oscuro['acentoContenedor'])},",
        f"    onPrimaryContainer = {hex_a_kotlin(oscuro['sobreAcentoContenedor'])},",
        f"    background = {hex_a_kotlin(oscuro['fondo'])},",
        f"    onBackground = {hex_a_kotlin(oscuro['textoPrimario'])},",
        f"    surface = {hex_a_kotlin(oscuro['superficie'])},",
        f"    onSurface = {hex_a_kotlin(oscuro['textoPrimario'])},",
        f"    surfaceVariant = {hex_a_kotlin(oscuro['superficieSutil'])},",
        f"    onSurfaceVariant = {hex_a_kotlin(oscuro['textoSecundario'])},",
        f"    surfaceContainerHigh = {hex_a_kotlin(oscuro['superficieElevada'])},",
        f"    outline = {hex_a_kotlin(oscuro['borde'])},",
        f"    outlineVariant = {hex_a_kotlin(oscuro['bordeSutil'])},",
        f"    error = {hex_a_kotlin(oscuro['error'])},",
        f"    onError = {hex_a_kotlin(oscuro['sobreAcento'])},",
        f"    errorContainer = {hex_a_kotlin(oscuro['errorFondo'])},",
        f"    onErrorContainer = {hex_a_kotlin(oscuro['error'])},",
        ")",
        "",
        "object VXPMEspaciado {",
    ]
    for clave, valor in esp.items():
        lineas.append(f"    val {clave}: Dp = {valor}.dp")
    lineas.extend(
        [
            "}",
            "",
            "object VXPMRadios {",
        ]
    )
    for clave, valor in rad.items():
        lineas.append(f"    val {clave}: Dp = {valor}.dp")
    lineas.extend(
        [
            "}",
            "",
            "object VXPMTactil {",
            f"    val minimo: Dp = {tac['minimoAndroidDp']}.dp",
            f"    val tarjetaPosMin: Dp = {tac['tarjetaPosMinPx']}.dp",
            "}",
            "",
            "object VXPMMovimiento {",
            f"    const val toqueMs: Int = {mov['toqueMs']}",
            f"    const val microMs: Int = {mov['microMs']}",
            f"    const val contenidoMs: Int = {mov['contenidoMs']}",
            f"    const val pantallaMs: Int = {mov['pantallaMs']}",
            f"    const val toastDuracionMs: Int = {mov['toastDuracionMs']}",
            f"    const val springRigidez: Float = {mov['spring']['rigidez']}f",
            f"    const val springAmortiguacion: Float = {mov['spring']['amortiguacion']}f",
            "}",
            "",
            "val VXPMTipografia = Typography(",
            "    displaySmall = TextStyle(",
            f"        fontSize = {esc['montoHero']['tamano']}.sp,",
            f"        lineHeight = {esc['montoHero']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['montoHero']['peso']}),",
            f"        letterSpacing = {esc['montoHero']['trackingEm']}.em,",
            '        fontFeatureSettings = "tnum",',
            "    ),",
            "    headlineLarge = TextStyle(",
            f"        fontSize = {esc['h1']['tamano']}.sp,",
            f"        lineHeight = {esc['h1']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['h1']['peso']}),",
            f"        letterSpacing = {esc['h1']['trackingEm']}.em,",
            "    ),",
            "    headlineMedium = TextStyle(",
            f"        fontSize = {esc['h2']['tamano']}.sp,",
            f"        lineHeight = {esc['h2']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['h2']['peso']}),",
            f"        letterSpacing = {esc['h2']['trackingEm']}.em,",
            "    ),",
            "    titleLarge = TextStyle(",
            f"        fontSize = {esc['h3']['tamano']}.sp,",
            f"        lineHeight = {esc['h3']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['h3']['peso']}),",
            f"        letterSpacing = {esc['h3']['trackingEm']}.em,",
            "    ),",
            "    titleMedium = TextStyle(",
            f"        fontSize = {esc['titulo']['tamano']}.sp,",
            f"        lineHeight = {esc['titulo']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['titulo']['peso']}),",
            f"        letterSpacing = {esc['titulo']['trackingEm']}.em,",
            "    ),",
            "    bodyLarge = TextStyle(",
            f"        fontSize = {esc['cuerpo']['tamano']}.sp,",
            f"        lineHeight = {esc['cuerpo']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['cuerpo']['peso']}),",
            "    ),",
            "    bodyMedium = TextStyle(",
            f"        fontSize = {esc['cuerpoPequeno']['tamano']}.sp,",
            f"        lineHeight = {esc['cuerpoPequeno']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['cuerpoPequeno']['peso']}),",
            "    ),",
            "    labelLarge = TextStyle(",
            f"        fontSize = {esc['etiqueta']['tamano']}.sp,",
            f"        lineHeight = {esc['etiqueta']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['etiqueta']['peso']}),",
            "    ),",
            "    labelSmall = TextStyle(",
            f"        fontSize = {esc['pie']['tamano']}.sp,",
            f"        lineHeight = {esc['pie']['linea']}.sp,",
            f"        fontWeight = FontWeight({esc['pie']['peso']}),",
            "    ),",
            ")",
            "",
            "val VXPMFormas = Shapes(",
            f"    extraSmall = RoundedCornerShape({rad['xs']}.dp),",
            f"    small = RoundedCornerShape({rad['sm']}.dp),",
            f"    medium = RoundedCornerShape({rad['md']}.dp),",
            f"    large = RoundedCornerShape({rad['lg']}.dp),",
            f"    extraLarge = RoundedCornerShape({rad['xl']}.dp),",
            ")",
            "",
            "@Composable",
            "fun VXPMTheme(",
            "    temaOscuro: Boolean = isSystemInDarkTheme(),",
            "    contenido: @Composable () -> Unit,",
            ") {",
            "    val esquema = if (temaOscuro) EsquemaOscuro else EsquemaClaro",
            "    val coloresEstado = if (temaOscuro) ColoresEstadoOscuro else ColoresEstadoClaro",
            "    CompositionLocalProvider(LocalVXPMColoresEstado provides coloresEstado) {",
            "        MaterialTheme(",
            "            colorScheme = esquema,",
            "            typography = VXPMTipografia,",
            "            shapes = VXPMFormas,",
            "            content = contenido,",
            "        )",
            "    }",
            "}",
        ]
    )
    return "\n".join(lineas) + "\n"


def renderizar_swift(tokens: dict) -> str:
    claro = tokens["colores"]["claro"]
    oscuro = tokens["colores"]["oscuro"]
    esp = tokens["espaciado"]
    rad = tokens["radios"]
    tac = tokens["tactil"]
    mov = tokens["movimiento"]
    esc = tokens["tipografia"]["escala"]

    lineas = [
        "// ARQ-10: Generado automáticamente desde shared/design/tokens.json. No editar a mano.",
        "import SwiftUI",
        "",
        "public struct VXPMPaleta: Sendable {",
    ]
    for clave in claro:
        lineas.append(f"    public let {clave}: Color")
    lineas.append("")
    lineas.append("    public static let claro = VXPMPaleta(")
    claves = list(claro.keys())
    for i, clave in enumerate(claves):
        coma = "," if i < len(claves) - 1 else ""
        lineas.append(f"        {clave}: {hex_a_swift(claro[clave])}{coma}")
    lineas.append("    )")
    lineas.append("")
    lineas.append("    public static let oscuro = VXPMPaleta(")
    for i, clave in enumerate(claves):
        coma = "," if i < len(claves) - 1 else ""
        lineas.append(f"        {clave}: {hex_a_swift(oscuro[clave])}{coma}")
    lineas.append("    )")
    lineas.extend(
        [
            "}",
            "",
            "public enum VXPMEspaciado {",
        ]
    )
    for clave, valor in esp.items():
        lineas.append(f"    public static let {clave}: CGFloat = {valor}")
    lineas.extend(
        [
            "}",
            "",
            "public enum VXPMRadios {",
        ]
    )
    for clave, valor in rad.items():
        lineas.append(f"    public static let {clave}: CGFloat = {valor}")
    lineas.extend(
        [
            "}",
            "",
            "public enum VXPMTactil {",
            f"    /// Cumple UI-13 (>= 48 pt) y supera el mínimo HIG de 44 pt (ver errata-sources.md).",
            f"    public static let minimo: CGFloat = {tac['minimoIosPt']}",
            f"    public static let tarjetaPosMin: CGFloat = {tac['tarjetaPosMinPx']}",
            "}",
            "",
            "public enum VXPMMovimiento {",
            f"    public static let microSeg: Double = {mov['microMs'] / 1000:.3f}",
            f"    public static let contenidoSeg: Double = {mov['contenidoMs'] / 1000:.3f}",
            f"    public static let pantallaSeg: Double = {mov['pantallaMs'] / 1000:.3f}",
            f"    public static let toastDuracionSeg: Double = {mov['toastDuracionMs'] / 1000:.1f}",
            f"    public static let springDuracion: Double = {mov['spring']['duracionSeg']}",
            f"    public static let springRebote: Double = {mov['spring']['rebote']}",
            "}",
            "",
            "public enum VXPMTipografia {",
            f"    public static let montoHeroTamano: CGFloat = {esc['montoHero']['tamano']}",
            f"    public static let h1Tamano: CGFloat = {esc['h1']['tamano']}",
            f"    public static let h2Tamano: CGFloat = {esc['h2']['tamano']}",
            f"    public static let h3Tamano: CGFloat = {esc['h3']['tamano']}",
            f"    public static let cuerpoTamano: CGFloat = {esc['cuerpo']['tamano']}",
            "    public static let montoHero: Font = .largeTitle.weight(.bold).monospacedDigit()",
            "    public static let importe: Font = .body.weight(.semibold).monospacedDigit()",
            "}",
            "",
            "public enum VXPMTheme {",
            "    public static func paleta(para esquema: ColorScheme) -> VXPMPaleta {",
            "        esquema == .dark ? .oscuro : .claro",
            "    }",
            "}",
        ]
    )
    return "\n".join(lineas) + "\n"


def generar(origen: Path, salida: Path, verificar: bool = False) -> list[Path]:
    tokens = json.loads(origen.read_text(encoding="utf-8"))
    errores_contraste = validar_contraste(tokens)
    if errores_contraste:
        detalle = "\n  - ".join(errores_contraste)
        raise SystemExit(f"ERROR UI-13 (WCAG AA):\n  - {detalle}")

    destinos: dict[Path, str] = {
        salida / "android" / "theme" / "VXPMTheme.kt": renderizar_kotlin(tokens),
        salida / "ios" / "theme" / "VXPMTheme.swift": renderizar_swift(tokens),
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
            f"ERROR ARQ-10: archivos de tema desactualizados ({nombres}). "
            "Ejecuta `python3 tools/generar_tokens.py`."
        )
    return list(destinos.keys())


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Genera tokens de diseño para Android e iOS.")
    parser.add_argument("--origen", type=Path, default=ORIGEN_POR_DEFECTO)
    parser.add_argument("--salida", type=Path, default=SALIDA_POR_DEFECTO)
    parser.add_argument(
        "--verificar",
        action="store_true",
        help="Comprueba contraste WCAG AA y sincronización sin escribir.",
    )
    args = parser.parse_args(argv)
    archivos = generar(args.origen, args.salida, verificar=args.verificar)
    accion = "Verificados" if args.verificar else "Generados"
    print(f"OK ARQ-10/UI-13: {accion} {len(archivos)} archivos de tema (WCAG AA verificado).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
