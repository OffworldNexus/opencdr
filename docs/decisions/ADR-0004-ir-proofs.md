# ADR-0004: IR v1 proofs: spec, theorem list, trusted base and the `make proofs` gate

- Status: Accepted (strategist, 2026-12-05, with the edits recorded on #86; the owner may override any of decisions 4, 7, 8 and 9 there; amended by #181, strategist, 2026-12-06; amended by #178, strategist, 2026-12-06; amended by #87, strategist, 2026-12-06)
- Date: 2026-12-05; amended 2026-12-06 (#181, #178, #87)
- Issue: #86 (epic #83); fills the proof hook of [ADR-0002](ADR-0002-image-ir.md) §8
- Design: [ir-proofs.md](../design/ir-proofs.md) (detail, slots, mutants, fallback measures, review resolution); Lean in `proofs/`
- Inputs: `lean-ir-proofs.md` and its spike (on branch `83-lean-ir-proofs` only); owner decisions on #86 (guardrail), #105 (option 1A), #3 (text predicate), #125 and #128 (layouts, pages, `BAND_BYTES`)

A new ADR rather than an ADR-0002 section: trusted base, gate and fallback concern how the verifier is built and evidenced, not the IR.

## Decision

**1. Coverage.** `ir_version = 1` as pinned by ADR-0002 decision 8, with the ADR amendment for #125/#128 as `Profile` slots (layouts = channels × depth, colour spaces, pages; `ir-proofs.md` §2). Any change to a frame, field, constant, table or the Unicode version is a new IR version and re-runs this gate.

**2. The acceptance predicate is a serialisation.** `SafeIR P p frames := ∃ d, docOk P p d ∧ serialise d = frames` (`proofs/OpenCDR/IR/Spec.lean`): the frames are exactly the canonical bytes of a valid document. `SafeIR_v1 = SafeIR (Profile.v1 Tables.v1)`. The spec never imports a verifier, and the verifier may import only `Wire`, `Tables` and `Abi`; `#assert_imports_exclude` checks this mechanically.

**3. Theorems.** Only T1 and T2 bind a verifier; T4 and T5 check the spec; T3 is enforced mechanically.

| Id | Lean name | Statement | Rules out | Relied on by | Evidence | Status |
|---|---|---|---|---|---|---|
| T1 | `Sound` | the host accepted ⇒ the 32 parameter bytes (`PARAMS_BYTES`, #181) are a valid `p` and `SafeIR P p frames` | any stream the encoder cannot safely consume (unknown tags, lying geometry, wrong band lengths, out-of-range metadata, a field outside `meta_fields`, text outside the predicate, trailing frames, wrapped `u32`) | the security argument of `images-ir.md` §5; encoders sizing buffers from the header; `images-ir.md` §3 R7, R9 | proof over abstract tables + Rust reference differential | **proved** (#87; Gate: `lake build --wfail Gate`; whole accepted streams, #333) |
| T2 | `Complete` | `SafeIR P p frames` ⇒ accepted | a verifier refusing honest images, and a vacuous T1 (reject-all satisfies T1) | honest decoders; the differential oracle; R8 | proof + kernel cases | **proved** (#87; Gate: `lake build --wfail Gate`; whole accepted streams, #333) |
| T3 | `#assert_verifier_subset` | every loop the compiled step can run is structural on the window, a literal table or a byte value; no 16/32/64-bit value or byte reader becomes a `Nat` | algorithmic denial of service through declared fields or `frame_len` | ADR-0003 `fuel_verify` (constant per call) | environment audit + measured worst-case fuel | audit works (`AuditCases.lean`) |
| T4 | `canonical` | `docOk P p d` ⇒ `parse (serialise d) = some d` | two readings of one byte stream (one byte form per document is `SafeIR`'s definition) | the encoder's stream reader (differential against `parse`); R8; `safeIRb_iff` | proof (spec only; `Proofs/Canonical.lean`) | **proved** (#131) |
| T5 | `text_bidi_contained` | accepted text leaves every UAX #9 explicit-embedding state unchanged, for every FSI resolution and every table | explicit-formatting spoofing: embeddings, overrides, unbalanced isolates (Trojan Source, CVE-2021-42574) | consumers that wrap a field in FSI…PDI or `<bdi>` | proof | **proved** |

Mapping of ADR-0002's properties:

- **P1** is T3. Termination holds by Lean totality; the audit refuses `partial` and well-founded recursion.
- **P2** is T1, and **P3** is T2.
- **P4** is part of `SafeIR` by definition, and T4 proves it.
- **P5** is a corollary of T1, so it is not restated.
- **P6** holds by type: `State` is 8 × `u64`.

Stream-level totals (frames, pages, IR and output bytes, time) are bounded by the host's byte caps and fuel, never by a verifier theorem.

*Note (#146):* the spec counts in mathematical `Nat` (it is never compiled), but #87's verifier must keep its page, frame, row and metadata counters in `UInt32`/`UInt64` state words, never a `Nat`: declared counts reach 2³² − 1, and a wasm32 `Nat` above 2³¹ − 1 is a bignum, whose runtime path traps (decision 4).

**4. No Lean `Prop` for bounded work.** A budget-style statement is satisfied by a verifier that ignores its budget (`review-sec`, `review-arch`), and Lean's semantics observes neither work nor allocation. Three mechanical controls replace it:

- **The verifier-subset audit.** It refuses `unsafe`, `partial`, `opaque`, well-founded recursion, any 16/32/64-bit→`Nat` road, the spec's byte readers, `native_decide`, and any primitive outside a reviewed allow list of Lean's own libraries. It does not bound loop nesting; the measured fuel does.
- **The runtime.** It traps array allocation after initialisation and every bignum entry point.
- **Measurements on the artifact** (`ir-proofs.md` §6), including the fuzz corpus's worst step. #87 sets ADR-0003's `fuel_verify` from the measured `max_step_fuel`. A step that runs out of fuel is a host rejection, never an acceptance.

**How this differs from the owner's wording on #3** ("total and terminates with bounded work and memory, proved"):

- **Termination** is proved by the Lean kernel.
- **"No loop is driven by a declared field"** is checked mechanically by the audit, which is trusted meta-code.
- **The work bound** is measured, not proved. The host's per-call fuel enforces it on the shipped module whatever the measurement says.
- **Memory** is fixed by construction: one memory of at most 1 MiB, and allocation after initialisation traps. A stress test checks it, not a proof.

Safety therefore never depends on the measurement. An unmeasured worst case can only refuse an honest stream. The rejected alternative is a step-counting deep embedding: a second language to trust, whose bound would hold for the model, not the module. The owner can still require it on #86.

**5. Trusted base (owner option 1A).** The proofs cover the Lean definitions of the verifier against the spec, under the host model of `Abi.lean`. They do **not** cover:

- **The spec and its inputs:** the spec's fidelity to intent; `Tables.v1`'s fidelity to the UCD; `Bidi.xRun` as a model of UAX #9.
- **The host and readers:** the host core's match with `Abi.lean` (window size set per call, lockstep single buffer); the encoder's reader matching `parse`.
- **The toolchain:** Lean's compiler with its `@[extern]`, `@[implemented_by]` and `@[csimp]` substitutions; the compiler's static constructor emission for scalar fields on wasm32, checked by the build scan (`scripts/verifier-build.sh`); the IR → C emitter; `lean.h`; the shim headers; clang, wasm-ld and flags. The toolchain is pinned by digest in `proofs/lean-toolchain.sha256`: every file under `bin/lean`, `bin/lake`, `include/lean` and `lib/lean` (symlinks by target), checked by the build in its own work directory before it builds. The pin is trust on first use (the digest of the local x86_64-Linux install, not an upstream checksum), and a built module reused by `make rs-test` is not re-checked (#185).
- **Our C and the engine:** `runtime.c` and `glue.c`; wasmtime and its fuel.

Mitigations follow research go/no-go items 1–8 (`ir-proofs.md` §4). The independent oracle is the kernel cases plus the Rust reference verifier in `opencdr-ir`, written from the spec by a different author and differential-tested.

**6. `make proofs`** (`scripts/proofs.sh`; #87 adds `proofs` to the Makefile's `GATES` and to `make check`) fails unless all of these hold:

- `lake build --wfail` and `lake build --wfail Gate` pass. The `Gate` module checks:
  - the standard axioms only, for T1, T2, T4, T5 and the whole package;
  - the subset audit;
  - the import boundary;
  - `Tables.v1.WellFormed`;
  - the exports equal to the certified term.
- The kernel cases pass.
- The `opencdr-host` load check accepts the module: imports none, exports `memory`, `opencdr_window`, `opencdr_verify_step` and `opencdr_verify_end`, has one fixed memory of at most 1 MiB and no bulk instruction.
- The link map lists exactly the runtime, glue and verifier objects, with no `gmp`, `libleanrt` or `Init`.
- Two clean builds are byte-identical.
- The differential smoke passes.
- Every mutant of `ir-proofs.md` §5 is killed.

**7. Fallback (Lean-first → Rust + Aeneas).** **Verdict at acceptance: Lean-first stands.** Every condition measurable on the spike passes with wide margins, and the rest are evaluated at #87's gate. The thresholds F1–F6 are fixed in `ir-proofs.md` §6, set toward keeping Lean-first, because Aeneas has a larger unproved gap.

- **Who and when.** The lead runs `make proofs-measure` and posts its keys:
  - first at #87's gate, with the first real verifier;
  - then on every PR touching `proofs/**` or `crates/opencdr-verifier/**`.
  The strategist re-reads them at each milestone gate.
- **Gate first.** An unexplained divergence (F1), arena growth (F5) or a hostile-field trap (F6) turns `make proofs` red at once, so nothing ships. Size, fuel and oracle rows escalate without turning the gate red.
- **On a hit**, the lead comments `Escalated to strategist: F<n>`. The strategist looks for a fix inside Lean-first (a subset rule, a runtime fix, or re-planning slice 4). If the row still fails when its window ends, the strategist files a `kind:human`, `human:decision` issue with the keys and a recommendation.
- **The owner's written decision** is needed:
  - to switch from B to A, because it replaces trusted base 1A;
  - to fall back from A to C, because C is a documented gap: the proof covers the model, not the code.
  Neither switch is automatic.

**8. `BAND_BYTES = 524_288` (2¹⁹)** (was 262,144; the conductor proposed 1,048,576).

- **Why this value.** It is the smallest power of two that holds one row of the widest v1 layout: 65,535 × 4 channels × 2 bytes = 524,280. "Every band holds at least one row" stays a kernel-checked fact of the spec, and a wider layout fails to elaborate.
- **Why not 1 MiB.** Half the band halves the host buffer and every decoder's and encoder's band buffer. Verifier fuel does not depend on it, because `Rows` samples are never parsed.
- **Wire.** `max_ir_frame_bytes = 8 + BAND_BYTES`. 16-bit samples are little-endian, like every other IR field: one rule, and samples stay opaque to the verifier.
- **Where it lands.** The #125/#128 amendment carries both values into ADR-0002 and ADR-0003.

**9. Text predicate amendment (`ir-proofs.md` §3; folded into ADR-0002 decision 5 by the #125/#128 amendment).**

- **Variation selectors:** only U+FE0E and U+FE0F, after one of the 371 bases of `emoji-variation-sequences.txt`.
- **`NFC_Quick_Check = Maybe` (Q7, option b, extended).** Refusing these code points would drop ordinary Bengali, Tamil, Malayalam, Oriya, Kannada, Telugu and Sinhala text, and the Hindi nukta. Instead, a `Maybe` code point `C` is admitted when it cannot compose:
  - **`ccc(C) = 0`:** no primary composite exists for (previous code point, `C`), Hangul arithmetic included.
  - **`ccc(C) > 0`:** the field has no starter before `C`, or its last starter `S` has no canonical decomposition. In addition, either (`S`, `C`) has no primary composite, or a mark between `S` and `C` already has the class of `C`.
  Both checks are exact for NFC except in one case, where they refuse NFC-stable text: a `Maybe` mark whose last starter is decomposable (for example a precomposed `é` followed by a `Maybe` mark). A pair `(p, C)` composes when it has a primary composite, or, for a `Maybe` `C` with a canonical decomposition, when `(p, d)` has one, where `d` is the first code point of `C`'s full decomposition (#178 amendment, decomposition-led). They need one pair table, the existing `ccc` table and one set of decomposable starters. The exhaustive differential against an independent normaliser checks them (`ir-proofs.md` §4). A full NFC check in the verifier (option c) is rejected: it means more trusted code and more tables for no extra text.
- **Hard deny:** every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of UCD 18.0.0 is denied in the spec itself, independent of the generated tables (the context set excepted).
- **Kept:** the ZWNJ joining context, and Q4 default (a).

## Amendments

**2026-12-06, #181** (owner decision on #180, option A; accepted by the strategist, 2026-12-06). `VerifierParams` gains the `meta_fields` mask and grows to 32 bytes (ADR-0001 decision 6, ADR-0002 #181 amendment). Nothing proved changes: T1 and T2 are still obligations (#87); T5 does not read the params, and T4's `docOk` only gains a hypothesis.

- Decision 3: T1 quantifies over `PARAMS_BYTES = 32` parameter bytes; `RawParams` (the host model, `Abi.lean`) is four `u64` words. The trusted-base item "the host core's match with `Abi.lean`" now includes the 32-byte params and the window offsets 0, 32 and 96.
- Decision 6: the kernel cases gain the mask cases and the mutants of `ir-proofs.md` §2.1 and §5; the differential smoke and the F6 hostile values include the fourth params word.

**2026-12-06, #178** (accepted by the strategist, 2026-12-06, with the conditions recorded on #178). The decision 9 rule for `NFC_Quick_Check = Maybe` enters the spec, the tables and the verifier (`ir-proofs.md` §3.1). Nothing proved changes: T5 never reads the tables and holds as before, because the `Maybe` branch is still behind `!hardDeny`. T1, T2 and T4 are still #87's obligations.

- **Decision 9, clarified (narrowing only).** "No primary composite for (previous code point, `C`)" means that `p` directly followed by `C` does not compose under NFC. When `C` has a canonical decomposition, the first code point `d` of its full decomposition decides: `p` followed by `C` composes when `(p, d)` has a primary composite. Twelve `Maybe` code points of UCD 18.0.0 have one (U+113C5, U+113C7, U+113C8, U+16121–U+16128, U+16D68), and the literal reading admits non-NFC text with them (U+1611E U+16121). The rule is otherwise as decided: the last starter of a `ccc > 0` mark must have no canonical decomposition, the Hangul syllables included.
- **The data.** `Tables` gains `maybe` (132 code points, 49 ranges), `decomposable` (12,133 code points, 202 ranges) and `composing` (727 pairs, 560 rows). `WellFormed` checks their order and bounds, and that `maybe` is disjoint from `allowed`. It also fails closed when the composition data is missing. The trusted-base item "`Tables.v1`'s fidelity to the UCD" (decision 5) now includes them. `make tables-check` adds an independent derivation from a newly pinned `CompositionExclusions.txt`. A reference normaliser built from the pinned files, cross-checked against `unicodedata`, is the oracle for the shipped module's verdicts. The rule itself is checked by tests, not proved. A proof would mean writing UAX #15 normalisation in Lean as yet another trusted spec over tables that only tests can check; the property is canonicity, not safety, and T5 and `hardDeny` hold whatever the tables say.
- **Per field.** The predicate is per field. A field that starts with a lone `Maybe` mark is accepted on its own, since no starter precedes it; a consumer that concatenates fields must not assume NFC across the boundary, because a mark at the start of one field can compose with the end of the previous one.
- **Decision 4 resources.** The verifier's memory stays one fixed memory of at most 1 MiB. The arena grows from 512 to 640 KiB, and its persistent region from 128 to 160 KiB. The range trees are built in linear time, so the first call stays under the 4,000,000-fuel F3 gate. The F3 and F5 thresholds are unchanged.

**2026-12-06, #87** (plan [ir-proofs-t1t2-plan.md](../design/ir-proofs-t1t2-plan.md), finding S1; accepted by the strategist, 2026-12-06). As first stated, `Gate.t1_t2` was false. `Tables.WellFormed` bounded neither range ends nor classes, and the verifier's trees store them as 64-bit words (`UInt64.ofNat`). So `allowed = [(0x41, 2⁶⁴)]` breaks T2, and a class of 2⁶⁴ + 9, read as 9, breaks T1. The fix narrows the hypothesis only: `Gate`, `SafeIR`, the verifier and `Tables.v1` do not change.

- **Decision 3, the hypothesis.** `Tables.WellFormed` adds `Bounded`. In every list of `Tables`, every range end and every `composing` `b`, `aLo` and `aHi` is below 0x110000, and every class is below 256. T1 and T2 hold for every table that passes this check, which means every table whose values are code points and classes. `Tables.v1` passes it, and `v1_wellFormed` is re-proved by `decide +kernel`. T5 still holds for every table. Read the rejected alternative "The proofs hold for every table" this way: T5 holds for every table, T1 and T2 for every well-formed table. Two other options are rejected:
  - Stating T1 and T2 for `Tables.v1` only. It gives up the generality that a regenerated table relies on.
  - Range checks in the verifier. They add trusted code for rows the shipped module never reads, since it reads only the literal trees of `Tables.v1`.
- **Decision 5, the kernel replay.** The pinned toolchain ships `leanchecker`. `make proofs` uses it to replay `OpenCDR` and `Gate`, and the toolchain digest also covers `bin/leanchecker`. The replay guards against meta-code that tampers with the environment. It does not guard against a bug in the kernel itself: the Lean kernel stays trusted. An independent kernel shipped with the toolchain may run nightly, for measurement only.
- **Decision 6, the gate.** `make proofs` also checks three things:
  - the statement pin, `proofs/statements.sha256`, over `Wire`, `Abi`, `Spec`, `Text`, `Tables`, `Theorems`, `Audit` and `Gate`;
  - the kernel replay;
  - the printed list of checked names.

  The person sign-off covers `Wire`, `Abi`, `Spec`, `Text`, `Tables`, `Theorems` and `Gate` at a pinned hash. A verifier mutant counts as killed only when both a kernel-evaluated case and the proof fail.
- **Decision 7, F4.** F4 is an oracle row, so it escalates and never turns the gate red (`ir-proofs.md` §6 is corrected to match). When its window ends, the lead escalates, and the strategist re-plans #133. If #133 is still not done after that, the strategist files the `human:decision` issue that this decision requires. The recommendation stays Lean-first, because Rust + Aeneas also needs an independent oracle.

**2026-12-07, #269 and #270** (status only; no decision changed). T1 and T2 are proved for the shipped verifier (`Certified.lean`, #87), so the "obligation" wording above is history. The owner signed off `Spec.lean`, `Text.lean` and `Wire.lean` as the reference reading of `images-ir.md` §4.4–§4.7 (#269); no sign-off is recorded for the other pinned files. T1 covers whole accepted streams, not an accepted prefix (#333). The NFC `Maybe` over-refusal and the per-field scope stay in v1 (#270).

## Rejected alternatives

- **`SafeIR` as a list of checks without `serialise`**: canonicity would be one more rule the spec could forget.
- **A streaming-automaton spec**: it mirrors the verifier, so both could share a bug; the spec reads positions freely.
- **A deep embedding with a step-counting interpreter, to prove bounded work**: a second language to trust and prove; the audit and fuel measurement give the bound on the artifact itself.
- **Proving table contents in Lean** (`decide` over U+0000–U+10FFFF): only restates the generator. The proofs hold for every table, and exhaustive tests against independent sources check the data.
