#!/usr/bin/env bash
# FFI-07 — Construye `VXPMFFI.xcframework` para iOS (`aarch64-apple-ios`,
# `aarch64-apple-ios-sim` y `x86_64-apple-ios`) con headers y modulemap de UniFFI.
# Ejecutar en macOS con Xcode instalado (o en GitHub Actions `macos-latest`).
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"
PERFIL="${1:-debug}"
SALIDA="${2:-$RAIZ/target/ios-xcframework}"
CONFIG="$RAIZ/rust/crates/vxpm-ffi/uniffi-global.toml"

CARGO_FLAGS=()
SUBDIR="debug"
if [ "$PERFIL" = "release" ]; then
  CARGO_FLAGS+=(--release)
  SUBDIR="release"
fi

# Alinear deployment target con iOS 16+ (resuelve `___chkstk_darwin` en SQLCipher y Xcode moderno).
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"

echo "==> Compilando vxpm-ffi staticlib ($PERFIL, iOS >= $IPHONEOS_DEPLOYMENT_TARGET) para los 3 targets de iOS..."
for TARGET in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  cargo rustc -p vxpm-ffi --lib --crate-type staticlib --locked \
    ${CARGO_FLAGS[@]+"${CARGO_FLAGS[@]}"} \
    --target "$TARGET"
done

echo "==> Generando bindings Swift y encabezados C (UniFFI)..."
rm -rf "$SALIDA"
mkdir -p "$SALIDA/swift" "$SALIDA/headers" "$SALIDA/sim-universal"

META_LIB="$RAIZ/target/aarch64-apple-ios/$SUBDIR/libvxpm_ffi.a"
if [ "$PERFIL" = "release" ]; then
  # `[profile.release]` usa `strip = "symbols"`; leemos los metadatos UniFFI desde build host debug sin strip.
  cargo build -p vxpm-ffi --lib --locked
  META_LIB="$RAIZ/target/debug/libvxpm_ffi.dylib"
fi

cargo run -p vxpm-ffi --features bindgen-cli --bin uniffi-bindgen --locked -- \
  generate --library "$META_LIB" \
  --language swift \
  --config "$CONFIG" \
  --out-dir "$SALIDA/swift"

cp "$SALIDA/swift/"*.h "$SALIDA/headers/"
cp "$SALIDA/swift/"*.modulemap "$SALIDA/headers/module.modulemap"

echo "==> Creando librería universal de simulador (arm64 + x86_64) con lipo..."
lipo -create \
  "$RAIZ/target/aarch64-apple-ios-sim/$SUBDIR/libvxpm_ffi.a" \
  "$RAIZ/target/x86_64-apple-ios/$SUBDIR/libvxpm_ffi.a" \
  -output "$SALIDA/sim-universal/libvxpm_ffi.a"

echo "==> Empaquetando VXPMFFI.xcframework..."
xcodebuild -create-xcframework \
  -library "$RAIZ/target/aarch64-apple-ios/$SUBDIR/libvxpm_ffi.a" \
  -headers "$SALIDA/headers" \
  -library "$SALIDA/sim-universal/libvxpm_ffi.a" \
  -headers "$SALIDA/headers" \
  -output "$SALIDA/VXPMFFI.xcframework"

echo "OK FFI-07: generado $SALIDA/VXPMFFI.xcframework"
find "$SALIDA/VXPMFFI.xcframework" -maxdepth 2
