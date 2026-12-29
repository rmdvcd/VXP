#!/usr/bin/env bash
# FFI-06 — Compila `libvxpm_ffi.so` para las 3 ABIs Android (`arm64-v8a`,
# `armeabi-v7a`, `x86_64`) usando `cargo-ndk` y genera el binding `cu.vxpm.core`.
#
# SQLCipher 4.20.0 requiere cabeceras y `libcrypto.a` estático de OpenSSL 3.x por ABI
# cuando se compila para Android. Exporta `ANDROID_OPENSSL_ROOT` apuntando a un
# directorio con `<abi>/lib/libcrypto.a` y `<abi>/include/openssl/*.h`.
set -euo pipefail

RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"
JNI_OUT="${1:-$RAIZ/android/app/src/main/jniLibs}"
KT_OUT="${2:-$RAIZ/android/app/src/main/java}"
PERFIL="${3:-debug}"
PLATFORM="${ANDROID_PLATFORM:-26}"
CONFIG="$RAIZ/rust/crates/vxpm-ffi/uniffi-global.toml"

if ! command -v cargo-ndk >/dev/null 2>&1; then
  echo "ERROR: falta cargo-ndk. Instala con: cargo install --locked cargo-ndk" >&2
  exit 1
fi

mkdir -p "$JNI_OUT" "$KT_OUT"

if [ -z "${ANDROID_OPENSSL_ROOT:-}" ]; then
  echo "ERROR: define ANDROID_OPENSSL_ROOT; genera OpenSSL con tools/compilar_openssl_android.sh" >&2
  exit 1
fi

CARGO_FLAGS=(build -p vxpm-ffi --lib --locked)
if [ "$PERFIL" = "release" ]; then
  CARGO_FLAGS+=(--release)
fi

for abi in arm64-v8a armeabi-v7a x86_64; do
  OSSL_DIR="$ANDROID_OPENSSL_ROOT/$abi"
  if [ ! -f "$OSSL_DIR/lib/libcrypto.a" ] || [ ! -d "$OSSL_DIR/include/openssl" ]; then
    echo "ERROR: falta OpenSSL estático para $abi en $OSSL_DIR" >&2
    exit 1
  fi
  OPENSSL_DIR="$OSSL_DIR" \
  OPENSSL_LIB_DIR="$OSSL_DIR/lib" \
  OPENSSL_INCLUDE_DIR="$OSSL_DIR/include" \
  cargo ndk \
    --platform "$PLATFORM" \
    -t "$abi" \
    -o "$JNI_OUT" \
    "${CARGO_FLAGS[@]}"
done

META_LIB="$JNI_OUT/arm64-v8a/libvxpm_ffi.so"
if [ "$PERFIL" = "release" ]; then
  # `[profile.release]` activa `strip = "symbols"`; las exportaciones `.dynsym` (JNA)
  # permanecen intactas, mientras que `UNIFFI_META_*` se extraen de la build debug local.
  cargo build -p vxpm-ffi --lib --locked
  case "$(uname -s)" in
    Darwin) META_LIB="$RAIZ/target/debug/libvxpm_ffi.dylib" ;;
    MINGW*|MSYS*|CYGWIN*) META_LIB="$RAIZ/target/debug/vxpm_ffi.dll" ;;
    *) META_LIB="$RAIZ/target/debug/libvxpm_ffi.so" ;;
  esac
fi

cargo run -p vxpm-ffi --features bindgen-cli --bin uniffi-bindgen --locked -- \
  generate --library "$META_LIB" \
  --language kotlin \
  --config "$CONFIG" \
  --out-dir "$KT_OUT"

echo "OK FFI-06: jniLibs (3 ABIs) en $JNI_OUT y bindings Kotlin en $KT_OUT"
