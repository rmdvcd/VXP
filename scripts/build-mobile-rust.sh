#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

# Genera el metadata y las fuentes de bindings desde el mismo crate Rust.
cargo build -p vxp-core --release
case "$(uname -s)" in
  Darwin) LIB="target/release/libvxp_core.dylib" ;;
  MINGW*|MSYS*|CYGWIN*) LIB="target/release/vxp_core.dll" ;;
  *) LIB="target/release/libvxp_core.so" ;;
esac

cargo run -p vxp-core --features cli --bin uniffi-bindgen -- \
  generate --library "$LIB" --language kotlin \
  --out-dir apps/android/app/src/main/java
cargo run -p vxp-core --features cli --bin uniffi-bindgen -- \
  generate --library "$LIB" --language swift \
  --out-dir apps/ios/Vxp

cat <<'EOF'
Bindings generated. Compile the Rust cdylib for each mobile target next:
  Android: cargo ndk -t arm64-v8a -t x86_64 build -p vxp-core --release
  iOS:     cargo build -p vxp-core --release --target aarch64-apple-ios
Copy the resulting libraries into the native project as described in README.md.
EOF
