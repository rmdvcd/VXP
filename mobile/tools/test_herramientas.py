"""Pruebas de los generadores y del verificador estático móvil."""

from __future__ import annotations

import base64
import json
import re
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
ROOT = RAIZ.parent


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


class TestIconosYLauncher(unittest.TestCase):
    """Contratos estáticos de identidad visual y de la única WebView local."""

    @staticmethod
    def _png_incrustado(ruta: Path) -> bytes:
        texto = ruta.read_text(encoding="utf-8")
        coincidencia = re.search(r"data:image/png;base64,([^\"]+)", texto)
        if coincidencia is None:
            raise AssertionError(f"{ruta} no incrusta un PNG")
        return base64.b64decode(coincidencia.group(1))

    def test_pwa_y_desktop_reutilizan_los_iconos_moviles(self) -> None:
        android = RAIZ / "android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png"
        web_192 = ROOT / "apps/web/static/icon-192.png"
        self.assertEqual(web_192.read_bytes(), android.read_bytes())

        master = ROOT / "packages/design/vxp-icon.png"
        for recurso in (
            ROOT / "apps/web/static/icon-512.png",
            ROOT / "crates/vxp-desktop/icons/icon.png",
        ):
            self.assertEqual(recurso.read_bytes(), master.read_bytes())

        for svg in (
            ROOT / "apps/web/static/favicon.svg",
            ROOT / "packages/design/vxp-icon.svg",
        ):
            self.assertEqual(self._png_incrustado(svg), android.read_bytes())

        manifest = json.loads(
            (ROOT / "apps/web/static/manifest.webmanifest").read_text(encoding="utf-8")
        )
        self.assertTrue(
            {"/icon-192.png", "/icon-512.png", "/favicon.svg"}.issubset(
                {icon["src"] for icon in manifest["icons"]}
            )
        )
        shell = (ROOT / "apps/web/src/lib/components/AppShell.svelte").read_text(
            encoding="utf-8"
        )
        self.assertIn('<img src="/favicon.svg"', shell)

    def test_desktop_solo_construye_la_webview_del_launcher(self) -> None:
        rust = (ROOT / "crates/vxp-desktop/src/desktop_app.rs").read_text(
            encoding="utf-8"
        )
        self.assertEqual(rust.count("WebviewWindowBuilder::new("), 1)
        self.assertIn('WebviewUrl::App("index.html".into())', rust)
        self.assertNotIn("WebviewUrl::External", rust)
        self.assertIn('Command::new("rundll32")', rust)
        self.assertIn('Command::new("xdg-open")', rust)

        frontend = (ROOT / "crates/vxp-desktop/frontend/index.html").read_text(
            encoding="utf-8"
        )
        for control in (
            'id="open-panel"',
            'id="open-settings"',
            'id="section-users"',
            'data-section="users"',
        ):
            self.assertNotIn(control, frontend)

    def test_catalogo_semantico_no_sustituye_al_icono_de_aplicacion(self) -> None:
        catalogo = json.loads(
            (RAIZ / "shared/design/iconos.json").read_text(encoding="utf-8")
        )
        self.assertEqual(catalogo["meta"]["viewBox"], 24)
        documentacion = (ROOT / "packages/design/README.md").read_text(
            encoding="utf-8"
        )
        self.assertIn("El set semántico", documentacion)
        self.assertIn("no es el icono maestro", documentacion)


class TestDesarrolloWindows(unittest.TestCase):
    """Contratos estáticos de la guía para Docker Desktop y Android en Windows."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.guia = (ROOT / "docs/DESARROLLO-WINDOWS.md").read_text(encoding="utf-8")

    def test_docker_demo_escucha_en_todas_las_interfaces(self) -> None:
        api = (ROOT / "scripts/dev-api.mjs").read_text(encoding="utf-8")
        self.assertIn("server.listen(port, '0.0.0.0'", api)
        self.assertIn("node:22", self.guia)
        self.assertIn("VXP_API_PROXY", self.guia)

    def test_android_windows_tiene_wrapper_y_abi_emulador(self) -> None:
        gradle = (RAIZ / "android/app/build.gradle.kts").read_text(encoding="utf-8")
        self.assertIn('"arm64-v8a"', gradle)
        self.assertIn('"x86_64"', gradle)
        self.assertTrue((RAIZ / "android/gradlew.bat").is_file())
        self.assertIn("gradlew.bat", self.guia)
        self.assertIn("$adb install -r", self.guia)

    def test_guia_marca_conexion_android_pendiente_e_ios_en_mac(self) -> None:
        manifest = (RAIZ / "android/app/src/main/AndroidManifest.xml").read_text(
            encoding="utf-8"
        )
        self.assertNotIn("android.permission.INTERNET", manifest)
        self.assertIn("no tiene permiso INTERNET", self.guia)
        self.assertIn("adaptador HTTP", self.guia)
        self.assertIn("PENDIENTE", self.guia)
        self.assertIn("iOS Simulator", self.guia)
        self.assertIn("macOS", self.guia)

    def test_verificador_ignora_salidas_locales_de_android(self) -> None:
        with tempfile.TemporaryDirectory() as temporal:
            raiz = Path(temporal)
            (raiz / "android/app/build").mkdir(parents=True)
            (raiz / "android/local.properties").write_text(
                "sdk.dir=C:\\Android\\Sdk\n", encoding="utf-8"
            )
            marca = "mip" + "ventax"
            (raiz / "android/app/build/salida.kt").write_text(
                marca, encoding="utf-8"
            )
            (raiz / ".env").write_text("TOKEN=local\n", encoding="utf-8")
            errores = verificar_arquitectura.verificar_repositorio(raiz)
            self.assertFalse(any("local.properties" in error for error in errores))
            self.assertFalse(any("identificador anterior" in error for error in errores))
            self.assertTrue(any(".env" in error for error in errores))


if __name__ == "__main__":
    unittest.main()
