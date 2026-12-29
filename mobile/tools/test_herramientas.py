"""Pruebas de los generadores y del verificador estático móvil."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

import generar_i18n
import generar_iconos
import generar_tokens
import regenerar_movil
import verificar_arquitectura

RAIZ = Path(__file__).resolve().parent.parent


class TestGeneradoresMoviles(unittest.TestCase):
    def test_i18n_solo_genera_android_e_ios(self) -> None:
        catalogo = json.loads(
            (RAIZ / "shared/i18n/strings.es-CU.json").read_text(encoding="utf-8")
        )
        with tempfile.TemporaryDirectory() as temporal:
            salida = Path(temporal) / "generated"
            generar_i18n.generar(
                RAIZ / "shared/i18n/strings.es-CU.json", salida
            )
            self.assertTrue((salida / "android/res/values/strings.xml").is_file())
            self.assertTrue((salida / "ios/es-CU.lproj/Localizable.strings").is_file())
            self.assertFalse((salida / "desktop").exists())
            self.assertIn("VXP-M", catalogo["cadenas"]["app_nombre"])

    def test_tokens_no_generan_css_de_escritorio(self) -> None:
        with tempfile.TemporaryDirectory() as temporal:
            salida = Path(temporal) / "generated"
            generar_tokens.generar(RAIZ / "shared/design/tokens.json", salida)
            self.assertTrue((salida / "android/theme/VXPMTheme.kt").is_file())
            self.assertTrue((salida / "ios/theme/VXPMTheme.swift").is_file())
            self.assertFalse((salida / "desktop").exists())

    def test_iconos_generan_manifiesto_y_assets_moviles(self) -> None:
        with tempfile.TemporaryDirectory() as temporal:
            salida = Path(temporal) / "generated"
            generar_iconos.generar(RAIZ / "shared/design/iconos.json", salida)
            self.assertTrue((salida / "iconos/manifest.json").is_file())
            self.assertTrue((salida / "ios/Iconos.xcassets/Contents.json").is_file())
            self.assertFalse((salida / "desktop").exists())


class TestVerificador(unittest.TestCase):
    def test_detecta_marca_anterior_sin_escribir_la_marca_en_este_test(self) -> None:
        marca = "mip" + "ventax"
        with tempfile.TemporaryDirectory() as temporal:
            raiz = Path(temporal)
            (raiz / "README.md").write_text(marca, encoding="utf-8")
            errores = verificar_arquitectura.verificar_repositorio(raiz)
            self.assertTrue(any("identificador anterior" in error for error in errores))

    def test_repositorio_real_pasa(self) -> None:
        self.assertEqual(verificar_arquitectura.verificar_repositorio(RAIZ), [])

    def test_recursos_reales_estan_sincronizados(self) -> None:
        self.assertEqual(regenerar_movil.main(["--verificar"]), 0)


if __name__ == "__main__":
    unittest.main()
