#!/usr/bin/env python3
"""Comprobaciones estáticas del alcance y del renombrado de VXP-M."""

from __future__ import annotations

import re
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
# Se divide la expresión para que el propio verificador no contenga la marca.
PATRON_ORIGEN = re.compile(r"mip" r"ventax|shal" r"ev", re.IGNORECASE)
PATRON_SECRETOS = re.compile(
    r"\.(?:jks|keystore|p12|mobileprovision|pem|key)$|(^|/)\.env($|\.)|local\.properties$",
    re.IGNORECASE,
)
EXCLUIDOS = (
    "desktop",
    "relay",
    "apps/web",
    "rust/crates/vxpm-tauri",
    "rust/crates/vxpm-cli",
    "generated/desktop",
    "rust/crates/vxpm-ffi/src/wasm.rs",
)
# Android Studio y Gradle generan estas rutas locales aunque estén ignoradas por
# Git. No deben convertirse en fallos de una auditoría del código fuente.
OMITIDOS = (
    "android/.gradle/",
    "android/build/",
    "android/app/build/",
    "android/app/src/main/jniLibs/",
    "android/app/src/main/java/cu/vxpm/core/",
    "ios/.build/",
    "ios/build/",
    "ios/Generated/",
    "ios/VXPM.xcodeproj/",
    "target/",
)


def verificar_repositorio(raiz: Path) -> list[str]:
    errores: list[str] = []
    for ruta in sorted(raiz.rglob("*")):
        relative = ruta.relative_to(raiz).as_posix()
        if "__pycache__" in ruta.relative_to(raiz).parts or ruta.suffix == ".pyc":
            continue
        if relative == "android/local.properties" or any(
            relative.startswith(omitido) for omitido in OMITIDOS
        ):
            continue
        if any(relative == excluido or relative.startswith(excluido + "/") for excluido in EXCLUIDOS):
            errores.append(f"ruta excluida presente: {relative}")
        if PATRON_ORIGEN.search(relative):
            errores.append(f"nombre con identificador anterior: {relative}")
        if PATRON_SECRETOS.search(relative):
            errores.append(f"archivo de credenciales o firma no permitido: {relative}")
        if not ruta.is_file():
            continue
        datos = ruta.read_bytes()
        # La procedencia debe poder nombrar la fuente en su nota de licencia;
        # fuera de ese registro, los identificadores anteriores no son permitidos.
        if relative != "LICENCIA.md" and PATRON_ORIGEN.search(
            datos.decode("utf-8", errors="ignore")
        ):
            errores.append(f"identificador anterior en contenido: {relative}")

    requeridos = (
        "android/settings.gradle.kts",
        "android/app/build.gradle.kts",
        "android/app/proguard-rules.pro",
        "android/gradlew",
        "android/gradlew.bat",
        "android/gradle/wrapper/gradle-wrapper.jar",
        "android/gradle/wrapper/gradle-wrapper.properties",
        "ios/Package.swift",
        "ios/project.yml",
        "ios/App/Info.plist",
        "rust/crates/vxpm-ffi/Cargo.toml",
        "generated/android/res/values/strings.xml",
        "generated/ios/es-CU.lproj/Localizable.strings",
    )
    for relativo in requeridos:
        if not (raiz / relativo).is_file():
            errores.append(f"falta archivo requerido: {relativo}")

    if not (raiz / "Cargo.toml").is_file():
        errores.append("falta Cargo.toml del workspace móvil")

    manifest = raiz / "android/app/src/main/AndroidManifest.xml"
    if manifest.is_file() and 'android:allowBackup="false"' not in manifest.read_text(encoding="utf-8"):
        errores.append("AndroidManifest debe conservar allowBackup=false")

    proguard = raiz / "android/app/proguard-rules.pro"
    if proguard.is_file() and "cu.vxpm.core.**" not in proguard.read_text(encoding="utf-8"):
        errores.append("ProGuard debe conservar cu.vxpm.core.**")

    wrapper = raiz / "android/gradle/wrapper/gradle-wrapper.properties"
    if wrapper.is_file():
        texto = wrapper.read_text(encoding="utf-8")
        if "gradle-8.11.1-bin.zip" not in texto:
            errores.append("El wrapper debe usar Gradle 8.11.1")
    wrapper_jar = raiz / "android/gradle/wrapper/gradle-wrapper.jar"
    if wrapper_jar.is_file() and not wrapper_jar.read_bytes().startswith(b"PK"):
        errores.append("El wrapper JAR no es un archivo ZIP válido")

    info = raiz / "ios/App/Info.plist"
    if info.is_file():
        texto = info.read_text(encoding="utf-8")
        if "cu.vxpm.ios" not in texto or "<string>vxpm</string>" not in texto:
            errores.append("Info.plist debe declarar cu.vxpm.ios y la extensión vxpm")
        if "<string>VXP-M</string>" not in texto:
            errores.append("Info.plist debe usar el nombre visible VXP-M")

    catalogo = raiz / "shared/i18n/strings.es-CU.json"
    if catalogo.is_file() and '"app_nombre": "VXP-M"' not in catalogo.read_text(encoding="utf-8"):
        errores.append("el catálogo debe definir app_nombre=VXP-M")

    return errores


def main() -> int:
    errores = verificar_repositorio(RAIZ)
    if errores:
        for error in errores:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("OK: alcance móvil, renombrado, recursos y ausencia de credenciales verificados.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
