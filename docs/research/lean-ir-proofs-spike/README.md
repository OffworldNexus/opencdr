# Proof spike for the IR verifier: pure Lean (option B) and Charon/Aeneas (option A)

Research evidence for [`../lean-ir-proofs.md`](../lean-ir-proofs.md). Nothing here is shipped. Every script writes only under its work directory (`WORK`), and every toolchain home (`ELAN_HOME`, `RUSTUP_HOME`, `CARGO_HOME`, `OPAMROOT`) is forced to a directory under `WORK`.

## Contents

| Path | Option | What |
|---|---|---|
| `lean-toy/Verify/Core.lean` | B | Pure Lean verifier for the toy IR, with the bound theorems `verify_bounded` and `count_lt` (no `sorry`). |
| `lean-toy/Verify/KernelCases.lean` | B | Eight `rfl` examples evaluated by the Lean kernel. Independent of the C emitter and the runtime. |
| `lean-toy/Main.lean` | B | Native reference binary (same emitter, so not an independent oracle). |
| `wasm/runtime.c`, `wasm/glue.c` | B | Freestanding runtime and guest ABI. Line count is a lower bound, not a fixed size. |
| `wasm/build.sh` | B | clang `wasm32` build with `-mno-bulk-memory`, `--stack-first`, and link-time artifact checks. |
| `wasm/cases.mjs` | B | Differential test (V8, fresh instance per document); optional allocator tests and arena measurement. |
| `wt-host/` | B | Rust host on wasmtime `=51.0.1`: fuel, memory limiter, bulk memory off, trap mapping, fresh instance per document. |
| `run-wasm.sh` | B | Runs all of the above in order. |
| `rust-toy/` | A | The same toy as restricted Rust (`no_std`, `forbid(unsafe_code)`). |
| `run.sh` | A | Charon → Aeneas → Lean at the pinned commits, and the translation of `rust-toy/`. |

## Pins

| Component | Pin | Note |
|---|---|---|
| Lean | `leanprover/lean4:v4.36.0` (`lean-toy/lean-toolchain`) | release tarball from `releases.lean-lang.org`; **no hash pin yet** |
| clang / wasm-ld / llvm-nm / llvm-objdump | Debian clang 19.1.7 and LLVM 19 (`/usr/bin/clang`, `/usr/lib/llvm-19/bin`) | the Lean toolchain's clang 23 has no `wasm32` resource headers; pin by hash before shipping |
| Build flags | `-Os -ffreestanding -nostdinc -mno-bulk-memory` (all files); `-fno-builtin` (`runtime.c`); link: `--no-entry --gc-sections --strip-all --stack-first --initial-memory=917504 --max-memory=917504 -z stack-size=65536` | defined in `wasm/build.sh`; must be pinned with the compiler |
| Shim headers | `wasm/shim/lean/config.h`, `lean/version.h`, `math.h`, `stdlib.h`, `string.h` | override the toolchain's `config.h` (which enables mimalloc) and provide only what `lean.h` reads |
| Node | v26.14.0 (V8) | differential test only |
| wasmtime | `=51.0.1` (`wt-host/Cargo.toml`, `default-features = false`) | `ittapi` (GPL) and `option-ext` (MPL) are excluded by the feature choice |
| Charon | `e24d723784bbaf54f33165d3b50ef1fe056de168` (pinned by Aeneas) | `run.sh` default |
| Aeneas | `7d2dc3990a5947c7769da8ef5e16c028fc49b592` | `run.sh` |
| Rust | `nightly-2026-11-25` (Charon); `stable` (wt-host) | `run.sh` and `run-wasm.sh` |

## Run

```bash
cd docs/research/lean-ir-proofs-spike
WORK=$HOME/.cache/opencdr-lean-wasm bash run-wasm.sh   # option B: Lean ~3 GB, Rust stable, wasmtime build (~3 min cold)
WORK=$HOME/.cache/opencdr-lean-spike bash run.sh       # option A: ~25 min cold; ~3 GB Lean, ~2 GB Rust, ~7 GB Mathlib cache
```

`run-wasm.sh` needs `elan`, `clang`, `node`, `cargo`/`rustup`. `run.sh` also needs `git`, `curl`, `make`, a C compiler, and network access to GitHub and `gmplib.org`.

## Results (2026-12-05, one machine, one run each)

**Option B (`run-wasm.sh`):**
- Shipped module: **7,164 bytes**, `sha256` `afb574d7…` (two builds identical), **0 imports**, exports `memory`, `opencdr_input`, `opencdr_verify`.
- Kernel-evaluated examples: 8 of 8 pass (Lean kernel, no emitter).
- Differential test against the native binary, fresh instance per document: **16/16 agree** (includes four hostile headers, a 64 KiB document and an oversize input).
- Allocator tests (test build): 5 hostile requests trap (`0xFFFFFFFF`, `calloc(2^31, 4)`, one byte over the arena, and `lean_alloc_object(0xFFFFFFFC)` and `lean_alloc_small_object_core(0xFFFFFFFC)`); 1 normal request succeeds. **6/6.**
- Arena: **65,616 bytes** bumped at most over the 16 documents, with a fresh instance per document. The peak comes from the 64 KiB input array. The arena is 262,144 bytes. This is a measured maximum over these cases, not a proof of fit.
- wasmtime 51.0.1 (fresh instance, fuel on, bulk memory off, memory limiter at 917,504 bytes): `valid2` 2,564 fuel; `badTag` 1,785; `empty` 422; `tooMany` 1,274; `headerFF` 1,251; `max1024` 535,026; a 64 KiB document 1,614,064. All 16 documents agree with the V8 outcomes. With a budget of 50,000, `max1024` is a **host-rejected guest trap** (`all fuel consumed`), and a budget of 100 does the same for `valid2`. The oversize input is a host-level rejection. The process does not abort.

**Option A (`run.sh`):** Charon `e24d723` built in 6 min 17 s; Aeneas `7d2dc39` built against it; the toy translated to `ToyIr.lean` (10,012 bytes). No T2 proof was written.

## Go/no-go steps

Option B (primary):
1. `run-wasm.sh` passes on a second machine.
2. Kernel-evaluated examples for every T1–T4 case (done for eight verifier cases; T1, T3, T4 statements not yet written).
3. Coverage-guided differential fuzzing, wasm vs native, with the native build forced to trap on bignum paths (not done).
4. A reference implementation written from the frame spec and reviewed independently. The Rust toy is **not** one: its precedence differs (for example, `[1,0,0,0,9]` is `BadTag` in Rust and `truncated` in Lean). Not done.
5. Artifact check rejecting `lean_nat_*` calls with literals ≥ 2^31 and any `UInt32.toNat` on unbounded values in the emitted C (not implemented).
6. Runtime sized from the real range-table representation of the T4 allow-list (not done; the spike has no range table).
7. T1 (`SafeIR`), T3 (encode) and the T4 decoder proofs (not written).
8. `make proofs` checks: no `__gmp` symbol, no libgmp/libleanrt/Init object in the link, no bulk-memory instruction, and the import list. Existing: `build.sh` greps `llvm-nm` output of the three objects (`runtime.o`, `glue.o`, `core.o`) for `gmp`, rejects undefined symbols other than `lean_apply_N`, and rejects bulk-memory instructions. Not implemented: the link-object list check, the libleanrt/Init check, and the import-list check as a gate.

Option A (fallback, only if triggered): T2 over the pinned-pair translation; the `from_le_bytes` external must be replaced by a reviewed model or avoided first.
