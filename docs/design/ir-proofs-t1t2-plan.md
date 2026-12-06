---
status: Draft, reviewed (architect, 2026-12-06; review-sec and review-arch resolved in §5; for the lead of #87 to slice)
owner: architect
issue: "#87 (epic #83): make proofs, T1 and T2 for the shipped verifier"
---
# Plan: T1 `Sound`, T2 `Complete` and the `make proofs` gate

Inputs: [ADR-0004](../decisions/ADR-0004-ir-proofs.md) decisions 3–7 and [ir-proofs.md](ir-proofs.md) §2, §5–§8. There is no user surface, so `TESTING_PLAN.md` does not change.

**Security.** With `Gate` green, every stream the host accepts is `serialise d` for some `d` with `docOk`, under the 32 parameter bytes it was given. What stays trusted is the list in ADR-0004 decision 5 plus the statement files, which the gate now pins (§3). T1 and T2 come from one equivalence at the document level, so they share every lemma.

## 1. Proof architecture

```mermaid
flowchart BT
  OB["existing: WireFields, Canonical (T4), HelperBridge, OrderBridge, TreeBridge(+Maybe)"] --> W & TL & MV
  W["Sim/Words: Fits, unpack_pack, u16At/u32At, takeExact, frame_reads"] --> SF["Sim/StepFrames: begin/header/start/rows/end iffs, control_window"]
  PA["Sim/Params: decodeParams ⇔ Params.ok ∧ bytes"] --> SIM
  G["Sim/Gcd: Lamé bound"] --> MV["Sim/MetaValues"] --> SM["Sim/StepMeta: metaStep_iff"]
  TL["Sim/TextLookups"] --> TB["Sim/TextBridge: textOk_eq"] --> SM
  SF & SM --> SIM["Sim/Simulation: segment iffs → doc_iff"] --> C["Certified: certified, tables_wellFormed"] --> GATE["Gate.lean (statements unchanged)"]
  X["Exports: exports_eq (imports OpenCDRWasm, one-way)"] --> GATE
```

**Relation.** The verifier's state is `pack m` for a `Machine m` that satisfies `Fits` (every field below its packed width) and the invariant `I_φ` of its phase. Under `Fits`, `unpack (pack m) = m`. `acceptsFrom m fs` means that `Abi.run` from `pack m` over `fs` ends where `finish` holds. The proof has three layers:

1. **Bytes.** Reads are field projections. An accepted frame outside `Rows` equals its window.
2. **One frame: an iff per kind.** The step returns `m'` ⇔ the frame is `ser o` for a spec object `o` with `ok o`, and `m' = next m o`.
3. **Segments, in continuation style.** `acceptsFrom σ fs ⇔ ∃ seg rest, fs = ser seg ++ rest ∧ segOk ∧ acceptsFrom σ' rest`, nested as bands ⊂ animation frames ⊂ pages ⊂ document.

`doc_iff : acceptsFrom m₀ fs ↔ ∃ d, docOk P p d ∧ serialise d = fs` gives T1 (→, with `decodeParams_sound`) and T2 (←, with `decodeParams_complete` and `Params.bytes_length`). We considered stating T1 through `safeIRb` and `safeIRb_iff`. It is not taken: the iffs serve both directions at the same cost.

| Phase | `I_φ` (beyond `Fits`; ghosts: `vp ≈ p`, page width `w`, band index `i`) |
|---|---|
| 0 Begin | `m = unpack State.zero` |
| 1 Header | first page: `pagesDone = 0`. Later pages: `0 < pagesDone < pageCount < 2³²`, layout admitted and colour-fitting, pages flag set if `pageCount > 1` |
| 2 Meta | `pagesDone = 1`; `metaDone < metaCount ≤ 14`; `lastMeta` = the last id emitted (0 if none); mode ≠ `none` |
| 3 Start | `framesDone < frameCount < 2³²`; `1 ≤ height ≤ maxHeight`; `rowBytes = w·bpp`; `bandRows = max 1 (BAND_BYTES / rowBytes)` |
| 4 Rows | as Start, with `framesDone ≤ frameCount` and `1 ≤ rowsLeft = height − i·bandRows` |
| 5 End / 6 Done | `pagesDone = pageCount`; at Done every further frame is refused and `finish` holds |

| Frame | The step succeeds ⇔ |
|---|---|
| Begin | `f = beginFrame`: the verifier's literal equals the spec's by `decide`, and `sameBytes_iff` |
| Header (first, later) | `f = headerFrame pg mc pc` and the header part of `pageOk` holds. First page: `pc ≥ 1` (`> 1` only with the pages flag), `mc ≤ 14` (`ascending_le_14`), and `mc > 0` only when the mode is not `none`. Later pages: `mc = pc = 0` and the first page's layout. The twin layout has the same depth, so `colourFits` agrees |
| Meta | `f = metaFrame e ∧ metaEntryOk T e ∧ last < e.field ∧ fieldKept p e.field` |
| FrameStart, Rows | the delay part of `animFrameOk`. For `Rows`, `f = frame ROWS b` with `b.length = min(bandRows, rowsLeft)·rowBytes`, where the samples are free and only bytes 0–7 are read |
| End, `finish` | `f = endFrame` exactly when `pagesDone = pageCount`; `finish` ⇔ the parameters decode and the phase is Done |

**Text: congruence, not parametrisation.** Parametrising `Text.lean` by lookups would edit the spec (an ADR) and give up the verifier's independence. So we prove `textOk_eq : Verifier.textOk (Lookups.ofTables T) bs = Text.textOk T bs` in three steps:

1. **Lookups.** `TreeBridge` and `TreeBridgeMaybe` already prove the tree = list equalities. `TextLookups` adds only the `Nat` congruence of their reference functions (`inSorted`, `cccOf`, `joiningOf` against `inRanges`, `Tables.cccOf`, `joinCode ∘ Tables.joiningOf`), `hardDenyRanges` (`rfl`), and `composesW_eq` (Hangul plus `composing_bridge`).
2. **Decoder.** `decodeUtf8_eq` and `utf8Decode_lt`: every decoded code point is below the sentinel 0x110000.
3. **The fold.** An induction carries `CarryInv` (`ls` is the last starter or the sentinel, `pk` the class of the head, and the reversed prefix is ordered). The equality holds for the whole list: once the order fails, both sides are false.

**Host.** `Sound` takes any 32 bytes and any frames. `hostAdmits` stops `run` on a frame outside `8 ≤ len ≤ 8 + BAND_BYTES`. Outside `Rows`, `takeExact (take 4096 f) len` succeeds only if `len ≤ 4096`. For T2, `control_window` bounds the frames of `serialise d`: Begin 16, Header 36, Meta ≤ 1,036, FrameStart 12, End 8. `serialise_admitted` bounds `Rows` through `FitsBand`.

**The gcd.** We prove the Lamé bound: `b < F(k+1) → gcdFuel (k+1) a b = gcd a b` by Fibonacci induction. Since F₄₈ > 2³², at most 47 calls are needed and `fuel64` leaves 17 spare. T1 needs only `gcdFuel_sound` (a non-zero result is the gcd). T2 uses the bound because a `docOk` rational has `n, d < 2³²` and a gcd of 1.

| New file (`proofs/OpenCDR/IR/Proofs/Sim/` unless noted) | Main lemmas | Lines |
|---|---|---|
| `Words` | `Fits`, `unpack_pack`, `u16At_some`, `u32At_some` and `takeExact_eq` (over `byteAt_eq` and `dropW_eq`), `frame_reads`, `window_data` (round trips reuse `WireFields.leNat_le` and `field_le`) | 160 |
| `Params` | `VParams.toParams`, `decodeParams_sound` (incl. `bytes = b`), `decodeParams_complete`, `Params.bytes_length`, `colourFits_iff`, `isRGB_iff`, `pixelBytes_eq` | 280 |
| `Gcd` | `gcdFuel_sound`, `gcdFuel_fib`, `gcdFuel_complete` | 100 |
| `TextLookups`, `TextBridge` | as above; `isolatesBalanced_eq`, `marks_any_iff_head`, `cpsOkFrom_eq` | 110, 320 |
| `MetaValues`, `StepMeta` | `metaKind_eq`, the date/UTC/rational/GPS/altitude iffs (reusing `Canonical`'s `daysIn_le`, `toInt16/32`, `parseMeta_metaFrame`, `metaOk_entries`); `metaFrameOk_iff`, `metaStep_iff` | 260, 200 |
| `StepFrames` | `stepHost`, the iffs above, `bandLengths_eq_bandsFrom`, `control_window`, `serialise_admitted`, `ascending_le_14` (reusing `pageFits_of_ok`) | 380 |
| `Simulation` | `run_pack`, `bands_iff`, `anims_iff`, `metas_iff`, `firstPage_iff`, `laterPages_iff` (reusing T4's `laterFrames` shapes), `doc_iff` | 420 |
| `OpenCDR/Certified`, `OpenCDR/Exports` | `Verifier.certified`, `Verifier.tables_wellFormed`; `Verifier.exports_eq` for every `Window`, with the `else none` branch unreachable and `v1_lookups_literal` | 60, 60 |

**The three hardest lemmas.**

1. **`cpsOkFrom_eq`.** It hinges on `marks_any_iff_head`: when the prefix is ordered and `pk ≤ k`, "some mark since the last starter has class `k`" ⇔ `pk = k`. In reverse the marks do not increase, so the head is the largest.
2. **`laterPages_iff` and `doc_iff`.** The induction runs on `pageCount − pagesDone` with `fs` generalised, and the first-page shape (counts, metadata) is split off.
3. **`decodeParams_sound`.** It uses `le n (a+b) = le n a ++ le (n/256^a) b` and the `toNat` of `>>>` and `&&&` (`Nat.and_two_pow_sub_one_eq_mod`). The flags follow from bits 5–7 being zero and the mode being at most 2, by `omega`. `bv_decide` is excluded: it relies on `Lean.ofReduceBool`.

**Suspects.** A disagreement found by the proof is fixed in the verifier, never by loosening the spec.

- **S1, real.**
  - **What fails.** `WellFormed` bounds neither range ends nor classes, and the projections wrap through `UInt64.ofNat` (`Lookups.lean`). With `allowed = [(0x41, 2⁶⁴)]` the verifier refuses `B` and the spec accepts it, so T2 is false. A class of `2⁶⁴+9` reads as a virama, so T1 is false. `Gate.t1_t2` is therefore false as stated.
  - **The fix (Q1).** `Bounded` covers all eight lists: every end below 0x110000, every class below 256, and the composing `b`, `aLo` and `aHi`.
- **S2–S6 hold on reading** (review-sec walked every step):
  - S2: the `pk = k` blocking test under order;
  - S3: the `utcOk` bias and residue;
  - S4: `mc ≤ 14`;
  - S5: per-page `colourFits`;
  - S6: the packed widths.

## 2. Slices (in order, in the `83-lean-ir-proofs` worktree, one Lean or Cargo writer at a time)

| # | Title | Owner | Paths | Acceptance | Blocked by |
|---|---|---|---|---|---|
| A | proofs: bytes, params, gcd and single-frame lemmas | implementer (the statements of §1) | `proofs/OpenCDR/IR/Proofs/Sim/{Words,Params,Gcd,StepFrames}.lean`, `proofs/OpenCDR.lean`; `scripts/verifier-build.sh` and `.github/workflows/ci.yml` (the verifier stamp and cache key hash the `OpenCDRWasm` closure plus `runtime/`, the lakefile and the toolchain, not all of `proofs/`) | `cd proofs && lake build --wfail`; `#assert_standard_axioms` on each main lemma; `make fast-check` does not rebuild `verifier.wasm` after a proof-only edit | — |
| B | proofs: text over the trees equals `Text.textOk`, and `metaStep_iff` | implementer; architect if `cpsOkFrom_eq` stalls after one pass | `Sim/{TextLookups,TextBridge,MetaValues,StepMeta}.lean`, `proofs/OpenCDR.lean`. With Q1 (a): `Tables.lean` (`Bounded` inside `WellFormed`), negative `Cases.lean` entries, `proofs/mutants/s25–s27.patch` | as A | A |
| C | proofs: T1 and T2 for the shipped verifier | architect (layer 3, invariants) | `Sim/Simulation.lean`, `proofs/OpenCDR/{Certified,Exports}.lean`, `proofs/OpenCDR.lean`. `proofs/Gate.lean`: `exports_eq`, the subset audit on `OpenCDR.Wasm.stepExport` and `finishExport` (the docstring's `exported` is renamed), and a final `#eval` that prints the checked names. `proofs/OpenCDR/IR/AuditCases.lean`: `#assert_imports_exclude OpenCDR.Wasm [Spec, Text, Proofs.*, Certified, Exports]`. Also `proofs/lakefile.toml` (`Gate` a default target), `proofs/README.md` | `lake build --wfail` and `lake build --wfail Gate` green; `make fast-check` | A, B, Q1 |
| D | proofs: the `make proofs` gate, verifier mutants, `proofs-measure` and CI | implementer (the lead may split it at D1 = script, Makefile, statement pin, CI; D2 = mutants, measurement build, nightly) | `scripts/{proofs.sh,proofs-mutants.sh,verifier-smoke.py,verifier-build.sh,wasm_check.py}`, `proofs/runtime/*` (the F5 measurement export, behind a build flag), `proofs/mutants/v01–v15.patch` and `MANIFEST`, `proofs/statements.sha256`, `proofs/OpenCDR/{Audit,IR/AuditCases}.lean` (tactic refusals; the tree literals move to `IR/Tables/V1TreesEq.lean`), `proofs/OpenCDR/IR/VerifierKillCases.lean`, `Makefile`, `.github/workflows/{ci,proofs-nightly}.yml`, `docs/design/ir-proofs.md` §5–§7 (F4 cell), `proofs/README.md`, `docs/knowledge/LESSONS.md` | `make proofs` exits 0 and prints each step; `make proofs-measure` prints every key of §6; `make wiring-report` shows `proofs wired`; `make check` | C |

## 3. The gate (slice D)

`make proofs` depends on the `$(VERIFIER_WASM)` stamp. A stale module is rebuilt with two clean builds plus the smoke, load, shape, link-map and static-constructor checks (`verifier-build.sh`), so nothing is built twice. Then `scripts/proofs.sh` runs these steps, prints `proofs: <step> ok (<s> s)`, and fails on the first failure:

1. **The toolchain pin**, 8–18 s.
2. **The statement pin.** `proofs/statements.sha256` covers `Wire`, `Abi`, `Spec`, `Text`, `Tables`, `Theorems`, `Audit` and `Gate`. An edit to any of them needs a reviewed manifest edit and the person sign-off, which is extended to `Abi`, `Theorems` and `Tables`.
3. **`lake build --wfail`** (the default targets include `Gate`), then **`lake env lean Gate.lean`** (about 2 s; cached builds do not replay messages). The printed names must equal the expected list: `t1_t2`, `v1_wellFormed`, `exports_eq`, `canonical`, `safeIRb_iff`, `text_bidi_contained`.
4. **An independent kernel replay**, with a `lean4checker` pinned to v4.36.0, over `OpenCDR` and `Gate`.
5. **`verifier-smoke.py --differential 20000 --seed <date>`.** The seed is printed. Then the red rows F1 `diff_unexplained`, F5 `hw_1m > hw_1k` (from the measurement build) and F6 `u32_traps`. F4 is measure-only, as ADR-0004 decision 7 says ("oracle rows escalate"); ir-proofs.md §6's F4 cell is corrected to match.
6. **`proofs-mutants.sh`.** Spec mutants build `OpenCDR`, not `Gate`. Verifier mutants follow these rules:
   - **The kill rule.** A mutant counts as killed only if both a kernel-evaluated case (`decide +kernel` or `rfl`) and `Certified` or `Sim/*` fail.
   - **The manifest.** The case files never import `Certified` or `Sim`, and the patch count and names are pinned in `MANIFEST`.

`make proofs-measure` prints every F1–F6 key, among them `ratio_vs_rust`, `hw_1k` and `hw_1m`. A key that needs #133 prints `=na` with its reason. `oracle_age_days` counts from the committed constant `2026-12-05` (`3ef0ed3`).

**Where each part runs.**

- **Every PR, through `make check`:** `proofs` joins `GATES`, `check` and `.PHONY`.
- **Nightly (`proofs-nightly.yml`):** a cold build without caches, `--differential 200000` with a date seed, the fuzz corpus, the kernel replay, and `proofs-measure` as the job summary. elan comes through `ensure_lean`.
- **The `.lake` cache:** exact key only, as `LESSONS.md` says.

**Time.** Measured on 8 cores: a cold `lake build --wfail` takes 247 s and a no-op 1 s; the spec mutants take about 4 min; the pin 8–18 s. Still to measure in D: the verifier mutants (an estimated 30–90 s each with the tree literals moved), the kernel replay (≈ the cold kernel time) and the differential (≈ 20 s). The estimate for a warm `make proofs` is 15–30 min. The CI `check` job's timeout goes from 60 to 90 minutes.

## 4. Effort, uncertainty and questions

**Effort** (agent-days): A 3, B 3–4, C 3–5, D 2–4; **11–16 in total**. **Uncertain:** how far `simp`/`omega` get on `UInt64` bit operations (A, B); the elaboration cost of layer 3 (C); the time per verifier mutant and whether a `lean4checker` exists for v4.36.0 (D).

**Fallback rows (decision 7):** **F4 at risk:** no Rust reference (#133) exists and the window closes about 2026-12-19; the row escalates and does not turn the gate red. **F3** `ratio_vs_rust` is `na` until #133. **F1** compares only the wasm module, the kernel cases and the Python normaliser; the bignum-trapping native build does not exist yet. **F2, F5, F6:** low risk.

**Q1 (strategist; owner if they prefer). The table bound behind `Gate.t1_t2` (S1).** (a) Put `Bounded` inside `WellFormed`: `Gate`, `SafeIR` and `Tables.v1` are unchanged, `v1_wellFormed` re-proves by `decide +kernel`, and only the hypothesis narrows, so the theorem covers fewer tables. (b) Restate `t1_t2` for `Tables.v1` only. (c) Make the verifier refuse out-of-range rows, which adds trusted code. **Recommendation: (a)**, with the narrowing noted in the `Gate` docstring. It blocks only slice C.

**Q2 (strategist, to confirm).** F4 is measure-only per ADR-0004 decision 7, not "red" as in ir-proofs.md §6; slice D corrects §6. If the strategist reads decision 7 otherwise, #133 blocks D.

**Q3 (strategist, after D measures).** If a warm `make proofs` exceeds 25 min, the strategist chooses between a path-filtered CI `proofs` job and the cost on every PR.

**Q4 (strategist, if D finds no `lean4checker` for v4.36.0).** Build it from the pinned toolchain's sources, or accept the gap: the audit's `#assert_*` commands check only the environment the elaborator built.

## 5. Review resolution

| Finding | Resolution |
|---|---|
| arch BLOCKER: F4 red vs ADR decision 7 | F4 measure-only, §6 cell fixed in D; Q2 asks to confirm |
| sec, arch: S1 real; `Bounded` too narrow | all eight lists, negative cases, mutants s25–s27 (B); Q1 |
| sec: the gate pins types, not the definitions they unfold | statement SHA-256 pin, sign-off widened (§3 step 2) |
| sec: no kernel replay; `decide +native` and `bv_decide` in `example`s | `lean4checker` (step 4, Q4); Audit refuses the tactic forms; only kernel-evaluated cases kill |
| sec, arch: mutant kill rule, coverage drift | both a case and `Certified` must fail; `MANIFEST`; the cases do not import `Sim` |
| sec, arch: gcd halving bound tight (S7) | Lamé bound; S7 dropped |
| arch: missing root import; the closure guard on the wrong root | `OpenCDR.lean` in A–C; `#assert_imports_exclude OpenCDR.Wasm` in C |
| arch: proof edits rebuild the wasm; it is built twice | the stamp and cache key hash the closure (A); `proofs` depends on the stamp |
| arch: Paths gaps, uneven slices, the zero-test mechanism | D Paths widened (runtime, wasm_check, AuditCases, new cases file); `StepFrames` moved to A; D split line given; `#eval` names + list compare |
| arch: dedup with WireFields, HelperBridge, TreeBridge, Canonical | the file table reuses them; `Words` 160, `TextLookups` 110 lines |
| arch minor: `exported` naming, `bytes_length`, `StepMeta` size, CI and Makefile details | wrappers audited by name; `bytes_length` added; `MetaValues` split out; exact cache key, `.PHONY`, `wiring-report`, `ensure_lean` |
| sec minor: `exports_eq` scope, the CI cache | every `Window` with `else` unreachable; the `[init]` closure stays covered by the link map and the static-constructor scan; nightly builds cold |
