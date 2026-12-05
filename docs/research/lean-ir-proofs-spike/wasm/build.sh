#!/usr/bin/env bash
# Freestanding wasm32 build of the Lean-generated verifier C plus the spike runtime and glue.
#
# Usage: build.sh <Core.c> <out.wasm>
# Env:   CLANG (default clang), LLVM_BIN (dir with llvm-nm and llvm-objdump; default /usr/lib/llvm-19/bin),
#        LEAN_INCLUDE (toolchain include dir: contains lean/lean.h), EXTRA_CFLAGS / EXTRA_EXPORTS (test and
#        measurement builds only; the shipped module is built without them).
#
# Checks (fail the build):
#   - the only undefined symbols of the Lean C object are lean_apply_N (dead code; live uses fail at link) or defined by runtime.o/glue.o;
#   - no symbol from libgmp, libleanrt or Init's objects is linked (only our three objects are passed to the linker);
#   - the final module contains no bulk-memory instruction (memory.copy / memory.fill).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
CORE_C="$1"; OUT="$2"
CLANG="${CLANG:-clang}"
LLVM_BIN="${LLVM_BIN:-/usr/lib/llvm-19/bin}"
LEAN_INCLUDE="${LEAN_INCLUDE:?set LEAN_INCLUDE to the toolchain include dir (contains lean/lean.h)}"
RES="$("$CLANG" -print-resource-dir)"
BUILD="$(mktemp -d)"
trap 'rm -rf "$BUILD"' EXIT
# -I (not -isystem) for the shim so that shim/lean/config.h and version.h shadow the toolchain's own
# (the toolchain config.h enables mimalloc). -mno-bulk-memory keeps copies as byte loops (per-byte fuel).
CFLAGS=(--target=wasm32-unknown-unknown -mno-bulk-memory -Os -ffreestanding -nostdinc
        -isystem "$RES/include" -I "$HERE/shim" -I "$LEAN_INCLUDE" ${EXTRA_CFLAGS:-})
# runtime.c must not let clang turn its byte loops into calls to memcpy/memset (it defines them).
"$CLANG" "${CFLAGS[@]}" -fno-builtin -c "$HERE/runtime.c" -o "$BUILD/runtime.o"
"$CLANG" "${CFLAGS[@]}" -c "$HERE/glue.c" -o "$BUILD/glue.o"
"$CLANG" "${CFLAGS[@]}" -c "$CORE_C" -o "$BUILD/core.o"

# Undefined-symbol check on the Lean object. lean_apply_N is referenced by the emitted match alternatives and
# removed by the optimiser (dead code). Any LIVE use is still an undefined symbol at the link step, because
# wasm-ld does not allow undefined symbols (no --allow-undefined).
KNOWN_DEAD_RE="^lean_apply_[0-9]+$"
DEFINED="$({ "$LLVM_BIN/llvm-nm" --defined-only "$BUILD/runtime.o" "$BUILD/glue.o"; } | awk '{print $NF}' | sort -u)"
UNDEF="$("$LLVM_BIN/llvm-nm" -u "$BUILD/core.o" | awk '{print $NF}' | sort -u)"
for s in $UNDEF; do
  if ! grep -qx "$s" <<<"$DEFINED" && ! [[ "$s" =~ $KNOWN_DEAD_RE ]]; then
    echo "build.sh: undefined symbol not provided by the runtime: $s" >&2; exit 1
  fi
done
if "$LLVM_BIN/llvm-nm" "$BUILD"/*.o | grep -qi "gmp"; then echo "build.sh: GMP symbol present" >&2; exit 1; fi

"$CLANG" --target=wasm32-unknown-unknown -mno-bulk-memory -nostdlib -fuse-ld=lld \
  -Wl,--no-entry -Wl,--gc-sections -Wl,--strip-all -Wl,--stack-first \
  -Wl,--export=opencdr_input -Wl,--export=opencdr_verify ${EXTRA_EXPORTS:-} \
  -Wl,--initial-memory=917504 -Wl,--max-memory=917504 -Wl,-z,stack-size=65536 \
  "$BUILD/runtime.o" "$BUILD/glue.o" "$BUILD/core.o" -o "$OUT"

if "$LLVM_BIN/llvm-objdump" -d "$OUT" | grep -qE "memory\.(copy|fill)"; then
  echo "build.sh: bulk-memory instruction in the module" >&2; exit 1
fi
echo "build.sh: ok: $OUT"
