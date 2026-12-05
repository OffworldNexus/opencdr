# Lean proofs for the IR verifier: pure Lean vs Charon/Aeneas vs hand model
- Node: #84 - Author: researcher - Date: 2026-12-05

> **Status:** research input for the proof architecture (`architect`). Nothing here is a design decision. Owner direction (comment on #2, Q2 and Q3): **pure Lean is the primary candidate**; Charon/Aeneas is the fallback; a hand model is the last resort.

## TL;DR
- **Recommendation: option B, pure Lean verifier, compiled Lean → C → freestanding `wasm32`.** The proof covers the Lean definitions that are compiled. The link to the shipped wasm is the trusted emitter plus checks, not a proof. Nothing in this note claims more.
- **Feasibility verdict: FEASIBLE WITH CAVEATS.** The toy verifier builds to a **7,164-byte module with 0 imports**, passes **8 kernel-evaluated examples**, agrees with the native binary on **16 of 16** differential cases, and has measured fuel under wasmtime. The bound theorems are proved with the standard axioms only.
- **Owner-decision items** (details in [Owner-level choices](#owner-level-choices)):
  1. The Lean C emitter, `lean.h` inline code, the shim headers and the build flags are **trusted**. The differential oracle shares them, so it cannot catch an emitter or `lean.h` semantic bug. The independent oracle is the kernel-evaluated examples, plus a separately written reference implementation that is not yet written.
  2. **We own a freestanding runtime.** It is at least 175 lines (`runtime.c` + `glue.c`, measured) and grows with the real object set. It is not a fixed size.
  3. **A restricted Lean subset** (see [Lean verifier subset](#lean-verifier-subset)). It is partly enforced by the linker and partly by review.
  4. **T1 (`SafeIR`), T3 (canonical encoding) and T4 (metadata text) are not proved.** Only the bound theorems for the toy are.
  5. **Toolchain pins are not hash-pinned**, and the reproducibility check ran on one machine.
- **Fallback: option A, Charon → Aeneas → Lean, on the pinned pair.** The pinned pair translates the toy, but Aeneas needs Mathlib (7.0 GB checkout) and the trust base is larger. No T2 proof exists for A. The fallback chain and its triggers are in [Owner-level choices](#owner-level-choices), item 7.
- **Last resort: option C, hand model plus testing.** It does not connect proofs to the shipped code.

## Developer Experience Implications
- **Fewest words for the developer:** a verifier is a Lean function plus a glue file. `make proofs` (not yet implemented) would check the theorems, the axioms and the artifact. A frame change that breaks a theorem names the declaration.
- **Safest default:** the subset in [Lean verifier subset](#lean-verifier-subset) is the default. The linker rejects live calls to unsupported runtime functions, and the rest is reviewed. The artifact check for `Nat` and `UInt32` values is go/no-go item 5 and is not implemented.
- **Budget words:** the caps are literal constants (`maxFrames`, the 64 KiB input buffer, the 256 KiB arena). Fuel measured under wasmtime gives a per-document work number for `resource-budgets`.
- **Not the developer's problem:** toolchain pins (Lean `v4.36.0`, clang, LLVM) will be installed by `make setup` (not yet written). Python and Node users never see Lean.

## Method and scope
- **Question:** how a Lean 4 proof links to the shipped IR verifier. `crates/` does not exist yet. Context read: [guest-abi](guest-abi.md) (bare core wasm), [ARCHITECTURE.md](../../ARCHITECTURE.md) §2–§4 and §6, `.opencode/skills/ir-contract/SKILL.md`, `docs/knowledge/LESSONS.md`.
- **Sources** (retrieved 2026-12-05):
  - Lean standard axioms (four; `native_decide` creates bespoke axioms): <https://lean-lang.org/doc/reference/latest/Axioms/>. Releases: <https://releases.lean-lang.org/>.
  - Lean `v4.36.0`, checked with `curl` (HTTP 200): [`src/CMakeLists.txt`](https://raw.githubusercontent.com/leanprover/lean4/v4.36.0/src/CMakeLists.txt), [`src/include/lean/lean.h`](https://raw.githubusercontent.com/leanprover/lean4/v4.36.0/src/include/lean/lean.h), [`LICENSE`](https://raw.githubusercontent.com/leanprover/lean4/v4.36.0/LICENSE).
  - LLVM licence, fetched (HTTP 200): <https://raw.githubusercontent.com/llvm/llvm-project/main/llvm/LICENSE.TXT>. wasmtime `v51.0.1` licence, fetched (HTTP 200): <https://raw.githubusercontent.com/bytecodealliance/wasmtime/v51.0.1/LICENSE>.
  - Aeneas: <https://github.com/AeneasVerif/aeneas> (README, `documentation/aeneas-overview.md`, `backends/lean/lakefile.lean`, `backends/lean/Aeneas/Std/Range.lean`, `charon-pin`). Charon: <https://github.com/AeneasVerif/charon>.
  - SymCrypt Aeneas/Lean report (draft, September 2026): <https://arxiv.org/html/2609.15648>. Microsoft Research blog, 2026-07-13: <https://www.microsoft.com/en-us/research/blog/verifying-rust-cryptography-in-symcrypt-from-standards-to-code/>. hax 0.4 (Charon + Aeneas Lean backend): <https://github.com/cryspen/hax>.
  - Unicode 18.0.0, pinned (HTTP 200): [UnicodeData.txt](https://www.unicode.org/Public/18.0.0/ucd/UnicodeData.txt), [DerivedNormalizationProps.txt](https://www.unicode.org/Public/18.0.0/ucd/DerivedNormalizationProps.txt), [DerivedCoreProperties.txt](https://www.unicode.org/Public/18.0.0/ucd/DerivedCoreProperties.txt), [PropList.txt](https://www.unicode.org/Public/18.0.0/ucd/PropList.txt). Stability policy: <https://www.unicode.org/policies/stability_policy.html>. Licence: <https://www.unicode.org/license.txt> (Unicode License v3, SPDX `Unicode-3.0`).
- **Spike:** [`lean-ir-proofs-spike/`](lean-ir-proofs-spike/README.md). Results and commands are there. Nothing is built into the repo.
- **Not done:** no T1, T3 or T4 proof; no hash-pinned toolchain; no second-machine run; no coverage-guided fuzzing; no range-table build; no T2 proof over the Aeneas output.

## The four theorems (per IR version)

Statements are sketches; names depend on the final code. `Err(Reject)` is an accepted outcome in both options.

| # | Statement (sketch) | What it protects | Option B (primary) | Option A (fallback) |
|---|---|---|---|---|
| **T2** | `verify` is total, and `∀ input n, verify input = .ok n → n ≤ maxFrames` | No hang; bounded loop work; **panic-freedom** | Totality by construction (structural recursion, kernel-checked). **Bound proved** (`verify_bounded`). Panic-freedom of the compiled code: subset plus link-time checks. Arena fit: **not proved** (see [Runtime and trusted base](#runtime-and-trusted-base) and [What Option B cannot prove](#what-option-b-cannot-prove)) | Translated statement `∃ r, verify input = .ok r` (Aeneas `fail` covers panic, overflow and out-of-bounds, `div` covers hang), with the step bound. **Not proved** |
| **T1** | `verify input = .ok (.ok ir) → SafeIR ir` | The encoder sees only `SafeIR` | Not written. `SafeIR` is a spec gap | Same shape |
| **T3** | `verify input = .ok (.ok ir) → encode ir = .ok input` | Canonicity | Not written | Not written |
| **T4** | `verify input = .ok (.ok ir) → ∀ s ∈ metadataText ir, allowed s` | Metadata text inside the allow-list | Not written. Needs a UTF-8 decoder over `ByteArray` and the range table | Same, over Aeneas output |

What is proved, precisely, for the toy (`lean-toy/Verify/Core.lean`):
- `verify_bounded`: an accepted count is at most `maxFrames`. It is over Lean's unbounded `Nat`.
- `count_lt`: the count computed from the four header bytes is below 2^24, so below the wasm32 limit of 2^31. This is **proved**.
- Every other `Nat` in the code (frame positions) is bounded by `input.size`, which the glue caps at 64 KiB. That bound is **argued from the glue**, not proved in Lean.

**Overflow and wasm32 words.** On wasm32, Lean's small `Nat` is limited to 2^31 − 1 (`LEAN_MAX_SMALL_NAT = SIZE_MAX >> 1` in `lean.h`). Larger values take the bignum path, which the runtime traps. `UInt32.toNat` on values ≥ 2^31 goes through `lean_uint32_to_nat` → `lean_usize_to_nat` → `lean_big_usize_to_nat`, which traps (both in `lean.h`, checked). The real IR has `u32` widths and heights, so any `u32` field ≥ 2^31 reaches that path. The toy avoids it by construction (`count_lt`). A **trap on this path is a host-level "rejected: out of range", not a typed `Reject` from the verifier.** A typed rejection needs the subset rule below and a value check in Lean.

```mermaid
flowchart LR
  lean["Verify.Core<br/>(subset; bound theorems)"] --> kern["KernelCases<br/>kernel-evaluated examples"]
  lean --> c["lean -c → Core.c<br/>(emitter TRUSTED)"]
  c --> wasm["clang wasm32 + runtime.c + glue.c<br/>(trusted; flags pinned)"]
  wasm --> host["wasmtime host<br/>fuel, limiter, fresh instance"]
  wasm -. "artifact checks, differential vs native (same emitter)" .- lean
  kern -. "independent of emitter" .- lean
```

## Options compared

| Aspect | **B. Pure Lean → C → wasm** (primary) | **A. Charon → Aeneas → Lean** (fallback) | **C. Hand model + testing** (last resort) |
|---|---|---|---|
| Verifier language | Lean | Rust, restricted subset | Rust; Lean model separate |
| What the proof covers | The Lean definitions that the emitter compiles. The link to the wasm is the trusted emitter, `lean.h`, the shim headers, the build flags, and the runtime, plus checks | The Lean translation of the Rust source at the pins; the link to the wasm is rustc and LLVM, plus the differential test | The model only; the link to the code is testing |
| Translation steps in the trust base | 1 (`lean -c`) and clang | 2 (Charon, Aeneas), `Std` models, axiomatised intrinsics | 0, but no link to the code |
| Runtime we trust | Ours: 175+ lines of C, plus the inline parts of `lean.h` | Rust `no_std` core; no runtime shim | Rust `std` |
| Mathlib | Not needed | Required (`Aeneas/Std` imports Linarith; 7.0 GB checkout) | Not needed |
| Toolchain size | Lean 4.36.0 3.1 GB; clang and LLVM 19 (system) | Lean 3.1 GB + Mathlib + OCaml 5.3 switch + Charon nightly | Lean 3.1 GB |
| Build time (measured) | not timed in the final pass (Lean toy, wasm build, C emission) | Charon 6 min 17 s (cold, pinned); Aeneas build and translation not timed in the final pass; translated `lake build` 1 min 3 s (cache present) | not timed |
| Module (measured) | 7,164 bytes; 0 imports; memory fixed at 896 KiB | not built | — |
| Fuel under wasmtime (measured) | 1,024 frames ≈ 535 k fuel | not measured | — |
| Main unknowns | Arena fit; the T1/T3/T4 statements; range tables; streaming ABI | Translator coverage (`return` in loops refused; `from_le_bytes` unmodelled); CI cost | Differential coverage |

## Option B in detail: pure Lean (primary)

### Feasibility evidence (measured)
- **Build chain.** `lean -c` emits `Core.c` (31,910 bytes for the toy, byte-stable on rebuild). `clang --target=wasm32 -mno-bulk-memory -Os -ffreestanding -nostdinc` compiles it with `lean.h` and the shim headers. Shim headers replace the toolchain's `config.h` (which enables mimalloc), `version.h`, `math.h` (builtins only), `stdlib.h`, `string.h`.
- **Link.** `wasm-ld --stack-first --gc-sections --strip-all --initial-memory = --max-memory = 917504`. The three objects are `runtime.o`, `glue.o` and `core.o`; no archive is passed. `build.sh` fails on any undefined symbol of `core.o` that the runtime does not define, except `lean_apply_N`. That exception is safe because wasm-ld rejects undefined symbols that are live, so a live `lean_apply_N` cannot link. `build.sh` also fails on any `memory.copy` or `memory.fill`.
- **Module.** 7,164 bytes; `WebAssembly.Module.imports` is `[]`; exports are `memory`, `opencdr_input` (a 64 KiB input buffer) and `opencdr_verify(len)`. Outcomes: `n ≥ 0` accepted; `-1 - tag` for the five `Reject` tags; `-1000` for an input larger than the buffer (host-level).
- **Kernel examples** (`Verify/KernelCases.lean`): eight `rfl` examples, one per verifier outcome class and the hostile headers. All pass.
- **Differential test** (`wasm/cases.mjs`, V8, fresh instance per document): 16/16 agree with the native Lean binary. The cases include four hostile headers, a 64 KiB document and an oversize input. **This oracle shares the emitter and `lean.h` with the wasm, so it catches target-dependent divergence only.**
- **A defect the differential test found.** The first version of `verify` combined the four header bytes as `Nat` and trapped on any header of 2^31 or more: the bignum path on wasm32. Native returned `tooMany`. The fix rejects a non-zero top byte before any arithmetic, and `count_lt` proves the rest. The proof covered Lean's semantics, not the wasm32 word size.
- **Tail calls.** The `frames` loop compiles to `goto` (11 labels in the first build), so 1,024 frames do not grow the C stack. Stack overflow is not exercised. The `--stack-first` layout is expected to trap on overflow (not yet tested), instead of corrupting the arena.
- **Fuel** (wasmtime 51.0.1, fresh instance, bulk memory disabled in the engine, memory limiter at 917,504 bytes): the same 16 documents give the same outcomes as V8. Fuel: `valid2` 2,564; `badTag` 1,785; `empty` 422; `tooMany` 1,274; `headerFF` 1,251; `max1024` 535,026; a 64 KiB document 1,614,064. About 520 fuel per frame. With a budget of 50,000 the 1,024-frame document, and with a budget of 100 the valid document, are host-rejected traps, and the process continues.

### Runtime and trusted base
- **Memory.** One static arena of 256 KiB (`HEAP_BYTES`), first-fit reuse, no coalescing. `malloc` and `calloc` are overflow-checked (`__builtin_add_overflow` and `__builtin_mul_overflow`), and a request larger than the arena, or one that cannot fit, traps. `lean_alloc_object` and `lean_alloc_small_object_core` trap on any size above the arena before adding the header. The test build confirms that a `0xFFFFFFFF` request, a `calloc(2^31, 4)`, a request one byte over the arena, and `lean_alloc_object(0xFFFFFFFC)` and `lean_alloc_small_object_core(0xFFFFFFFC)` all trap. **The lean.h inline size products** (`sizeof` plus `elem_size × capacity` in `lean_alloc_sarray` and `lean_alloc_array`) are **not** checked by the runtime. The subset rule that bans input-sized allocation (review only) is what covers them.
- **Arena fit: not proved.** The measured maximum is **65,616 bytes bumped** over the 16 documents, with a fresh instance per document. The peak is the 64 KiB input array. The arena is 262,144 bytes. There is no proof that every accepted input fits; that is a go/no-go item.
- **Recursion.** `dec_children_and_free` recurses over constructor children. It traps past a depth of 64 (`MAX_DEC_DEPTH`). The subset rule is that verifier data has depth below 64. A depth proof is still needed.
- **Object kinds.** The runtime handles constructors and scalar arrays. Closures, arrays, strings and thunks trap when freed. `lean_alloc_array` and the array and string allocators are not implemented. The runtime is therefore a lower bound for any verifier that needs them.
- **Traps.** Bignum paths, `lean_notify_assert`, closures and I/O trap. A trap is an `unreachable` instruction; the host maps it to a rejection and drops the instance.
- **Fresh instance per document.** The charter requires one VM per document, and the host uses a fresh instance for every document. The glue's `initialised` flag and the input buffer are per instance, so no state crosses documents. The arena is never reset and reused across documents.
- **Trusted base for B:** the Lean kernel (for proofs); Lean's front end and IR → C emitter; `lean.h` inline functions compiled into the module (constructor and array layout, `lean_nat_*` small-value paths, `lean_dec` and friends); the shim headers, which override toolchain headers; the clang and LLVM build flags (to be pinned with the compiler); our runtime and glue; the wasm engine and host.

### Memory, fuel and determinism
- **Determinism.** Pure code with no I/O, time, randomness or unordered iteration. `Core.c` is byte-stable on rebuild, and the wasm `sha256` is identical across two builds on this machine. Cross-machine reproducibility is not tested.
- **Fuel.** wasmtime charges per instruction. Bulk memory is disabled in the build (`-mno-bulk-memory`) and in the engine (`wasm_bulk_memory(false)`), so copies are byte loops and are charged per byte.
- **Engine.** V8 has no fuel, so V8 is only the differential-test oracle. The shipped host is wasmtime (owner direction: one native engine on every host).
- **Streaming.** The spike takes a whole buffer of up to 64 KiB. A streaming verifier needs host calls (`read`/`write`, guest-abi option A). That is untested.

### Lean verifier subset
The verifier stays inside this list. Each row says how it is checked: by the kernel, by the linker, by review, or by the build script. Nothing is checked by a grep alone.

| Rule | Why | Checked by |
|---|---|---|
| No `sorry`, `partial`, `unsafe`, `implemented_by`, `@[extern]`, `opaque` without a spec, `unsafeCast`, `ptrAddrUnsafe` | Escape from the kernel | review; `#print axioms` |
| No `native_decide`, `bv_decide`, `Lean.ofReduceBool`, `Lean.trustCompiler` | Bespoke axioms the proof does not audit (Lean reference, Axioms page) | `#print axioms` allow-list |
| Axioms exactly `propext`, `Classical.choice`, `Quot.sound` | The three standard axioms; `sorryAx` forbidden | `#print axioms` (`TrustBase` check, not yet written) |
| No `IO`, `ST`, `IO.Ref`, `Task`, `Thunk`, `dbg_trace`, `initialize`, `builtin_initialize` | Effects and runtime state | review; linker (no live `lean_io_*`) |
| No `panic!`, `assert!`, `unreachable!`, `a[i]!`, `get!`, `head!` | Panic paths are not in the runtime | linker (no live `lean_panic_fn`) |
| Indexing only with a proof (`a[i]'h`) or through `Option` | Total access | kernel |
| No `String`, `Char`, `Format`, `repr`, `toString`, `deriving Repr` | Their code lives in `Init`, which is not linked; `initialize_Init` is a stub | linker (`initialize_Init` is ours) |
| No `Float`; no `USize` or `UInt32` → `Nat` on values that may reach 2^31 (`UInt32.toNat` included) | `lean_uint32_to_nat` / `lean_big_usize_to_nat` trap on wasm32 | **not yet checked**: needs a bound lemma per conversion, or the artifact check below |
| `Nat` values below 2^31 (wasm32 small-`Nat` limit) | Bignum paths trap | `count_lt` proved for the header; other bounds argued |
| No `Array.mkEmpty`, `ByteArray.mkEmpty` or `Array.mkArray` sized from input-derived `Nat` unless bounded by a proved constant | Input-sized allocation can exhaust the arena | review; trap on exhaustion |
| Recursion structural on fuel or a decreasing index; tail calls only as loops; data depth below 64 | Termination by the kernel; bounded C stack and `dec` depth | kernel; `MAX_DEC_DEPTH` trap |
| Only the glue's `@[export]` names | Stable guest ABI | review |
| No closures on the verifier path | `lean_apply_N` is not in the runtime | linker (live use fails to link) |

**Artifact check not implemented.** A rule "reject `Nat` literals ≥ 2^31 and `UInt32.toNat` in the emitted C" is a go/no-go item.

**What the subset costs.** No `String`, `Repr`, `panic!` or `!` indexing, so every text check is a hand-written decoder over `ByteArray` (T4), and every error is a value (`Except`).

### What Option B cannot prove
- That `lean -c`, clang and wasm-ld produce machine code equal to the Lean definitions. The differential test shares the emitter, so it cannot see an emitter or `lean.h` bug. Only the kernel examples are independent of the emitter, and they cover eight inputs.
- That the runtime is correct, and that no trap is reached on accepted inputs (review, tests, and the arena-fit proof when written).
- That the Lean verifier matches the frame spec. The spec is in `ARCHITECTURE.md` §4 and the ir-contract skill, and it is not yet a formal statement. The Rust toy is not an independent reference (its error precedence differs from the Lean code).
- Wasmtime's correctness and its fuel accounting.
- Anything about the decoders or the encoder (separate claims).

## Option A in detail (fallback)

**Maturity (documented).** Charon is "beta software ... poorly documented, has a number of open bugs" (its README). Aeneas says its "most mature backends are Lean and HOL4". Its safe-subset limits: `return` inside nested loops and `break`/`continue` to outer loops are unsupported; instantiating a generic type with a mutable reference is unsupported; unsafe and concurrency are unsupported.

**Measured at the pins.** The pinned pair (Charon `e24d723` and Aeneas `7d2dc39`, both with `nightly-2026-11-25` for Charon) translated the toy to `ToyIr.lean` (10,012 bytes). Two measured limits: `return` inside a loop is refused, and `core.num.U32.from_le_bytes` is emitted as an **unknown external** that needs a hand-written model. The translated module built with Mathlib in 1 min 3 s (cache present). The Mathlib checkout was 7.0 GB (measured on the spike machine, 2026-12-05, one run).

**Trust base for A.** Charon and Aeneas at the pins; the extraction nightly (the proof is about its MIR, not the shipped binary); Aeneas `Std` models (Vec, slices, ranges, arithmetic), each a hand-written Lean definition whose match with real Rust is trusted; axiomatised intrinsics (SymCrypt needed `wrapping_neg`); any hand model (such as `from_le_bytes`); the theorem statements and `SafeIR`; rustc and LLVM for the shipped wasm (a different build from the extraction nightly); the Lean kernel; the wasm engine; the host.

**Rust subset (A only).** Avoid: `unsafe`; `Vec`, `String`, allocation; `return` inside any loop; chained iterators; `&mut` nested in references, or generic code instantiated with `&mut`; `wrapping_*`, `overflowing_*` and any intrinsic without a model; `v[i]`, `unwrap`, `expect`, division by non-constants; recursion over input depth; `dyn`, `impl Trait`, closures; `std::*` and `char`/`str` APIs; `as` narrowing; `from_le_bytes` without a model. Floats are not forbidden by ir-contract rule 6, which allows floats that are finite and inside a declared range; the verifier avoids them because no float support was checked in the translator. Plain `+ - *` are allowed: Aeneas models overflow as `fail`, and T2 must discharge each obligation. Whether `checked_*` and `try_from` are supported at the pin is **unverified**. Proofs must hold for 32-bit `usize` (wasm32) as well as 64-bit.

**Axiom allow-list (A and B alike).** Exactly `propext`, `Classical.choice`, `Quot.sound`. `sorryAx` and `Lean.ofReduceBool` are excluded, and so is any axiom an intrinsic model adds without review.

## Option C in detail (last resort)
A hand-written Lean model of the IR, T1–T4 proved on it, and the verifier tested against the model by differential testing on byte streams. It proves nothing about the shipped code. Choose C only with a written owner decision (owner item 7).

## Unicode and NFC: theorem T4

**Scope.** T4 covers **metadata text only**, as [ARCHITECTURE.md](../../ARCHITECTURE.md) §6 states it: valid NFC-normalised UTF-8, no controls, bidi, invisible/format, private-use, unassigned or noncharacter code points. ARCHITECTURE §6 applies the same code-point rules to `ToUnicode` maps, flattened form values and page text in later milestones. Those need their own statements.

**Lean side (option B).** Lean core's Unicode helpers (`String.validateUTF8`, `Char` predicates) live in `Init`, which is not linked. So the decoder is hand-written over `ByteArray`, and the allow-list is a literal range table checked by `decide`. Lean never reads a Unicode file.

**Allow-list options.**

| Option | What is needed | Cost | Risk |
|---|---|---|---|
| **U1. Full UCD tables** | general category, bidi, NFC quick-check, composition, as Lean tables | large generated data; an NFC algorithm to prove | version drift; table correctness is another trusted artifact |
| **U2. Committed range list (recommended)** | literal list of code-point ranges, checked by `decide` in Lean and by a Rust test | small; the reviewed artifact is the list | less expressive; new scripts need an ADR |
| **U3. ASCII-only metadata** | printable ASCII only | smallest trusted base | most real names rejected; owner call |

**U2 predicate.** A code point is on the list at version 18.0.0 only if all hold:
1. **Printable, by an explicit General_Category allow-set:** `Lu Ll Lt Lm Lo Nd Nl No Pc Pd Ps Pe Pi Pf Po Sm Sc Sk So`, plus U+0020 SPACE. Excluded: `Cn`, `Cc`, `Cf`, `Cs`, `Co`, `Zl`, `Zp`, `Z*` other than U+0020, and all marks `M*`.
2. **`ccc = 0`** (canonical combining class, field 3 of `UnicodeData.txt`).
3. **`NFC_QC = Yes`** (not `Maybe`, not `No`) in `DerivedNormalizationProps.txt`: the code point is never changed by NFC and never composes with a neighbour.
4. **Not `Default_Ignorable_Code_Point`** (`DerivedCoreProperties.txt`): excludes variation selectors and similar characters even when their category is allowed.
5. **Not `Bidi_Control` and not `Noncharacter_Code_Point`** (`PropList.txt`).

Items 2 and 3 together make NFC the identity on any string of listed code points, so verification needs no normalisation algorithm.

**Version drift.** The [Unicode Stability Policy](https://www.unicode.org/policies/stability_policy.html) states strong normalization stability: for a string made only of characters from version V, NFC under V equals NFC under any later version. It also says that once a character is assigned, its canonical combining class and decomposition do not change, and that an encoded character is never moved or removed. So a closed list of v18 characters that satisfy items 2 and 3 keeps NFC = identity in later versions. The policy does **not** freeze General_Category of an existing character, so the generator re-checks item 1 at each Unicode bump. New characters enter the list only through an ADR.

**Trust bridge.** The generator is trusted. It is a `uv run --no-project` Python script (not shipped) that reads the four pinned UCD 18.0.0 files (SHA-256 recorded in the spec) and CPython's `unicodedata` as a second source for `ccc`, decomposition and category. It writes the literal list, which is committed and reviewed by a person.

**Independent cross-check.** A Rust test, with dev-dependencies from a different library (`unicode-general-category` and `unicode-normalization`, or a separate parse of the UCD files), recomputes the predicate for all 0x110000 code points and asserts equality with the committed list.

**UTF-8 decoder (hand-written, covered by T4).** The decoder must reject:
- **Overlong forms:** leads `C0` and `C1`; `E0` with second byte below `A0`; `F0` with second byte below `90`.
- **Surrogates:** `ED` with second byte `A0` or above (U+D800–U+DFFF).
- **Above U+10FFFF:** `F4` with second byte above `8F`; leads `F5`–`FF`.
- **Malformed sequences:** stray continuation bytes; truncation at end of input.
- **Length caps:** maximum bytes and code points per string, declared as constants.
- **Round trip:** `decodeUtf8 bs = .ok cps → encodeUtf8 cps = bs`.

**Range table representation.** The table's size and its Lean representation (a `ByteArray` literal, packed `UInt32` pairs, or `Array` literal) decide which runtime functions are needed. None has been built. Go/no-go item 6.

## Toolchain and licences

Status key: **V** = verified from source, manifest or fetched text in this pass; **K** = from knowledge, not fetched; **U** = not audited.

| Component | Role | Licence | Status | Shipped? |
|---|---|---|---|---|
| Lean 4 `v4.36.0` (sources, `lean.h`) | proof checker, emitter | Apache-2.0 | V (LICENSE, `lean.h` header) | **Yes, as inlined code**: `lean.h` inline functions are compiled into the module, so an Apache-2.0 NOTICE entry is required |
| Lean `Init` (library) | Lean standard library | Apache-2.0 | V (same repository) | **Not linked** in the spike (`initialize_Init` is a stub). Any reference to an `Init` object would ship it |
| `lean.h` runtime out-of-line code (`libleanrt`) | runtime | Apache-2.0 | V (headers); the archive is **not** linked | **Not linked**: our `runtime.c` replaces it |
| clang and LLVM tools | wasm backend, linker, objdump | Apache-2.0 WITH LLVM-exceptions | V (LLVM LICENSE.TXT fetched) | no |
| wasm-ld | linker | part of LLVM | V (same) | no |
| wasmtime `=51.0.1` (`default-features = false`) | host (spike) | Apache-2.0 (LICENSE fetched; the exception clause not checked) | V (LICENSE), K (exception) | no (host) |
| elan | toolchain manager | MIT OR Apache-2.0 | V (`Cargo.toml`) | no |
| Mathlib, Batteries, Aesop, Plausible | Lean libraries (A only) | Apache-2.0 | V (LICENSE) | no |
| Charon `e24d723`; Aeneas `7d2dc39` | option A translation | Apache-2.0 | V (LICENSE) | no |
| Rust `nightly-2026-11-25` | Charon internals (A) | MIT OR Apache-2.0 | K | no |
| OCaml 5.3.0, opam 2.5.0 | Aeneas build (A) | LGPL-2.1 with linking exception; LGPL-2.1 | K | no |
| **GMP 6.3.0** (via `zarith`) | bignums for Aeneas (A) | **LGPL-3.0-or-later** (or GPL-2.0-or-later) | K | no (build only) |
| zarith, menhir, other OCaml deps (A) | Aeneas build | mixed; **menhir GPL-2.0** | K / U | no |
| Unicode 18.0.0 UCD | allow-list generator (T4) | Unicode License v3 (`Unicode-3.0`) | V (licence, files resolve) | no |
| CPython `unicodedata` | generator cross-check | PSF | K | no |

**Copyleft in shipped code.** None is known in the spike module. **The control is not yet a check.** The build passes only three objects to the linker, and the module has no imports. `build.sh` greps `llvm-nm` output of those three objects for `gmp`; that covers only those three objects. Nothing in the repository yet checks for `libleanrt` or `Init` objects in the link, or for the complete list of linked object files. Those checks are go/no-go item 8.

## Spike results

Environment: Linux 6.12 x86_64, 8 cores, 32 GB RAM, one machine, 2026-12-05. All toolchain homes are under the work directory.

| Check | Outcome |
|---|---|
| Lean verifier, `lake build verify` | builds; native run gives `ok 2`, `rejected 2`, `rejected 3` as expected |
| Bound theorems | `verify_bounded` and `count_lt` proved; `#print axioms` = `[propext, Classical.choice, Quot.sound]` |
| Kernel examples (`Verify.KernelCases`) | 8 of 8 `rfl` examples pass |
| Shipped module (`wasm/build.sh`) | 7,164 bytes; 0 imports; exports `memory`, `opencdr_input`, `opencdr_verify`; `sha256` `afb574d7…` (two builds identical); link-time checks pass |
| Differential test (`cases.mjs`) | 16 of 16 agree (fresh instance per document) |
| Allocator tests (test build) | 6 of 6 (five hostile requests trap; one normal request succeeds) |
| Arena (measurement build) | 65,616 bytes bumped at most over 16 documents (fresh instance each) |
| wasmtime host (`wt-host`) | fuel per case as in [Option B](#option-b-in-detail-pure-lean-primary); fuel-starved document host-rejected; oversize host-rejected; no process abort |
| Charon `e24d723` (pinned) | built in 6 min 17 s |
| Aeneas `7d2dc39` against it | built; `bin/aeneas` 56 MB |
| Aeneas translation (pinned pair), toy v2 | `ToyIr.lean` 10,012 bytes; warning: `from_le_bytes` unknown external |
| Aeneas translation, toy v1 (`return` in a loop) | refused |
| Translated `lake build` with Mathlib cache (A) | builds in 1 min 3 s; 9,117 cache files; `.lake` 7.3 GB |

**Not measured or not done:** a second machine; coverage-guided fuzzing; a bignum-forcing native build; a `u32` field ≥ 2^31 in a real verifier (the reasoning and the lean.h code are checked, the wasm case is not run); range-table builds; the streaming ABI; stack overflow; memory growth (the module never grows its memory, so the limiter is not exercised); out-of-memory in the guest (the allocator test covers the trap path directly).

## Owner-level choices

1. **Trusted base for B.** Accept: the Lean kernel; Lean's front end and IR → C emitter (**not verified**); `lean.h` inline code compiled into the module (constructor and array layout, `lean_nat_*` small paths, `lean_dec`); the shim headers; the clang and LLVM build flags; our runtime and glue (reviewed as code, trap-by-default); the wasm engine and host. Mitigations: kernel examples (independent), a separately written reference implementation (go/no-go 4), artifact checks (go/no-go 5 for `Nat`/`UInt32` values, go/no-go 8 for the link checks), and fuzzing against a native build forced to trap on bignums (go/no-go 3). **Recommend accepting** only together with those gates.
2. **Runtime ownership.** Ours (at least 175 lines, growing with the object set) versus Lean's `libleanrt` built with `USE_GMP=OFF` and a libc (not freestanding, and bigger). **Recommend ours**, with a size cap that triggers a review (item 7).
3. **Verifier subset.** The [subset](#lean-verifier-subset), with the unchecked rows (`UInt32.toNat`, input-sized allocation) fixed before the first real verifier. **Recommend accepting as written.**
4. **Statement ownership.** `SafeIR`, T1, T3 and T4 statements are written from the ir-contract rules and reviewed by someone other than the verifier's author. A wrong `SafeIR` makes T1 true and useless. **Recommend an independent reviewer** before any T1 claim.
5. **Toolchain pins.** Pin the Lean release tarball, clang and LLVM by hash in `make setup`; state reproducibility as one machine until a second one is tested. **Recommend pinning now.**
6. **Unicode.** U2 (committed range list, Lean `decide`, trusted generator with Rust cross-check), U1, or U3. **Recommend U2.**
7. **Fallback chain and triggers (measurable).** The decider is the owner, through a `kind:human` issue that `conductor` presents. Switch from B to A if any of these holds:
   - (i) an emitter or `lean.h` divergence is found by the kernel examples or the reference implementation, and no subset rule removes it within 5 working days;
   - (ii) the runtime plus glue exceed **500 lines** of trusted C, or the real verifier needs an object kind beyond constructors and scalar arrays;
   - (iii) the real verifier's wasm exceeds **1 MiB**, or a worst-case document (64 KiB input, 1,024 frames) uses more than **10 M fuel** (the spike's default per-document budget);
   - (iv) no independent oracle (kernel examples for T1–T4 plus a reference implementation) exists within **10 working days** of the first real verifier.
   
   A → C is viable only as a documented gap ("proof about the model, not the code") with a written owner decision. C is not a fallback for B that keeps the shipped-code link; the chain is B → A → C, and each step needs the decision.
8. **Mathlib and build-time licences.** Under B, Mathlib is not needed. Under A, accept Mathlib (Apache-2.0, multi-GB cache) and build-only LGPL/GPL OCaml tools, with a check that no GMP symbol reaches the artifact. **Recommend B without Mathlib.**
9. **Streaming and host ABI.** Whole-buffer is the only measured shape: two exports, no imports, about 535 k fuel for 1,024 frames, 65,616 bytes of arena at most in the measured cases. **Recommend whole-buffer for the first milestone**; streaming becomes its own ADR once an arena high-water mark is measured for it.
10. **Fuel budget and engine.** wasmtime fuel is per instruction and deterministic; V8 has none. **Recommend one engine (wasmtime) on every host**, a fresh instance per document, and a per-document fuel budget derived from `maxFrames` and the measured per-frame cost.

## Go/no-go step

**For B (primary), before the owner commits to it:**
1. `run-wasm.sh` passes on a second machine.
2. Kernel examples for T1, T3 and T4 cases; statements written from the ir-contract rules and reviewed independently.
3. Coverage-guided differential fuzzing, wasm vs a native build forced to trap on bignum paths.
4. A reference implementation written from the frame spec and reviewed independently (the Rust toy is not one).
5. Artifact check: reject `Nat` literals ≥ 2^31, and `UInt32.toNat` on values that may reach 2^31, in the emitted C.
6. The real T4 range table built in its final representation; the runtime sized from that build.
7. T1 and T3 proved on the Lean definitions; arena fit proved, or the measured bound recorded as an assumption.
8. `make proofs` checks: no `__gmp` symbol; no `libleanrt` or `Init` object in the link; no bulk-memory instruction; import list empty; axioms in the allow-list.

**For A (fallback, only if triggered):** a T2 proof over the pinned-pair translation; the `from_le_bytes` external replaced by a reviewed model or avoided.

## Uncertainty
- B's feasibility is shown for one toy frame format with two exports and no imports. The real verifier (five formats, UTF-8, allow-lists, metadata) is larger and untested.
- The fuel numbers are for one input family on one machine, and are instruction-count proxies, not a worst-case bound.
- The arena fit is measured, not proved. First-fit without coalescing has no worst-case analysis.
- The Lean emitter and `lean.h` are trusted and shared with the differential oracle.
- A was measured only on the toy. The Mathlib cost was measured once.
- The claim that linker rejects live `lean_apply_N` rests on wasm-ld's behaviour with `--gc-sections`; it was observed on this build, not proved.

## Related
- [guest-abi](guest-abi.md): the bare core wasm ABI the module follows (option A without imports).
- [ARCHITECTURE.md](../../ARCHITECTURE.md) §3 (security argument), §6 (metadata text and confusables).
- Skill `ir-contract` (frame rules T1–T3 must cover).
- Spike: [`lean-ir-proofs-spike/`](lean-ir-proofs-spike/README.md).
