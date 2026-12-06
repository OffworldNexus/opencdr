#!/usr/bin/env bash
# Lean-first feasibility spike: Lean -> C -> freestanding wasm32 (no imports), gated by
#   1. the kernel-evaluated examples (independent of the C emitter and the runtime),
#   2. the artifact checks in wasm/build.sh,
#   3. a differential test against the native Lean binary (same emitter: catches target divergence only),
#   4. allocator tests in a test-only build,
#   5. the arena high-water mark in a measurement-only build,
#   6. the shipped module under wasmtime: fuel, memory limiter, fresh instance, trap mapping.
# Everything is written under $WORK. No toolchain is installed outside it.
#
# Requires: elan (for leanprover/lean4:v4.36.0 in $ELAN_HOME), clang 19 + LLVM 19 tools, node >= 22, cargo.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="${WORK:-$HOME/.cache/opencdr-lean-wasm}"
export ELAN_HOME="$WORK/elan" RUSTUP_HOME="$WORK/rustup" CARGO_HOME="$WORK/cargo"
export CLANG="${CLANG:-clang}" LLVM_BIN="${LLVM_BIN:-/usr/lib/llvm-19/bin}"
mkdir -p "$WORK"

rm -rf "$WORK/lean-toy" && cp -r "$HERE/lean-toy" "$WORK/lean-toy"
cd "$WORK/lean-toy"
echo "== lean: build the verifier and the kernel-evaluated examples"
lake build verify
lake build Verify.KernelCases
export LEAN_INCLUDE="$(lean --print-prefix)/include"
CORE_C="$WORK/lean-toy/.lake/build/ir/Verify/Core.c"
NATIVE="$WORK/lean-toy/.lake/build/bin/verify"

echo "== wasm: shipped module"
bash "$HERE/wasm/build.sh" "$CORE_C" "$WORK/opencdr_verify.wasm"
sha256sum "$WORK/opencdr_verify.wasm"
node -e 'const m=new WebAssembly.Module(require("fs").readFileSync(process.argv[1]));
console.log("imports:", JSON.stringify(WebAssembly.Module.imports(m)));
console.log("exports:", JSON.stringify(WebAssembly.Module.exports(m).map(e=>e.name)));' "$WORK/opencdr_verify.wasm"

echo "== wasm: test build (allocator requests) and measurement build (arena high-water)"
EXTRA_CFLAGS="-DOPENCDR_TEST" EXTRA_EXPORTS="-Wl,--export=opencdr_test_alloc" \
  bash "$HERE/wasm/build.sh" "$CORE_C" "$WORK/test.wasm"
EXTRA_CFLAGS="-DOPENCDR_MEASURE" EXTRA_EXPORTS="-Wl,--export=opencdr_heap_used" \
  bash "$HERE/wasm/build.sh" "$CORE_C" "$WORK/measure.wasm"

echo "== differential test (fresh instance per document) and allocator tests"
node "$HERE/wasm/cases.mjs" "$WORK/opencdr_verify.wasm" "$NATIVE" "$WORK/test.wasm" "$WORK/measure.wasm"

echo "== wasmtime host: fuel, memory limiter, traps mapped to host rejections"
# RUSTUP_HOME and CARGO_HOME point into $WORK, so the stable toolchain for the host is installed there too.
rustup toolchain install stable --profile minimal --no-self-update
rustup default stable
rm -rf "$WORK/wt-host" && cp -r "$HERE/wt-host" "$WORK/wt-host"
CARGO_TARGET_DIR="$WORK/wt-target" cargo run --release --quiet --manifest-path "$WORK/wt-host/Cargo.toml" -- "$WORK/opencdr_verify.wasm"
