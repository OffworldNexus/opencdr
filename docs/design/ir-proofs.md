---
status: Accepted (amended by #181; strategist, 2026-12-06)
owner: architect
issue: "#86 (epic #83); amendment #181 (metadata field mask)"
---
# IR v1 proofs: spec, theorems, gate and fallback conditions

The detail behind [ADR-0004](../decisions/ADR-0004-ir-proofs.md). Users never see Lean. For a developer, two things change: the shipped verifier module comes with `make proofs` evidence, and a metadata field that fails the text predicate is dropped (`images-ir.md` §4.6, story IMG-4). There is no new user surface and no `TESTING_PLAN.md` change.

**Terms.**

- **Virama**: a sign of canonical combining class 9 that kills a consonant's vowel.
- **Isolate**: text between LRI, RLI or FSI and its PDI, laid out apart from its surroundings.
- **FSI resolution**: whether an FSI acts as LRI or RLI, which depends on the text after it.
- **`NFC_Quick_Check`**: a UCD property, `Yes`, `No` or `Maybe`. `Yes` code points never change under NFC.
- **Arena**: the verifier runtime's fixed heap.
- **High-water mark**: the most arena bytes in use at once.

## 1. Goals and requirements

Goal: state what the shipped verifier must satisfy, before any verifier proof, so that a wrong verifier cannot pass and a wrong spec is caught. Non-goals: the verifier (#87), the table generator (slice 2), and decoders, encoders or the host.

- **R1** `proofs/` builds with `lake build` (Lean `v4.36.0`). The spec modules never import a verifier, and `Abi.lean` never imports the spec.
- **R2** Each theorem of ADR-0004 decision 3 names the attack it rules out and its consumer. None restates another.
- **R3** Kernel cases show that the spec's decision procedure `safeIRb` accepts the minimal gray8, RGBA8 and RGBA16 streams. They also show it refuses every hostile case of `images-ir.md` §8. These become kernel-checked refusals of `SafeIR` once T4 is proved (slice 1).
- **R4** `lake build --wfail Gate` passes only with T1, T2, T4 and T5 proved, using the standard axioms.
- **R5** Each theorem and audit has a mutant that must break it (§5).
- **R6** Each fallback condition is a `key=value` line printed by `make proofs-measure` (§6).

## 2. Spec layout, slots and independence

```mermaid
flowchart LR
  wire["Wire.lean<br/>constants · LE fields"] --> abi["Abi.lean<br/>State · Window · VerifierAbi · run · Accepts"]
  tables["Tables.lean<br/>data shape"] --> text["Text.lean<br/>UTF-8 · rules by position · UAX #9 model"]
  wire --> spec["Spec.lean<br/>Profile · Doc · docOk · serialise · SafeIR"]
  text --> spec
  text --> bidi["Proofs/Bidi.lean"] --> thm
  abi --> thm["Theorems.lean"]
  spec --> thm
  thm --> cases["Cases.lean"]
  thm --> gate["Gate.lean"]
  ver["Verifier.lean (#87)"] -. "Wire, Tables, Abi only" .-> abi
```

- **`docOk`** reads straight from `images-ir.md` §4.4–§4.6. Every length is a function of (W, channels, depth): `rowBytes`, `bandRows`, `bandCount`, `bandLengths`. `Profile.layoutsFit` is discharged by `decide`, so a layout row wider than `BAND_BYTES` at `MAX_SIDE` fails to elaborate.
- **The text predicate** is position-wise. ZWJ looks one code point back. ZWNJ skips `T` (transparent) both ways. Isolates are a depth count, and canonical ordering compares neighbours. It is not a streaming automaton.
- **`parse` and `safeIRb`** read frames back laxly and compare `serialise` of the result with the input. They let the kernel evaluate negative cases. `safeIRb_iff` follows from `canonical`.

| Slot | v1 content | To extend | Re-proved | Kernel cases |
|---|---|---|---|---|
| Layout (channels × depth) | {gray, gray+alpha, RGB, RGBA} × {8, 16}, wire codes 1–8 final (ADR-0002 decision 2). The alpha twin is derived from the table (an RGB code whose code + 1 is RGBA at the same depth), kernel-checked to be exactly codes 1 and 5 | a row in `Profile.layouts` for an existing pair. A new channel count or depth edits `Channels` or `Depth` and needs an ADR | nothing | one minimal stream per row; twin cases |
| Colour space | enabled rows (code, minimum depth) `[(1, 8), (2, 8)]`; codes 3–8 reserved (ADR-0002 decision 3) and refused like any unknown code; `Params.ok` requires the layout's depth to meet the row's | a row in `colorSpaces`, an ADR and a new IR version | nothing | enabled, reserved and too-shallow cases; a 16-bit row under a test profile |
| Pages | `page_count` from 1 to 2³² − 1 (`Profile.pagesOk`), `> 1` only with the pages flag; declared in the first header, `0` in later ones (written by `serialise`); metadata follows the first header; one layout per document. In v1 since ADR-0002 decision 8 | a change to `pagesOk`, an ADR and a new IR version | nothing | two-page and twin-page cases under `Profile.v1` |
| Unicode tables | generated `Tables.v1` | regeneration, which makes a new IR version | nothing; T1, T2 and T5 hold for every well-formed table | unchanged |

For the amendment: 16-bit samples are little-endian, like every other IR field (ADR-0004 decision 8). Samples are opaque to the verifier, but encoders must agree on the byte order for byte identity.

### 2.1 Amendment #181: the metadata field mask

`VerifierParams` gains `meta_fields` (ADR-0002, #181 amendment). The delta, file by file; the verifier state and every other rule are unchanged.

| File | Change |
|---|---|
| `Abi.lean` | `def PARAMS_BYTES : Nat := 32`; `RawParams` gains `w3 : UInt64`; `RawParams.ofBytes b := ⟨…, UInt64.ofNat (field b 24 8)⟩`; docstrings say 32 bytes, four words |
| `Spec.lean` | `Params` gains `metaMask : Nat` (the wire's `meta_fields`; named apart from the `metaFields` table; bit `id − 1`: field `id` may appear). `Params.ok` adds `p.metaMask < 2 ^ 14 && ((p.metaMode == .none) == (p.metaMask == 0))`. `Params.bytes` appends `u16 p.metaMask ++ u16 0 ++ u32 0`. New `fieldKept (p : Params) (id : Nat) : Bool := 1 ≤ id && (p.metaMask >>> (id - 1)) % 2 == 1`; `metaOk` adds `metadata.all (fun e => fieldKept p e.field)` |
| `Theorems.lean` | `Sound`: `paramBytes.length = PARAMS_BYTES` |
| `Verifier/Layout.lean` | `VParams` gains `metaMask : UInt64`, set as `metaMask := raw.w3` in `decodeParams`'s `let p : VParams := { … }` literal; `decodeParams` adds `decide ((raw.w3 >>> 14) = 0)` and `decide (p.metaMode = 0) == decide (raw.w3 = 0)` |
| `Verifier/Machine.lean` | `metaStep` takes `p : VParams`; after `metaFrameOk` returns `id` it adds `need (leW 1 id && decide (((p.metaMask >>> (id - 1)) &&& 1) = 1))` (the `1 ≤ id` test is local, so the rule does not lean on `lastMeta`'s initial value); `stepMachine` passes `p` |
| `Cases.lean`, `VerifierCases.lean` | `params n` (positional today) is rewritten with named fields and sets `metaMask := 0`; `pk` and every case with a metadata mode set `metaMask := 0x3FFF`; `rawOf` gains a trailing `(mf : Nat := 0)`, written as `u64 mf` at offset 24, so existing call sites stay |
| `runtime/glue.c` | `OPENCDR_PARAMS_BYTES 32u` (so `OPENCDR_STATE_AT` 32, `OPENCDR_FRAME_AT` 96, block 4,192 bytes); `raw_params` loads four words into `lean_alloc_ctor(0, 0, 32)`; comments say 32 |

Kernel cases (each paired with `safeIRb` through `verdict` where a `Params` can carry it, otherwise `rawOf` and `step`):

| Case | Params | Stream | Verdict |
|---|---|---|---|
| in-mask | `keep`, mask `0b11` (camera) | `Meta` 1 and 2 | accept |
| out-of-mask | `keep`, mask `0b11` | `Meta` 13; separately `Meta` 3 | refuse |
| bit `id − 1` boundary | `keep`, mask `1 <<< 13` | `Meta` 14 accepted; `Meta` 13 refused | both |
| mode none with a mask | `none`, mask `1` | the gray8 stream, no `Meta` | refuse (`Params.ok`; `step` refuses `Begin`) |
| mode on, no mask | `keep` and `external`, mask `0` | the gray8 stream, no `Meta` | refuse |
| full mask | `keep`, mask `0x3FFF` | all 14 fields, ascending | accept |
| id 0 | `keep`, mask `0x3FFF` | `Meta` 0 | refuse |
| in-mask then out-of-mask | `keep` and `external`, mask `0b11` | `Meta` 1, then `Meta` 13 | refuse |
| reserved bits | `rawOf` with `mf` ∈ {2¹⁴, 2¹⁵, 2¹⁶, 2⁴⁰, 2⁶³, 2⁶⁴ − 1}, under mode `keep` and under `none` | `Begin` | `step` returns `none`; `finish` is `false` |

**Rust reference (#133) mirrors** (the per-Meta-frame bit test in the Rust reference's `parse` lands with #133; the 32-byte params refusals are already in `opencdr-ir`'s `VerifierParams`); its fuzz and differential draw the fourth word from `0`, every union of groups, each single bit 0–13, the reserved values above and random `u64`, each under every metadata mode, and run the exhaustive 14 × 14 matrix of single-bit masks against one-field streams of every id.

**Independent review of `SafeIR_v1`.** The spec's author is not the verifier's author (#87). `review-sec` attacked the spec for streams it admits that `ir-contract` forbids, and found none (§9). Before T1 is claimed, a person who wrote neither the spec nor the verifier reviews `Spec.lean` and `Text.lean` against `images-ir.md` §4.4–§4.7.

## 3. Text predicate amendment (ADR-0002 decision 5, proposed)

Each rule is kept only because real camera or EXIF text needs it, or because it blocks spoofing:

| Rule | Disposition | Reason |
|---|---|---|
| UTF-8 shortest form; allowed ranges (`NFC_QC = Yes`); canonical ordering; length declared first | kept | the base |
| `NFC_QC = Maybe` code points that cannot compose (Q7 option b, extended to `ccc > 0`; ADR-0004 decision 9) | **added** | ordinary Bengali, Tamil, Malayalam, Oriya, Kannada, Telugu and Sinhala vowel signs and viramas, and the Hindi nukta. Exact for NFC. Refuses only a precomposed starter followed by a `Maybe` mark. Spec edit in slice 1, pair table and decomposable-starter set in slice 2 |
| hard deny: every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of UCD 18.0.0 outside the context set, surrogates, noncharacters | **added** to the spec, independent of the tables | T5 and "no invisible or format character" then hold even if the generator is wrong |
| LRM, RLM, ALM anywhere (Q4 default a) | kept | mixed RTL/LTR names and numbers. These are strong characters, not explicit formatting, so T5 holds with them. Next to an unisolated field they can still change how neutrals and digits resolve |
| LRI, RLI, FSI paired with PDI, depth ≤ 4 | kept | the safe way to embed opposite-direction text; T5 relies on the pairing |
| ZWJ after a virama (RFC 5892 A.2) | kept | Indic conjuncts and Malayalam chillu. Emoji ZWJ sequences stay refused (field dropped) |
| ZWNJ after a virama or in a joining context (RFC 5892 A.1; `DerivedJoiningType`: 5 C, 80 D, 6 L, 66 R, 389 T ranges) | kept | Persian writes ZWNJ inside ordinary words (prefix `می‌`, plural `‌ها`). This is exactly IDNA2008 CONTEXTJ, so independent oracles exist |
| variation selectors after any base listed in three files | **narrowed** to U+FE0E/U+FE0F after the 371 bases of `emoji-variation-sequences.txt` | phone-typed captions need VS16. The rest is rare in EXIF and dominates the tables: 1,437 standardised sequences (1,078 CJK compatibility variants), the IVD collection and 117 Mongolian FVS sequences. A field using them is dropped, never mis-rendered |

## 4. Evidence outside the proofs, and mitigations

| Item | Why not a proof | Check |
|---|---|---|
| `Tables.v1` and `hardDenyRanges` against UCD 18.0.0 | it only restates the generator | exhaustive over U+0000–U+10FFFF against a second, independent UCD parser; `hardDenyRanges` ∪ context set must equal Cc ∪ Cf ∪ Zl ∪ Zp ∪ DI |
| NFC stability of the allowed set | it would restate our own copy of UAX #15 | exhaustive over code points and (starter, mark) pairs, plus random strings, against an independent normaliser |
| ZWJ and ZWNJ rules | the oracle exists | differential against an independent IDNA2008 CONTEXTJ implementation |
| UTF-8 decoder | the oracle exists | against `core::str::from_utf8`: exhaustive up to 3 bytes (16.8 M inputs); 4-byte inputs cover every lead byte crossed with boundary continuation values |
| encoder reader = `parse` | the reader is Rust | differential of `opencdr-guest`'s reader against the compiled spec `parse` (slice 4) |
| bounded work (T3) | Lean cannot observe work | `#assert_verifier_subset` and the measured fuel (F3) |
| no input-sized allocation | Lean has no allocation | runtime: array allocators trap after initialisation; a 2²⁰-frame stress test of the high-water mark |
| no bignum | it is a runtime path | audit refuses 32/64-bit→`Nat`; the runtime defines every `lean_*_big_*` and `lean_cstr_to_nat` as a trap; hostile 2³¹ and 2³²−1 cases per field; differential against a native build that traps on bignum paths |

Research go/no-go items 1–8 map as follows:

1. Two-machine reproducible build: §7.
2. Kernel cases: `Cases.lean` now; verifier cases at #87.
3. Bignum-trapping differential fuzzing: slice 4.
4. An independent reference verifier: the Rust one in `opencdr-ir`, slice 4.
5. Bignum: the audit and runtime rules above, with no emitted-C text check.
6. Tables in their final representation: slice 2.
7. T1–T5 proved; arena fit recorded as the measured F5.
8. Link and artifact checks: ADR-0004 decision 6.

**Verifier subset.** The research subset stands, with these changes, all checked by `#assert_verifier_subset`:

- parameters and state are word records (3 and 8 × `u64`), not arrays;
- no `UInt16`, `UInt32`, `UInt64` or `USize` value becomes a `Nat`, and neither `Wire.field`, `leNat` nor `RawParams.ofBytes` is used, so loops are bounded by the window (4,096), a literal table or a byte value. The audit does not bound nesting; the F3 worst-case fuel does;
- no well-founded recursion, `partial`, `opaque` or `unsafe`;
- primitives come only from a reviewed allow list of `Init`, `Std` and `Lean` names (one of ours is refused), which is the trusted `lean.h` surface; `native_decide` is refused in every module that imports the audit.

## 5. Non-vacuity: the mutant set

`make proofs` applies each patch under `proofs/mutants/` to a scratch copy. Each one must fail the proof build, the audit, or a kernel or differential case. The spec and audit columns run now; the verifier column runs from #87.

| Verifier mutant (#87) | Killed by | Spec or audit mutant | Killed by |
|---|---|---|---|
| band-length check removed | T1; "band off by one" | `frame_count` written as `u16` | T4 (≥ 65,536 frames) |
| unknown tag skipped | T1; "unknown tag" | `isolatesBalanced` accepts a final depth > 0 | T5; "unclosed isolate" |
| `width ≤ max_width` made `<` | T2; boundary case | `hardDeny` without U+202A–U+202E | T5 (a table admitting RLO) |
| `W × H ≤ max_pixels` removed | T1 | balance check dropped from `cpsOk` | T5; "stray PDI" |
| stray PDI accepted; ZWJ checks the next code point | T1, T2; cases | `canonicallyOrdered` uses `<` | case "two marks of one class" |
| ZWNJ right context does not skip `T` | T2; "BEH ZWNJ FATHA ALEF" | VS1 admitted after a base | case "VS1" |
| frame after `End`; `finish` without `End` | T1; cases | `viramaBefore` reads the next code point | case "ZWJ after virama" |
| `Meta` order `≤`; `gcd` check removed | T1; cases | `bandCount` rounds down | case "8-bit RGBA at 65,535, three rows" |
| a loop over `len` or a `UInt64` field | audit (`AuditCases`: `slow`, `wf`, `part`) | `BAND_BYTES = 262144` | `layoutsFit` fails to elaborate on the 16-bit rows |
| `Meta` mask check removed (#181) | T1; "out-of-mask" | `metaOk` without `fieldKept` | case "out-of-mask" |
| mask tested at bit `id` instead of `id − 1` | T1, T2; "bit `id − 1` boundary" | `Params.ok` without the mode/mask equivalence | cases "mode none with a mask", "mode on, no mask" |
| `w3 >>> 14 = 0` dropped; mode/mask equivalence one-way | T1; "reserved bits", "mode on, no mask" | `Params.bytes` writes the mask as `u8` | T1 (bits 8–13); "full mask" |

## 6. Fallback conditions (ADR-0004 decision 7)

`make proofs-measure` (`scripts/proofs.sh measure`, #87) prints one `key=value` line per key.

- **What is measured.** Everything runs on the shipped module except F5. F5 uses a separate measurement build (one extra export, hash recorded), because the shipped module has exactly four exports.
- **The thresholds.** The strategist fixed them at acceptance and set them toward keeping Lean-first. They are loosened from the research: 5 → 10 days, 500 → 800 lines.
- **The "Gate" column.** "red" means `make proofs` fails as soon as the row fails, whatever its window.
- **The "Spike" column.** It holds the values measured on 2026-12-05 on the research toy (whole-buffer ABI, not the window ABI). "#87" marks keys that only the real verifier can produce, so they are evaluated at #87's gate.

| # | Switch to Rust + Aeneas if | Keys and how they are measured | Gate | Spike |
|---|---|---|---|---|
| F1 | a divergence traced to the emitter, `lean.h`, shims or runtime is not removed within **10 working days** | `diff_unexplained`: count from the differential suite (wasm vs Rust reference vs bignum-trapping native vs kernel cases). `divergence_age_days`: age of the oldest open issue labelled `area:proofs` and `divergence`, from `gh issue list --json createdAt` | red on `diff_unexplained > 0` | 0 (16 of 16 cases, 8 kernel examples); age #87 |
| F2 | trusted C exceeds **800 lines**, or the runtime needs an object kind beyond constructors and init-time arrays | `trusted_c_lines`: `cat runtime.c glue.c shim/**/*.h \| grep -cv '^[[:space:]]*$'`; `leanh_functions`: `lean.h` functions present in the link map; `object_kinds`: allocator symbols present in the link map | escalate | 200 lines (163 runtime + glue, 37 shim); constructors and one scalar array |
| F3 | module over **1 MiB**, one step over **4,000,000 fuel**, or over **10×** the Rust reference compiled to wasm on the same case | `wasm_bytes`; `max_step_fuel` and `ratio_vs_rust` are the maximum over the worst-case family and the fuzz corpus, under the pinned wasmtime and the engine of `images-ir.md` §6.1. The family: 1,024-byte text of 4-byte scalars; depth-4 isolates; the longest `T` run; the longest run of `Maybe` marks; a refused 4,096-byte frame; a `Rows` frame of `8 + BAND_BYTES` | escalate | 132,998 bytes, 0 imports. Measured by `scripts/verifier-smoke.py` group vi (#245): the worst warm step is 2,539,271 fuel (1,024 one-byte ASCII scalars, 63 % of the gate); the first call of an instance (the module's initialisers, which build the range trees) is 3,255,649 fuel. The gate is enforced on the worst step, on the first call and on the largest call of the whole run. Before #245 the worst step was 30,359,361 fuel (1,024 4-byte scalars, U+30000) and the first call 34,132. Not yet measured: the depth-4 isolate, longest `T` run and `Rows` families; `ratio_vs_rust` is #87's |
| F4 | no independent oracle within **10 working days** of the first commit of `proofs/OpenCDR/Verifier.lean` | `oracle_present` (1 when the Rust reference differential runs and passes); `oracle_age_days`; `oracle_cases` (named theorems under `OpenCDR.Verifier.Cases`; slice 3 adds the counting command) | red until `oracle_present = 1` (differential smoke) | #87 and slice 4 |
| F5 | the arena high-water mark grows at all with frame count (`hw_1m > hw_1k`), or exceeds **50 %** of the arena | `arena_bytes`, `hw_1k`, `hw_1m` (after 2¹⁰ and 2²⁰ frames), `hw_max` (worst-case family and fuzz corpus) | red | Measured by `scripts/verifier-smoke.py` group vii (#245). `arena_bytes` 524,288 (512 KiB, `runtime/runtime.c`): the persistent region is 128 KiB, its top 106,104 bytes after initialisation (the balanced trees, 1,975 nodes of 48-byte blocks); the transient region is 384 KiB, its peak 123,680 bytes (one 1,024-byte ASCII frame; a refused 4,096-byte frame, 123,344). **The 50 % bound applies to the whole high-water**, persistent top plus transient peak: 229,784 bytes, 43.8 % of the arena. Before #245: 262,144 bytes, persistent top 1,544, transient peak 123,680, whole 125,224 (47.8 %). `hw_1k`, `hw_1m` (the growth probe) and `hw_max` over the fuzz corpus are #87's |
| F6 | any hostile field value traps instead of returning a non-zero code, unfixed within **10 working days** | `u32_traps`: 2³¹ and 2³²−1 in every `u32` field, 2⁶³ and 2⁶⁴−1 in `max_pixels` and in the `meta_fields` word (#181); must be `0` | red on `u32_traps > 0` | #87; oversize allocations trapped as designed |

Notes on the rows:

- **F4.** A missing oracle is first a staffing problem. Rust + Aeneas would need an independent check too, so the strategist re-plans slice 4 before considering a switch.
- **Proof effort is not a trigger.** Aeneas would need the same T1–T5 over translated Rust, with a larger trusted base.
- **What Aeneas measured on the toy, for comparison.** `return` inside a loop was refused, `from_le_bytes` is an unmodelled external, Mathlib takes 7.0 GB, and no T2 proof exists.

## 7. `make proofs` and the #87 handoff

```console
$ make proofs           # lake build --wfail; lake build --wfail Gate; load check; link map; two builds; differential smoke; mutants
$ make proofs-measure   # the keys of §6
```

- **#87 writes** `proofs/OpenCDR/Verifier.lean`, importing `Wire`, `Tables` and `Abi` only (`Tables/V1.lean` imports `Tables` only; Gate excludes `Spec` and `Text` from both). It defines `build : Tables → VerifierAbi`, `certified`, `tables_wellFormed`, the `@[export]` wrappers and `exports_eq`.
- **The C runtime and glue** go in `crates/opencdr-verifier/runtime/`.
- **The mutant patches** go in `proofs/mutants/`.
- **The module's exports** are `memory`, `opencdr_window`, `opencdr_verify_step` and `opencdr_verify_end` (`images-ir.md` §4.2).
- **The differential smoke** is the fixed cases plus 60 s of fuzzing, and it runs in `make proofs` only; long fuzzing is a scheduled job.

## 8. Slices

1. **T4 and the spec sign-off** (`proofs/**`; architect or implementer). Prove `canonical`; the independent person review of §2 signs off; add the spec mutants of §5. Afterwards `lake build Gate` fails only for want of #87's verifier.
2. **Table generator** (`tools/gen_ucd_tables.py`, `crates/opencdr-ir/src/tables/v1.rs`, `proofs/OpenCDR/IR/Tables/V1.lean`). One `uv` script writes both, from the pinned UCD files with SHA-256 recorded. `make tables-check` regenerates and diffs. It also runs the §4 exhaustive tests.
3. **Lean verifier, T1 and T2** (#87). Covers `Verifier.lean`, the wasm build in `crates/opencdr-verifier/`, `scripts/proofs.sh` (with `measure`), and the `proofs` and `proofs-measure` Makefile targets (`proofs` joins `GATES` and `check`). It also adds the verifier mutants and the allow list.
4. **Reference verifier and differential** (`crates/opencdr-ir`). Covers the Rust reference written from the spec by an author who did not write the Lean verifier, its fuzz and mutation gates, and the differential: wasm, Rust, bignum-trapping native, the spec's `parse` against the encoder's reader.

## 9. Review resolution

| Finding | Resolution |
|---|---|
| re-check sec: allow list launders our own `implemented_by`; `UInt16` loops; `native_decide` in an `example` | allow list limited to `Init`, `Std`, `Lean`; `UInt16`→`Nat` refused; `native_decide` shadowed by a refusing tactic (all pinned in `AuditCases`) |
| re-check arch N1: verifier can read `u64` fields as `Nat` through `Wire.field` | `field`, `leNat` and `RawParams.ofBytes` are forbidden in the verifier walk (`AuditCases.readsParams`) |
| re-check arch N4–N7, sec M4 caveat | key mechanisms named, `lean.h` key added, diagram completed, context-set exception stated; pending markers at `images-ir.md` §5, §8 and §11 |
| sec 1, arch B1: T3 met by a verifier that ignores its budget | budget removed from the ABI. T3 is the subset audit (`AuditCases` shows `slow`, `wf` and `part` refused) plus measured fuel (ADR-0004 decision 4). Bounded work by proof is an owner question in the report |
| architect, while fixing sec 1: `len.toBitVec.toNat` or a structure match bypasses a `toNat` ban, and the compiler runs `@[csimp]` replacements | the audit also refuses the `toBitVec` fields and `rec` of 32/64-bit types (`AuditCases.slow2`), walks `@[csimp]` replacements, and reports structural violations before allow-list misses |
| arch B2: verifier can reach the spec through `Abi` | `Wire.lean` and `Tables.lean` split out; `Abi` imports `Wire` only; `#assert_imports_exclude` proves it, and Gate applies it to the verifier |
| sec 2, arch 8: gate blind to `extern`, `implemented_by`, `partial`, `native_decide` in examples, warnings | `#assert_verifier_subset`, `#assert_package_axioms`, `--wfail`, `tables_wellFormed`, `exports_eq` (decision 6) |
| arch 3: `canonical` false when `pagesOk 0` | `docOk` requires a page; `Params.ok` bounds the codes to their wire widths |
| arch 4, 5; sec 6: slot claims | §2 table: pages are a spec edit plus an IR version (T1, T2, T4 re-proved); new channel counts or depths need an ADR; 16-bit byte order flagged |
| arch 6, dx B2: fallback keys | §6: every row has keys, F5 uses a separate measurement build, F2 counts non-blank lines |
| arch 7: emitted-C grep | dropped; bignum covered by audit, runtime traps, hostile cases and native differential |
| arch 9: missing cases | repeated header, `frame_count` mismatch, 4,104-byte control frame, two-page cases added |
| arch 10, 19; dx: slices, owners, paths, Makefile, one home for the differential | §7, §8 |
| arch 11, sec 3: design text still has the total-pixel budget and 8-bit layouts | **partly declined**: the owner reserved that text for the #125/#128 amendment. `images-ir.md` §4.4 gains a pending note so readers are not misled |
| sec 4: T5 narrower than claimed | T5 "rules out" reworded; strong characters noted in §3; consumers isolate a field, and T5 keeps the isolation intact |
| sec 5: trusted base gaps | ADR-0004 decision 5 lists the window contract, `Tables.v1`, the encoder reader, lockstep, `Bidi.xRun` and `@[csimp]` |
| sec 7: refusals rely on the `sorry`'d T4 | R3 says so; T4 is slice 1 |
| sec 8: `hardDeny` too narrow | it now holds all `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of UCD 18.0.0 |
| dx B1: fallback decision timing | ADR-0004 decision 7: thresholds fixed at acceptance, evaluated from #87, decided by the strategist |
| dx: proof status overstated; T5 `sorry` | T5 is proved (`Proofs/Bidi.lean`); status column in ADR-0004; ADR-0002 §8 says "planned" for T1, T2, T4 |
| dx: ADR length, references, amendment naming, README | ADR-0004 trimmed, with detail moved here; full references; "#125/#128" everywhere; README leads with commands and expected results |
| arch 12, 13, 14, 15, 16, 17, 18 (minor) | Gate lists theorems; mutants replaced; `VIRAMA_CCC`; `toNat` rule reconciled; UTF-8 exhaustive budget stated; T4 consumer named; exports named |
