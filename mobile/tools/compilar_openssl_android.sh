#!/usr/bin/env bash
# Compila OpenSSL 3.5.10 estático para las ABIs Android usadas por SQLCipher.
# Salida: <destino>/<abi>/{lib/libcrypto.a,include/openssl/*.h}.
set -euo pipefail

DESTINO="${1:-/tmp/vxpm-android-openssl}"
VERSION="3.5.10"
BASE_URL="https://github.com/openssl/openssl/releases/download/openssl-${VERSION}"

for comando in curl tar make sha256sum; do
  command -v "$comando" >/dev/null 2>&1 || {
    echo "ERROR: falta $comando" >&2
    exit 1
  }
done

if [ -z "${ANDROID_NDK_ROOT:-}" ] || [ ! -d "$ANDROID_NDK_ROOT" ]; then
  echo "ERROR: define ANDROID_NDK_ROOT con el NDK Android instalado" >&2
  exit 1
fi
export PATH="$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin:$PATH"

TRABAJO="$(mktemp -d /tmp/vxpm-openssl.XXXXXX)"
trap 'rm -rf "$TRABAJO"' EXIT
mkdir -p "$TRABAJO/src" "$TRABAJO/build"
curl -fsSL --retry 5 --retry-delay 3 --retry-all-errors \
  "$BASE_URL/openssl-$VERSION.tar.gz" -o "$TRABAJO/src/openssl-$VERSION.tar.gz"
curl -fsSL --retry 5 --retry-delay 3 --retry-all-errors \
  "$BASE_URL/openssl-$VERSION.tar.gz.sha256" -o "$TRABAJO/src/openssl-$VERSION.tar.gz.sha256"
(
  cd "$TRABAJO/src"
  echo "$(awk '{print $1}' "openssl-$VERSION.tar.gz.sha256")  openssl-$VERSION.tar.gz" | sha256sum -c -
)
tar -xzf "$TRABAJO/src/openssl-$VERSION.tar.gz" -C "$TRABAJO/src"
SRC="$TRABAJO/src/openssl-$VERSION"

for par in "arm64-v8a:android-arm64" "armeabi-v7a:android-arm" "x86_64:android-x86_64"; do
  abi="${par%%:*}"
  objetivo="${par##*:}"
  salida="$DESTINO/$abi"
  compilacion="$TRABAJO/build/$abi"
  rm -rf "$salida" "$compilacion"
  mkdir -p "$salida/lib" "$salida/include" "$compilacion"
  echo "==> OpenSSL $VERSION para $abi ($objetivo)"
  (
    cd "$compilacion"
    "$SRC/Configure" "$objetivo" -D__ANDROID_API__=26 -fPIC \
      no-shared no-apps no-docs no-tests no-ui-console no-engine no-dso \
      no-comp no-ssl3 no-tls1 no-tls1_1 \
      --prefix="$salida" --openssldir="$salida/ssl"
    make -j"$(nproc)" build_generated libcrypto.a
  )
  cp "$compilacion/libcrypto.a" "$salida/lib/libcrypto.a"
  cp -R "$SRC/include/openssl" "$salida/include/"
  cp -R "$compilacion/include/openssl/." "$salida/include/openssl/"
  test -s "$salida/lib/libcrypto.a"
done

echo "OK: OpenSSL estático generado en $DESTINO"
