#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

case "$(uname -s)" in
  Darwin) MOBILE_LIB="target/release/libvxp_mobile_backend.dylib" ;;
  MINGW*|MSYS*|CYGWIN*) MOBILE_LIB="target/release/vxp_mobile_backend.dll" ;;
  *) MOBILE_LIB="target/release/libvxp_mobile_backend.so" ;;
esac

# El backend enlaza vxp-server y vxp-core. Una sola biblioteca contiene los
# dos componentes UniFFI y evita símbolos duplicados al enlazar móvil.
cargo build -p vxp-mobile-backend --release

# No uses --crate: los dos wrappers deben generarse con la misma lista de
# componentes para que Kotlin resuelva los paquetes externos y Swift comparta
# el módulo C configurado en los dos uniffi.toml.
cargo run -p vxp-core --features cli --bin uniffi-bindgen -- \
  generate --library "$MOBILE_LIB" --language kotlin \
  --out-dir apps/android/app/src/main/java
cargo run -p vxp-core --features cli --bin uniffi-bindgen -- \
  generate --library "$MOBILE_LIB" --language swift \
  --out-dir apps/ios/Vxp

# La generación en modo biblioteca debe descubrir ambos componentes. Estas
# comprobaciones evitan que un wrapper antiguo oculte una generación incompleta.
core_kotlin="apps/android/app/src/main/java/com/vxp/core/vxp_core.kt"
backend_kotlin="apps/android/app/src/main/java/com/vxp/mobilebackend/vxp_mobile_backend.kt"
for file in "$core_kotlin" "$backend_kotlin"; do
  if [[ ! -f "$file" ]]; then
    echo "No se generó el wrapper Kotlin esperado: $file" >&2
    exit 1
  fi
  if ! grep -Fq 'return "vxp_mobile_backend"' "$file"; then
    echo "El loader de $file no usa la biblioteca móvil combinada" >&2
    exit 1
  fi
done
for file in apps/ios/Vxp/VxpCore.swift apps/ios/Vxp/VxpMobileBackend.swift; do
  if [[ ! -f "$file" ]]; then
    echo "No se generó el wrapper Swift esperado: $file" >&2
    exit 1
  fi
  if ! grep -Fq 'import VxpFFI' "$file"; then
    echo "El wrapper $file no importa el módulo C compartido VxpFFI" >&2
    exit 1
  fi
done
for file in apps/ios/Vxp/VxpCoreFFI.h apps/ios/Vxp/VxpMobileBackendFFI.h apps/ios/Vxp/VxpFFI.modulemap; do
  if [[ ! -f "$file" ]]; then
    echo "Falta el header o modulemap esperado: $file" >&2
    exit 1
  fi
done

cat <<'EOF'
Bindings generated for vxp-core and vxp-mobile-backend from one mobile library.
Compile that library for each mobile target next:
  Android: cargo ndk -t arm64-v8a -t x86_64 build -p vxp-mobile-backend --release
  iOS simulator: cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios-sim
  iOS device:    cargo build -p vxp-mobile-backend --release --target aarch64-apple-ios
Copy only libvxp_mobile_backend into the native project. The generated Kotlin
wrappers load that same library; iOS links its static archive once.
EOF
