#!/usr/bin/env bash
# Research probe for #107: builds the libjpeg-turbo 3.2.1 probe guest (not shipped).
# Usage: WORK=<scratch dir> build.sh fetch|extract|lib NAME CFLAGS|guest NAME LIBNAME CFLAGS|native
# Trust on first use: tarballs are checked against the pins below, not against an upstream signature.
# Runs wasi-sdk clang, cmake and make unsandboxed on this host. The wasm is run only under V8 and
# wasmtime, instantiated with an empty import object after a zero-import check.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=${WORK:?set WORK to a scratch directory}
SDK=$WORK/sdk
SRC=$WORK/src/libjpeg-turbo-3.2.1
SDK_SHA=b761e3a0721dbae9c09a0059e5fdb2bf917d1b4a8a7b430fb3b5aafb0984b2c4
JPEG_SHA=6f5819c51649bce2571a23b1b0cd41eae2f57fc3f8908c7ec9e7047efb65ca13
LIBFLAGS="-DWITH_SIMD=0 -DENABLE_STATIC=1 -DENABLE_SHARED=0 -DWITH_TURBOJPEG=0 -DWITH_TOOLS=0 -DWITH_TESTS=0 -DWITH_ARITH_DEC=1 -DWITH_ARITH_ENC=1"
step=${1:?step}; shift
case $step in
fetch)
  mkdir -p "$WORK/dl" && cd "$WORK/dl"
  curl -fsSL -o wasi-sdk.tar.gz https://github.com/WebAssembly/wasi-sdk/releases/download/wasi-sdk-34/wasi-sdk-34.0-x86_64-linux.tar.gz
  curl -fsSL -o jpeg.tar.gz https://github.com/libjpeg-turbo/libjpeg-turbo/archive/refs/tags/3.2.1.tar.gz
  echo "$SDK_SHA  wasi-sdk.tar.gz" | sha256sum -c -
  echo "$JPEG_SHA  jpeg.tar.gz" | sha256sum -c -
  ;;
extract)
  mkdir -p "$SDK" "$WORK/src"
  tar -xzf "$WORK/dl/wasi-sdk.tar.gz" -C "$SDK" --strip-components=1
  tar -xzf "$WORK/dl/jpeg.tar.gz" -C "$WORK/src"
  ;;
lib)  # lib NAME CFLAGS: static libjpeg.a for wasm32-wasip1 in $WORK/build-NAME
  mkdir -p "$WORK/build-$1" && cd "$WORK/build-$1"
  cmake -G "Unix Makefiles" -DCMAKE_TOOLCHAIN_FILE="$SDK/share/cmake/wasi-sdk-p1.cmake" \
    -DWASI_SDK_PREFIX="$SDK" -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_FLAGS="$2" $LIBFLAGS "$SRC" > cmake.log 2>&1
  make -j2 jpeg-static > make.log 2>&1
  ;;
guest)  # guest NAME LIBNAME CFLAGS: $WORK/guest-NAME/jpeg_guest.wasm
  out=$WORK/guest-$1; lib=$WORK/build-$2; cflags=$3
  mkdir -p "$out"
  CC="$SDK/bin/clang --target=wasm32-wasip1 --sysroot=$SDK/share/wasi-sysroot"
  $CC $cflags -I"$SRC/src" -I"$lib" -c "$HERE/guest.c" -o "$out/guest.o"
  $CC $cflags -c "$HERE/stubs.c" -o "$out/stubs.o"
  $CC $cflags -mexec-model=reactor "$out/guest.o" "$out/stubs.o" "$lib/libjpeg.a" -o "$out/jpeg_guest.wasm" \
    -Wl,--no-entry -Wl,--gc-sections -Wl,--max-memory=268435456 -Wl,--allow-multiple-definition \
    -Wl,--export-if-defined=guest_encode -Wl,--export-if-defined=guest_decode_self \
    -Wl,--export-if-defined=guest_out_ptr -Wl,--export-if-defined=guest_out_len \
    -Wl,--export-if-defined=guest_msg_code
  ;;
native)  # native reference: libjpeg with WITH_SIMD=0, -O2, system cc
  mkdir -p "$WORK/build-native" && cd "$WORK/build-native"
  cmake -DCMAKE_C_FLAGS="-O2" $LIBFLAGS "$SRC" > cmake.log 2>&1
  make -j2 jpeg-static > make.log 2>&1
  cc -O2 -I"$SRC/src" -I"$WORK/build-native" "$HERE/guest.c" -o "$WORK/native-enc" "$WORK/build-native/libjpeg.a" -lm
  ;;
*) echo "unknown step: $step" >&2; exit 2 ;;
esac
