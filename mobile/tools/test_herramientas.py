"""Pruebas de los generadores y del verificador estático móvil."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path

import generar_i18n
import generar_iconos
import generar_superficies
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

    def test_superficies_generan_iconos_y_tokens_para_web_y_desktop(self) -> None:
        with tempfile.TemporaryDirectory() as temporal:
            raiz = Path(temporal)
            web = raiz / "apps/web/src"
            desktop = raiz / "crates/vxp-desktop/frontend"
            web.mkdir(parents=True)
            desktop.mkdir(parents=True)
            for ruta in (web / "app.css", desktop / "style.css"):
                ruta.write_text(
                    f"{generar_superficies.MARCADOR_INICIO}\nantiguo\n{generar_superficies.MARCADOR_FIN}\n",
                    encoding="utf-8",
                )
            generar_superficies.generar(
                RAIZ / "shared/design/iconos.json",
                RAIZ / "shared/design/tokens.json",
                raiz,
            )
            self.assertTrue((web / "lib/iconCatalog.ts").is_file())
            self.assertTrue((web / "lib/designTokens.ts").is_file())
            self.assertTrue((desktop / "icons.js").is_file())
            css_web = (web / "app.css").read_text(encoding="utf-8")
            css_desktop = (desktop / "style.css").read_text(encoding="utf-8")
            self.assertIn("--primary: #0F6E5C", css_web)
            self.assertIn("--primary: #4DD0B4", css_desktop)
            self.assertIn("--transition-content: 240ms ease-out;", css_web)
            self.assertIn("--transition-screen: 320ms ease-out;", css_desktop)
            self.assertEqual(
                generar_superficies.generar(
                    RAIZ / "shared/design/iconos.json",
                    RAIZ / "shared/design/tokens.json",
                    raiz,
                    verificar=True,
                ),
                [
                    web / "lib/iconCatalog.ts",
                    web / "lib/designTokens.ts",
                    desktop / "icons.js",
                    web / "app.css",
                    desktop / "style.css",
                ],
            )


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

    def test_superficies_reales_estan_sincronizadas(self) -> None:
        self.assertEqual(generar_superficies.main(["--verificar"]), 0)

    def test_mensaje_conserva_los_comandos_documentados(self) -> None:
        from contextlib import redirect_stderr
        from io import StringIO
        from unittest.mock import patch

        def fallar(origen: Path, destino: Path, problemas: list[str]) -> None:
            problemas.append("fallo de prueba")

        salida = StringIO()
        with patch.object(regenerar_movil, "comparar_arboles", side_effect=fallar), redirect_stderr(salida):
            self.assertEqual(regenerar_movil.main(["--verificar"]), 1)
        self.assertIn("python3 tools/regenerar_movil.py desde mobile/", salida.getvalue())
        self.assertIn("python3 mobile/tools/regenerar_movil.py desde la raíz", salida.getvalue())


if __name__ == "__main__":
    unittest.main()
