#!/usr/bin/env bash
# FFI-01 — Genera los bindings UniFFI de Swift y Kotlin a partir de `libvxpm_ffi`.
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"
SALIDA_BASE="${1:-$RAIZ/target/ffi-bindings}"
CONFIG="$RAIZ/rust/crates/vxpm-ffi/uniffi-global.toml"

cargo build -p vxpm-ffi --locked

case "$(uname -s)" in
  Darwin) LIB="$RAIZ/target/debug/libvxpm_ffi.dylib" ;;
  Linux)  LIB="$RAIZ/target/debug/libvxpm_ffi.so" ;;
  *)      LIB="$RAIZ/target/debug/vxpm_ffi.dll" ;;
esac

mkdir -p "$SALIDA_BASE/swift" "$SALIDA_BASE/kotlin"

cargo run -p vxpm-ffi --features bindgen-cli --bin uniffi-bindgen --locked -- \
  generate --library "$LIB" \
  --language swift \
  --config "$CONFIG" \
  --out-dir "$SALIDA_BASE/swift"

cargo run -p vxpm-ffi --features bindgen-cli --bin uniffi-bindgen --locked -- \
  generate --library "$LIB" \
  --language kotlin \
  --config "$CONFIG" \
  --out-dir "$SALIDA_BASE/kotlin"

echo "OK FFI-01: bindings generados en $SALIDA_BASE/{swift,kotlin}"
ls -la "$SALIDA_BASE/swift"
find "$SALIDA_BASE/kotlin" -type f
