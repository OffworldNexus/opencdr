---
status: Accepted (amended by #181 and #178; strategist, 2026-12-06)
owner: architect
issue: "#86 (epic #83); amendment #181 (metadata field mask); amendment #178 (`Maybe` code points)"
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
- **R3** Kernel cases show that the spec's decision procedure `safeIRb` accepts the minimal gray8, RGBA8 and RGBA16 streams. They also show it refuses every hostile case of `images-ir.md` §8. With T4 proved (#131), `safeIRb_iff` makes each of them a kernel-checked refusal of `SafeIR`.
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
| Unicode tables | generated `Tables.v1` | regeneration, which makes a new IR version | `Tables.bounded`, inside `WellFormed` (ADR-0004 decision 3, #87): every range end and `composing` code point below `0x110000`, every class below `256`. T1 and T2 hold for every well-formed table; T5 for every table | `v1_wellFormed` (`decide +kernel`); the bound refusals of `Cases.lean` (`allowed` at `2⁶⁴`, a class at `2⁶⁴ + 9`, `composing` `aHi` at `2⁶⁴`) |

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

**Independent review of `SafeIR_v1`.** The spec's author is not the verifier's author (#87). `review-sec` attacked the spec for streams it admits that `ir-contract` forbids, and found none (§9). The rule-by-rule checklist is [ir-proofs-review.md](ir-proofs-review.md) (#131): `review-sec` filled all 53 rows, all `matches`, and the owner signed off `Spec.lean`, `Text.lean` and `Wire.lean` as the reading of `images-ir.md` §4.4–§4.7 (#269). T1 is claimed for the shipped verifier on that reading. T1 covers whole accepted streams (the host's accepted run, including `opencdr_verify_end`), not an accepted prefix (#333).

## 3. Text predicate amendment (ADR-0002 decision 5, proposed)

Each rule is kept only because real camera or EXIF text needs it, or because it blocks spoofing:

| Rule | Disposition | Reason |
|---|---|---|
| UTF-8 shortest form; allowed ranges (`NFC_QC = Yes`); canonical ordering; length declared first | kept | the base |
| `NFC_QC = Maybe` code points that cannot compose (Q7 option b, extended to `ccc > 0`; ADR-0004 decision 9, amended by #178) | **added** | ordinary Bengali, Tamil, Malayalam, Oriya, Kannada, Telugu and Sinhala vowel signs and viramas, and the Hindi nukta. Checked against an independent normaliser, given correct tables (not proved). The rule refuses NFC text in one case only: a starter with a canonical decomposition followed by a `Maybe` mark. Spec, tables and verifier: §3.1 |
| hard deny: every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of UCD 18.0.0 outside the context set, surrogates, noncharacters | **added** to the spec, independent of the tables | T5 and "no invisible or format character" then hold even if the generator is wrong |
| LRM, RLM, ALM anywhere (Q4 default a) | kept | mixed RTL/LTR names and numbers. These are strong characters, not explicit formatting, so T5 holds with them. Next to an unisolated field they can still change how neutrals and digits resolve |
| LRI, RLI, FSI paired with PDI, depth ≤ 4 | kept | the safe way to embed opposite-direction text; T5 relies on the pairing |
| ZWJ after a virama (RFC 5892 A.2) | kept | Indic conjuncts and Malayalam chillu. Emoji ZWJ sequences stay refused (field dropped) |
| ZWNJ after a virama or in a joining context (RFC 5892 A.1; `DerivedJoiningType`: 5 C, 80 D, 6 L, 66 R, 389 T ranges) | kept | Persian writes ZWNJ inside ordinary words (prefix `می‌`, plural `‌ها`). This is exactly IDNA2008 CONTEXTJ, so independent oracles exist |
| variation selectors after any base listed in three files | **narrowed** to U+FE0E/U+FE0F after the 371 bases of `emoji-variation-sequences.txt` | phone-typed captions need VS16. The rest is rare in EXIF and dominates the tables: 1,437 standardised sequences (1,078 CJK compatibility variants), the IVD collection and 117 Mongolian FVS sequences. A field using them is dropped, never mis-rendered |

### 3.1 Amendment #178: `Maybe` code points that cannot compose

**Security.** Suppose the decoder is fully compromised. Then the new branch can make the encoder write, in a metadata text field, only canonically ordered `maybe` code points at positions where `maybeOk` holds. The rule's claim that NFC leaves such text unchanged is checked against an independent normaliser (the composing pairs in `tables_exhaustive.py`; the shipped module on the committed vectors), not proved. A proof would mean writing UAX #15 normalisation in Lean as yet another trusted spec over tables that only tests can check; the property is canonicity, not safety, and T5 and `hardDeny` hold whatever the tables say.

- **If a generated table is wrong,** the worst case is text that NFC would change, or a code point outside the intended sets (`Co`, `Cn`, a non-ignorable invisible mark), just as a wrong `allowed` row allows today.
- **Whatever the tables say,** outside the context set the branch never admits a `Cc`, `Cf`, `Zl`, `Zp` or `Default_Ignorable_Code_Point` code point, nor an explicit embedding or override control. The context set (ZWJ, ZWNJ, VS15 and VS16, LRM, RLM and ALM, and the isolates) is admitted by its own rules, and T5 holds. `hardDeny` is fixed in the spec and checked first, and T5 is proved for every table.
- **The work per code point** is a constant number of tree lookups: the verifier carries the last starter and never scans back. The F3 gate bounds it on the shipped module.

**The spec edit** is in two files:

- **`Tables.lean`:** three fields, `pairKey`, `inRanges` (moved from `Text.lean`), `disjointRanges` and `Tables.maybeWellFormed`.
- **`Text.lean`:** `hangulComposes`, `Tables.composes`, `lastStarter`, `marksSince`, `maybeOk`, and the last branch of `okAt`.

It builds today. The new fields default to `[]`, which keeps `Tables.v1` elaborating, and the verifier stays `Yes`-only. **The defaults never reach `develop`.** The spec edit lands in the same PR as task A, and task A's commit that emits the fields deletes them.

**The rule, position by position.** `okAt` admits a code point `C` outside `allowed` when `C ∈ maybe` and `maybeOk` holds. `canonicallyOrdered` stays a separate conjunct of the spec.

| `ccc(C)` | What `maybeOk` reads | Admitted when |
|---|---|---|
| 0 | the previous code point `p` (none at the field start) | no `p`, or `Tables.composes p C` is false |
| > 0 | the last starter `S` (nearest `ccc = 0` before `C`) and the marks between `S` and `C` | no starter before `C`; or `S ∉ decomposable` and (`S` does not compose with `C`, or a mark between them has the class of `C`) |

`Tables.composes a b` is Hangul arithmetic (L + V, LV + T) or a row of `composing`. Context-set code points (ZWJ, ZWNJ, bidi marks, isolates, PDI, VS15 and VS16) have class 0, so they are starters that compose with nothing: `é` LRM U+0301 is accepted.

**What is refused.** The rule admits nothing that NFC changes. It refuses NFC-stable text in exactly one case: a `Maybe` mark after a decomposable starter, such as `é` U+0301 or `가` U+0301.

A prototype, not committed, ran the rule, with tables derived from the pinned files, against the normaliser over 20,887,944 (starter or mark, `Maybe`) pairs, 10,978,968 triples and 300,000 seeded strings; no part of that run is in the tree (§3.1, evidence):

- **No unsound acceptance:** it accepted no string that NFC changes.
- **One kind of false refusal:** it refused 471,678 NFC-stable pairs, all of them the case above.

**Clarification of ADR-0004 decision 9.** The decision says "no primary composite for (previous code point, `C`)". Taken literally, that admits non-NFC text.

- **The cause.** Twelve of the 132 `Maybe` code points of UCD 18.0.0 have a canonical decomposition: U+113C5, U+113C7, U+113C8, U+16121–U+16128 and U+16D68 (counted by the reference, `tools/tests/ucd_reference.py`).
- **An example.** U+1611E U+16121 normalises to U+16121 U+1611E. Seeded strings hit 26 such cases.
- **The fix.** `composing` also lists (`a`, `C`) when `(a, d)` has a primary composite, where `d` is the first code point of `C`'s full decomposition. That adds 17 pairs and only narrows the rule. The amendment records it.

**Data (pinned UCD 18.0.0, from the uncommitted prototype).**

| Field | Definition | Size |
|---|---|---|
| `maybe` | `NFC_QC = M` with the other filters of `allowed` | 132 code points, 49 ranges (93 of class 0; the rest in classes 1, 7, 8, 9, 91, 202, 216, 220, 230, 240) |
| `decomposable` | `ccc = 0` with an untagged `UnicodeData` decomposition, plus U+AC00–U+D7A3, within `allowed ∪ maybe` | 12,133 code points, 202 ranges |
| `composing` | primary composites (961), minus (decomposable `a`, mark `b`) (251), plus the 17 decomposition-led pairs: 727 pairs | 560 rows `(b, aLo, aHi)` over 84 second code points |

`maybeWellFormed` checks the structure only, and a failed check makes `WellFormed` false (it fails closed). The four negative kernel cases in `Cases.lean` exercise it. Fidelity of the tables to UCD 18.0.0 is not checked there: it rests on `make tables-check`. It requires:

- `maybe` and `decomposable` sorted;
- `composing` sorted by `pairKey b a = b · 2²¹ + a`, with each component below U+110000, so the key is injective and keeps a row inside one `b`;
- every `composing` second in `maybe`;
- `maybe` disjoint from `allowed`, because `okAt` tries `allowed` first;
- a non-empty `maybe` to come with a non-empty `composing` and with U+AC00 and U+D7A3 in `decomposable`.

`pairKey` lives in `Tables.lean` so that `WellFormed` and the verifier's packing share one definition, and the bridge is literal.

Facts left to the tests (task A):

- every first of a primary composite has class 0;
- every second is in `maybe`;
- no `Maybe` code point of class > 0 has a decomposition;
- every decomposable non-starter is `NFC_QC = No`.

**Lean verifier (task B).**

- **Modules.** The `Maybe` rule goes in a new `Verifier/Maybe.lean`, its bridges in a new `Verifier/TreeBridgeMaybe.lean`, and its kernel cases in a new `VerifierMaybeCases.lean`. `TreeBridge.lean` (406 lines at #178; the order lemmas are in `OrderBridge.lean`) and `VerifierCases.lean` (431) do not grow.
- **Trees.** `Lookups` gains three trees. `maybe` and `decomposable` are ranges with value `1`. `composing` holds key ranges `pairKey b aLo … pairKey b aHi` and is looked up at `pairKey b a`. Hangul is `UInt64` arithmetic, with the subtraction behind `0xAC00 ≤ a`. `!hardDeny c &&` stays leftmost in `okAt`, and `maybe` is looked up only after `allowed` misses.
- **Carried state, no scan back.** Searching `rev` for the last starter would cost O(k²) lookups on a run of k marks (about 20 M fuel for 511 × U+0301). Instead `allOkAt` carries two words: the last starter `ls` (`0x110000` for none) and the previous class `pk`. Both are updated on every code point, the context-set branches included. A single `ccc` lookup gives `k`, checks `pk = 0 ∨ k = 0 ∨ pk ≤ k`, and replaces the verifier's separate `canonicallyOrdered` pass.
- **The `ccc(C) = 0` branch.** It reads `p` from `rev`'s head. When `pk > 0`, `p` is a mark and `C` is admitted. The sentinel never reaches `composing`.
- **The `ccc(C) > 0` branch.** `ls = 0x110000` admits. Otherwise it looks up `decomposable(ls)`, then the blocking test `pk = k`, which is the same as "a mark between has the class of `C`" under canonical ordering, then `composing`.
- **Equivalence, partly closed now.** A bounded exhaustive `decide` proves the verifier's `cpsOk (Lookups.ofTables nfcFixture)` equal to the spec's `cpsOk nfcFixture` on every list of length ≤ 3 over a 12-code-point alphabet (1,884 lists), with starters, decomposable starters, marks of both kinds, ZWJ, LRM and a space. The general proof stays #87's.
- **One builder.** `fill : TreeDepth → (α → UInt64 × UInt64 × UInt64) → List α → RangeTree × List α` fills a tree in order, recursing structurally on the depth (left subtree, root, right subtree), and returns the elements it did not place. It replaces the three `chain*`/`build*` pairs and serves all eight trees through a projection, so no mapped or halved copy of a table is ever made.
  - **Leftovers.** If the budget runs out, the leftover elements become a right chain under a new root, so a table stays whole whatever the budget. A dropped `decomposable` or `composing` row would admit text.
  - **Proofs.** `TreeBridge` re-proves only the in-order lemma, and `find_eq` is reused. A kernel theorem shows that no table of `Tables.v1` overflows `treeBudget`, so F3 never silently measures chains.

**Budget.** These are estimates: today's measurements scaled per node and per tree level. Task C measures them before §6 is rewritten. Each tree node is a 48-byte block, and the trees grow from 1,975 to 2,786 nodes.

| Key | Today | With #178, today's builder | With #178, `fill` (required) |
|---|---|---|---|
| persistent top | 106,104 B of 128 KiB | ≈ 151 KB: **does not fit** | ≈ 136 KB: persistent region becomes **160 KiB** |
| first call (initialisers) | 3,255,649 fuel | ≈ 4.5 M: **over the 4 M gate** | ≈ 1.0–1.5 M |
| worst warm step (1,024 ASCII) | 2,539,271 | — | ≤ 2.6 M (one `ccc` lookup per code point) |
| a field of one `Maybe` mark repeated after a starter | 635,201 (U+0301, refused) | — | ≈ 2.4 M; measured for every `Maybe` code point, the 3-byte and 4-byte ones included |
| whole high-water (F5) | 229,784 B, 43.8 % of 512 KiB | — | ≈ 260 KB: arena becomes **640 KiB** (39.7 %) |

- **Memory.** The linear memory (data about 180 KB, then the arena, the remaining bss and a 64 KiB stack) is about 917 KB of the fixed 1 MiB.
- **Fallback (taken in task C).** The trees are literal constructor terms in `Tables/V1Trees.lean`, built at initialisation rather than emitted as static data: static constructor objects truncate `UInt64` fields on wasm32 unless `LEAN_EMSCRIPTEN` is defined, so the modules of the closure set `compiler.extract_closed false`. Kernel evaluation (`AuditCases`, under `lake build OpenCDR`) proves each term equals its tree built from the list, and the build's static-constructor gate refuses any static object with scalar bytes in the closure.

**Generator and Rust twin (task A).**

- **Derivation.** `derive.py` derives the three fields from the files already pinned. `Full_Composition_Exclusion` comes from `DerivedNormalizationProps.txt`, the decompositions from `UnicodeData.txt`, and the Hangul span from its `First`/`Last` rows.
- **Lean output.** `render_lean.py` emits the fields. The `[]` defaults are deleted from `Tables.lean` in the same commit, which adds kernel checks: the three `Tables.v1` fields are non-empty, and `textOk Tables.v1` accepts U+0995 U+09BE and U+0915 U+093C and refuses `é` U+0323.
- **Rust output and pins.** `render_rust.py` emits `MAYBE` only (`DECOMPOSABLE` and `COMPOSING` are Lean-only since attempt 2 of #178). `GENERATOR_VERSION` becomes 2, and `sources.py` pins `CompositionExclusions.txt` (18.0.0, SHA-256).
- **Rust classification.** `tables::text` gains `TextClass::Maybe` (after `Allowed`, before `Disallowed`) and nothing else: no Rust copy of the rule until the Rust reference (#133) needs one. `img_4_a_maybe_mark_is_disallowed_until_the_pair_table_lands` becomes a `Maybe`-class test.
- **Honest decoder.** `opencdr-metadata`'s filter keeps `Allowed` starters only. It stays a strict subset of the verifier, so an honest decoder still drops Bengali vowel signs until #174 widens the filter.

**Evidence.** No test re-implements `maybeOk`. The shipped module is judged on the kernel (`VerifierMaybeCases`, against the spec's cases) and on streams (the committed vectors, `scripts/verifier-smoke.py` group viii, and the `--differential` mode). The Python side judges a stream by NFC stability, from the in-tree reference normaliser, and by one documented case; it has no copy of the rest of the rule. The rule is tested against an independent normaliser, not proved.

1. **A version-matched reference normaliser** (`ucd_reference.py`, task A). About 40 lines of UAX #15 decomposition and composition, built from the pinned 18.0.0 files. `Full_Composition_Exclusion` comes from singletons, non-starter decompositions and `CompositionExclusions.txt`, not from the derived property. Python's `unicodedata` (17.0 under Python 3.15) cross-checks it on every code point both assign. The 34 marks new in Unicode 18 are covered by the reference alone.
2. **Table fidelity** (`tables_exhaustive.py` test methods, so `make tables-check` runs them, task A).
   - The reference derives `maybe`, `decomposable` and `composing` independently. `Maybe` is the composition seconds, Hangul V and T, and the decomposition-led code points, checked against `NFC_QC = M`.
   - Every code point and every pair must match the generator.
   - The structural facts above are asserted.
   - The sizes 132, 202 and 727 are pinned.
3. **The rule on the shipped module** (`verifier-smoke.py`, group viii, and `--differential`). The committed vectors (`scripts/verifier-vectors.json`: 3,000 streams, seed 1) are replayed through the shipped module by every `make verifier`. A stream is one to five tokens: a `Maybe` starter or mark, one of the twelve `Maybe` code points that have a canonical decomposition, or a context token that is valid by construction (a ZWJ after a virama, a ZWNJ between a beh and an alef, a VS15 or VS16 after an emoji base, an LRM, RLM or ALM, a balanced isolate). The expected verdict is the reference's: accepted exactly when the stream is NFC-stable and is not the documented refusal. That refusal, a `Maybe` mark whose last starter is decomposable, is the one case in which the rule refuses NFC-stable text. `--write-vectors` regenerates the file, and writes it only when the module agrees with the reference on every stream. `--differential N` judges N live streams (default 200,000; opt-in, minutes of run time). No test runs triples of this rule on the shipped module, and no test runs the full pair set against it: `tables_exhaustive.py` checks the composing pairs (item 2).
4. **Fuel.** The U+0301 family becomes an accepted run, with the refused control `é` U+0323. One family fills a field with each `Maybe` code point after a starter, and F3 records the maximum. Hangul trailing-jamo runs are added.
5. **Kernel cases and mutants.** `Cases.lean` holds the spec cases on `nfcFixture`. `VerifierMaybeCases.lean` (task B) runs them through the verifier. Each new mutant must flip at least one case and one smoke property:

   | Mutant (of the verifier's source, one at a time, in a scratch copy) | Killed by: `lake build OpenCDR.IR.VerifierMaybeCases` fails on a part-1 case |
   |---|---|
   | M1: drop `!inRanges decomposable` | `é` U+0323 (the spec refuses it) |
   | M2: drop the blocking clause | e U+0316 U+0323 (the spec accepts it) |
   | M3: drop the decomposition-led composing row (U+16121) from the verifier's tree | U+1611E U+16121 (the spec refuses it) |
   | M4: the `ccc = 0` branch ignores `composes` | U+09C7 U+09BE (the spec refuses it) |
   | M5: `maybe` checked before `hardDeny` | U+202E in `hardDenyFirstFixture` (the spec refuses it) |

   The mutants are not in the tree; the record is this table, from attempt 2 of #178 (task C2). Each mutation failed the build of `VerifierMaybeCases`, and the five kills are in the part-1 cases, so the fifth transcription of the rule was deleted.

**Order and writers.** A, then B, then C, in one worktree. B's `Tables.v1` cases need A's generated data, and C measures B's module. A (Cargo) and C (`make verifier`, Cargo) run one at a time.

**Landed (#178, task C).** The shipped verifier admits `Maybe` code points, and `make verifier` accepts the honest rows (the smoke's U+0301 family, the documented refusal of U+00E9 U+0323, the families of the table of §6 F3). The "Known gap" warning is removed from `proofs/README.md`, the F3, F5 and F2 rows of §6 carry the measured values, and `runtime.c`'s header comment has the sizes.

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
2. Kernel cases: `Cases.lean` and the verifier's cases (#87, `VerifierCases.lean` and the others).
3. Bignum-trapping differential fuzzing: slice 4.
4. An independent reference verifier: the Rust one in `opencdr-ir`, slice 4.
5. Bignum: the audit and runtime rules above, with no emitted-C text check.
6. Tables in their final representation: slice 2.
7. T1–T5 proved; arena fit recorded as the measured F5. T1 covers whole accepted streams, not an accepted prefix (#333).
8. Link and artifact checks: ADR-0004 decision 6.

**Verifier subset.** The research subset stands, with these changes, all checked by `#assert_verifier_subset`:

- parameters and state are word records (3 and 8 × `u64`), not arrays;
- no `UInt16`, `UInt32`, `UInt64` or `USize` value becomes a `Nat`, and neither `Wire.field`, `leNat` nor `RawParams.ofBytes` is used, so loops are bounded by the window (4,096), a literal table or a byte value. The audit does not bound nesting; the F3 worst-case fuel does;
- no well-founded recursion, `partial`, `opaque` or `unsafe`;
- primitives come only from a reviewed allow list of `Init`, `Std` and `Lean` names (one of ours is refused), which is the trusted `lean.h` surface; `native_decide` is refused in every module that imports the audit.

## 5. Non-vacuity: the mutant set

`make proofs` applies each patch under `proofs/mutants/` to a scratch copy. Each one must fail the proof build, the audit, or a kernel or differential case. The spec column runs now (`scripts/proofs-mutants.sh`, #131; kill table below); the verifier column runs now (#275 D2: the fifteen patches `v01`–`v15`, killed by two groups each; the table below).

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

**Kill table of the spec column (#131).** `scripts/proofs-mutants.sh` first builds the unmutated tree, which must pass. It then applies each patch of `proofs/mutants/` exactly (no fuzz) to its own scratch copy. A mutant counts as killed only when `lake build` fails in a file its `Killed-by:` line names. A failure elsewhere, a patch that no longer applies, a passing build or a timeout fails the run. Rows s01–s12 are the §5 column; s13–s24 were added by #131 for the definitions that column did not cover. Run of 2026-12-06: 24 killed of 24, `exit 0`, about four minutes.

| Patch | Mutant | Killed at | Why it dies |
|---|---|---|---|
| s01 | `frame_count` written as `u16` | `Proofs/Canonical.lean`, header field equalities | T4 is false (65,536 frames read back as 0) |
| s02 | `isolatesBalanced` accepts a final depth > 0 | `Proofs/Bidi.lean`, `xRun_balanced` | T5 is false |
| s03 | `hardDeny` without U+202A–U+202E | `Proofs/Bidi.lean`, `okAt_bad`; also `AuditCases` | T5 is false for a table admitting RLO |
| s04 | balance check dropped from `cpsOk` | `Proofs/Bidi.lean`, `cpsOk_bidi_contained` | T5 is false (stray PDI) |
| s05 | `canonicallyOrdered` uses `<` | `Cases`, `a U+0316 U+0316` accepted | refuses NFC text |
| s06 | VS1 admitted after a base | `Cases`, `U+2764 U+FE00` refused | admits a selector outside the set |
| s07 | ZWJ asks about the code point after it | `Cases`, ZWJ after virama accepted | refuses a conjunct |
| s08 | `bandCount` rounds down | `Cases`, the minimal gray8 stream | drops the short last band |
| s09 | `BAND_BYTES = 262144` | `Spec.lean`, `FitsBand` for every layout | a 16-bit RGBA row no longer fits |
| s10 | `metaOk` without `fieldKept` | `Cases`, out-of-mask field refused | admits a field the mask excludes |
| s11 | `Params.ok` without the mode/mask equivalence | `Cases`, "mode none with a mask" | admits a mask under `none` |
| s12 | `Params.bytes` writes the mask as `u8` | `VerifierCases`, `verdict pk` with field 11 | bits 8–13 never reach the verifier |
| s13 | `frame_count < 2³²` dropped from `pageOk` | `Proofs/Canonical.lean`, the bound | T4 is false (2³² read back as 0) |
| s14 | T4's proof replaced by `sorry` (audit) | `Theorems.lean`, `#assert_standard_axioms` | the default build refuses `sorryAx` |
| s15 | `max_width ≤ 65,535` dropped from `Params.ok` | `Proofs/Canonical.lean`, the width bound | T4 is false (width 2³²) |
| s16 | the delay bound dropped from `animFrameOk` | `Proofs/Canonical.lean`, the delay bound | T4 is false (delay 2³²) |
| s17 | the text cap dropped from `metaValueOk` | `Cases`, 65-byte `camera_make` refused (case added by #131) | `parse` ignores `byte_len`, so T4 cannot pin the cap. Before the new case only the verifier's verdict pairs (`VerifierCases`, over-cap text) killed it, so the cap was pinned through the verifier, not by a spec case |
| s18 | `frame_count` and `loop_count` swapped in the header | `Proofs/Canonical.lean`, header field equalities | T4 is false |
| s19 | `maybeOk` without the decomposable-starter refusal (M1's spec twin) | `Cases`, `é U+0323` refused | admits non-NFC text |
| s20 | `composes` without Hangul arithmetic | `Cases`, `U+1100 U+1161` refused | admits non-NFC text |
| s21 | `fieldKept` at bit `id` (spec twin of the #87 row) | `Cases`, mask 1 admits field 1 | the mask names the wrong field |
| s22 | metadata ids non-decreasing | `Cases`, `[make, make]` refused | admits a repeated field |
| s23 | isolate depth 5 | `Cases`, depth 5 refused | admits deeper nesting than pinned |
| s24 | every band full height | `Cases`, the minimal gray8 stream | writes rows past the picture |

The first run killed s06 and s10 outside their listed files. In each, a proof broke on the order of `okAt`'s branches or of `metaOk`'s conjuncts, although T5 and T4 still hold under those mutants, and the case files that import `Theorems` never built. `okAt_bad` (`Proofs/Bidi.lean`) now evaluates the twelve refused code points one by one. `metaOk_entries` and `pageFits_of_ok` (`Proofs/Canonical.lean`) take conjuncts by name, not position. A proof now fails only where its theorem stops holding. When the killer is T4 or T5, the case files downstream of `Theorems` do not build, so those mutants have one killer, not two.


**Kill table of the verifier column (#275 D2).** The fifteen patches `proofs/mutants/v01`–`v15` break one rule each of the shipped verifier (`proofs/OpenCDR/IR/Verifier/*.lean`, `proofs/OpenCDR/Verifier.lean`). A verifier mutant is killed only when both groups fail in a file they name (ADR-0004, #87 amendment): the **case** group is a kernel-evaluated case file that does not import a proof (`decide +kernel` through `Abi.run`), and the **proof** group is the `Sim` module whose proof the rule feeds. A mutant that one group alone kills is `SURVIVED-ONE-GROUP` and fails the run. All fifteen are killed (the first error of each group, from the run of `scripts/proofs-mutants.sh`):

| Mutant | Rule broken | Case group (first error) | Proof group (first error) |
|---|---|---|---|
| v01 rows-length-unchecked | Rows body length not checked | `VerifierCases.lean:289` | `Sim/StepRows.lean:131` |
| v02 unknown-tag-skipped | a frame with tag bit 15 is skipped | `VerifierKillCases.lean:37` | `Sim/StepFrames.lean:165` |
| v03 width-strict-bound | `width < max_width` | `VerifierCases.lean:380` | `Sim/StepHeader.lean:314` |
| v04 pixels-bound-removed | `width × height ≤ max_pixels` dropped | `VerifierCases.lean:280` | `Sim/StepHeader.lean:307` |
| v05 stray-pdi-accepted | a PDI with no open isolate | `VerifierCases.lean:309` | `Sim/TextBridge.lean:113` |
| v06 zwj-checks-next | ZWJ reads the next code point | `VerifierCases.lean:180` | `Sim/TextBridge.lean:51` |
| v07 zwnj-no-transparent-skip | ZWNJ right context does not skip T | `VerifierKillCases.lean:44` | `Sim/TextBridge.lean:57` |
| v08 frame-after-end-accepted | a frame after End is accepted | `VerifierCases.lean:219` | `Sim/Run.lean:182` |
| v09 finish-without-end | `finish` ignores the phase | `VerifierCases.lean:218` | `Sim/Run.lean:52` |
| v10 meta-order-nonstrict | Meta ids may repeat | `VerifierCases.lean:297` | `Sim/StepMeta.lean:68` |
| v11 gcd-check-removed | rational fields not reduced | `VerifierCases.lean:298` | `Sim/Gcd.lean:199` |
| v12 meta-mask-check-removed | a field's bit in `meta_fields` not checked | `VerifierMaskCases.lean:52` | `Sim/StepMeta.lean:191` |
| v13 meta-mask-bit-id | the mask tested at bit `id` | `VerifierCases.lean:191` | `Sim/StepMeta.lean:191` |
| v14 mask-bits-14-15-unchecked | the reserved bits of `meta_fields` | `VerifierMaskCases.lean:103` | `Sim/Params.lean:59` |
| v15 mode-mask-one-way | the mode/mask equivalence one-way | `VerifierMaskCases.lean:94` | `Sim/Params.lean:59` |

No mutant is killed by its proof alone or its case alone: the table is the evidence that each rule is both tested and proved. The two cases of `VerifierKillCases.lean` exist because no existing case refuses an unknown tag (v02) or accepts a ZWNJ across a transparent mark (v07); the others reuse the existing case files. The run is about seven minutes with three workers.

## 6. Fallback conditions (ADR-0004 decision 7)

`make proofs-measure` (`scripts/proofs.sh measure`, #87) prints one `key=value` line per key.

- **What is measured.** Everything runs on the shipped module except F5. F5 uses a separate measurement build (one extra export, hash recorded), because the shipped module has exactly four exports.
- **The thresholds.** The strategist fixed them at acceptance and set them toward keeping Lean-first. They are loosened from the research: 5 → 10 days, 500 → 800 lines.
- **The "Gate" column.** "red" means `make proofs` fails as soon as the row fails, whatever its window.
- **The "Spike" column.** It holds the values measured on 2026-12-05 on the research toy (whole-buffer ABI, not the window ABI). "#87" marks keys that only the real verifier can produce, so they are evaluated at #87's gate.

| # | Switch to Rust + Aeneas if | Keys and how they are measured | Gate | Spike |
|---|---|---|---|---|
| F1 | a divergence traced to the emitter, `lean.h`, shims or runtime is not removed within **10 working days** | `diff_unexplained`: count from the differential suite (wasm vs Rust reference vs bignum-trapping native vs kernel cases). `divergence_age_days`: age of the oldest open issue labelled `area:proofs` and `divergence`, from `gh issue list --json createdAt` | red on `diff_unexplained > 0` | 0 (16 of 16 cases, 8 kernel examples); age #87. Trusted base: the compiler's static constructor emission for scalar fields on wasm32 is checked by the build scan (`scripts/verifier-build.sh` refuses any static `lean_ctor_object` in the closure whose `m_cs_sz` has a non-zero scalar tail after its pointer and `size_t` terms, or that is written with `LEAN_SCALAR_PTR_LITERAL`; the matcher is first run on synthetic lines of each form, and the scan does not run if that control fails; before the fix of attempt 2 it refused five symbols, and it passes now) |
| F2 | trusted C exceeds **800 lines**, or the runtime needs an object kind beyond constructors and init-time arrays | `trusted_c_lines`: `cat runtime.c glue.c shim/**/*.h \| grep -cv '^[[:space:]]*$'`; `leanh_functions`: `lean.h` functions present in the link map; `object_kinds`: allocator symbols present in the link map | escalate | Measured at #178 (attempt 2, task C2): `trusted_c_lines` **408** (`runtime.c` and `glue.c`; there is no shim; 402 at #245, the growth is the header comment), so 392 lines of room. `leanh_functions` 11 (13 at #245, 12 at task C). The allocator symbols are unchanged: `lean_alloc_object`, `lean_alloc_small_object_core`, `lean_free_object`. The object kinds are constructors and one scalar array. The closed constructor terms of the verifier are built at initialisation: every module of its closure sets `set_option compiler.extract_closed false`, and the build's static-constructor gate (`scripts/verifier-build.sh`) refuses any static object with scalar bytes |
| F3 | module over **1 MiB**, one step over **4,000,000 fuel**, or over **10×** the Rust reference compiled to wasm on the same case | `wasm_bytes`; `max_step_fuel` and `ratio_vs_rust` are the maximum over the worst-case family and the fuzz corpus, under the pinned wasmtime and the engine of `images-ir.md` §6.1. The family: 1,024-byte text of 4-byte scalars; depth-4 isolates; the longest `T` run; the longest run of `Maybe` marks; a refused 4,096-byte frame; a `Rows` frame of `8 + BAND_BYTES` | escalate | Measured by `scripts/verifier-smoke.py` group vi at #178 (attempt 2): `wasm_bytes` 233,842, 0 imports, 1 MiB memory (#245: 132,998; the trees are code now, not data). The first call of an instance, which runs the module's initialisers and builds the literal range trees, is **589,588** fuel: 15 % of the gate (of which 36,018 is the module's own initialisation and 537,254 the 2,786 tree nodes; #245: 3,255,649 with the trees built from the lists, and the list build measured 3,878,247 at #178 before task C). The worst warm step is **2,700,861** fuel (1,024 one-byte ASCII scalars, 68 % of the gate; #245: 2,539,271; the rise of about 130,000 is the `Carry` that the verifier now allocates per code point). The worst step of a fresh document, the first Meta step on a fresh instance for the worst family, is **2,715,012** fuel, and it is gated on its own. Other families: 4-byte emoji 983,101; CJK B 1,001,277; CJK G 959,037; combining U+0316 1,552,632; longest U+0301 run (accepted) 2,328,330; ZWNJ 1,670,140; VS16 1,174,481; 1,024 U+0020 2,700,861; Hangul run (341 syllables) 1,275,983; depth-4 isolates 981,441; longest `T` run 1,801,162; refused 4,096-byte frame 1,118,639. The gate is enforced on the worst warm step, on the first call, on the first document's step and on the largest call of the whole run. Before #245 the worst step was 30,359,361 fuel (1,024 4-byte scalars, U+30000) and the first call 34,132. The `Rows` family and `ratio_vs_rust` are #87's |
| F4 | no independent oracle within **10 working days** of the first commit of `proofs/OpenCDR/Verifier.lean` | `oracle_present` (1 when the Rust reference differential runs and passes); `oracle_age_days`; `oracle_cases` (named theorems under `OpenCDR.Verifier.Cases`; slice 3 adds the counting command) | escalates, never red (ADR-0004 decision 7; measure-only in `make proofs-measure`) | #87 and slice 4 |
| F5 | the arena high-water mark grows at all with frame count (`hw_1m > hw_1k`), or exceeds **50 %** of the arena | `arena_bytes`, `hw_1k`, `hw_1m` (after 2¹⁰ and 2²⁰ frames), `hw_max` (worst-case family and fuzz corpus) | red | Measured by `scripts/verifier-smoke.py` group vii at #178 (attempt 2). `arena_bytes` 655,360 (640 KiB, `runtime/runtime.c`): the persistent region is 160 KiB, its top 137,512 bytes after initialisation (**83.9 %** of the region; the 2,786 tree nodes take 133,728 of them, in 48-byte blocks); the transient region is 480 KiB (491,520 bytes), its peak 123,736 bytes (**25.2 %** of it: the per-frame bound of group vii is 75 % of the transient region, `TRANSIENT_GATE`, and this is well inside it; one 1,024-byte ASCII frame; a refused 4,096-byte frame, 123,368). **The 50 % bound applies to the whole high-water**, persistent top plus transient peak: 261,248 bytes, **39.9 %** of the arena. #245: 524,288 bytes (512 KiB), persistent top 106,104, transient peak 123,680, whole 229,784 (43.8 %). Before #245: 262,144 bytes, persistent top 1,544, transient peak 123,680, whole 125,224 (47.8 %). `hw_1k`, `hw_1m` (the growth probe) and `hw_max` over the fuzz corpus are #87's |
| F6 | any hostile field value traps instead of returning a non-zero code, unfixed within **10 working days** | `hostile_traps` and `hostile_accepted` over the probes listed by `hostile_fields` (#275 D2): 2³¹ and 2³²−1 in each header `u32` field (width, height, frame_count, loop_count, meta_count, page_count) and in the params' `max_width` and `max_height`; 2⁶³ and 2⁶⁴−1 in `max_pixels` and in the `meta_fields` word (#181); 2³¹, 2³²−1, 2⁶³ and 2⁶⁴−1 as the `len` of `opencdr_verify_step` (must refuse); one Meta frame whose `byte_len` is 2³²−1 (must refuse). Both keys must be `0`. The `u16` header fields (layout, colour space) are not probed: their range is the whole `u16`, which the verifier reads by its width | red on `hostile_traps > 0` or `hostile_accepted > 0` | #87; oversize allocations trapped as designed |

Notes on the rows:

- **Measured (#275 D2, `make proofs-measure`, one run on this machine).** F1: `diff_unexplained=0` over 20,000 fresh streams and the 3,000 committed vectors. F2: `trusted_c_lines=408`, `leanh_functions=9` (the lean-symbol rows of the link map's In column; the count of 11 in the table above is from the task-C method, and the two are not reconciled), `object_kinds=3`. F3: `wasm_bytes=233,842`, `max_step_fuel=2,715,012` (the first document), `first_call_fuel=589,588`; `ratio_vs_rust` needs #133. F4: `oracle_present=0`, `oracle_age_days=1` (working days since 2026-12-05), `oracle_cases=242`. F5: `arena_bytes=655,360`, `hw_max=261,248`, `hw_1k=hw_1m=163,680` (`hw_growth=0`: no growth with frame count). F6: `hostile_traps=0` and `hostile_accepted=0` over 25 probes (the fields are listed in the F6 row and in the `hostile_fields` line). Escalations: none.
- **F4.** A missing oracle is first a staffing problem. F4 is an oracle row: it escalates and never turns `make proofs` red (ADR-0004 decision 7; the earlier "red" cell is corrected here). Rust + Aeneas would need an independent check too, so the strategist re-plans slice 4 before considering a switch.
- **Proof effort is not a trigger.** Aeneas would need the same T1–T5 over translated Rust, with a larger trusted base.
- **What Aeneas measured on the toy, for comparison.** `return` inside a loop was refused, `from_le_bytes` is an unmodelled external, Mathlib takes 7.0 GB, and no T2 proof exists.

## 7. `make proofs` and the #87 handoff

```console
$ make proofs           # scripts/proofs.sh: the nine steps below, cheapest first, stopping at the first failure
$ make proofs-measure   # the keys of §6, one key=value line each (the nightly job's summary)
```

`make proofs` (#275) runs, in order:

1. **toolchain**: `lake` is present (elan is installed when absent, `ensure_lean` in `scripts/lean-toolchain-pin.sh`), the installed Lean matches `proofs/lean-toolchain.sha256` (the digest covers `bin/leanchecker` too), and `bin/leanchecker` is there.
2. **statements**: the 47 files of `proofs/statements.sha256` hash to their pins: the statements, the default targets, the toolchain pin, the gate's scripts, the checker and its expected report, the audit cases, and every spec mutant patch. A new or removed patch fails the step, as an edited one does. A change is a reviewed diff of the pin (`bash scripts/proofs.sh --update-statements`).
3. **checker**: `proofs/Checker.lean`, a program that imports only `Lean`, is built out of tree in a temporary directory with the pinned toolchain (its own olean is replayed there). Nothing of the package is built here, so the binary that decides the report is not a product of the package build.
4. **build**: `lake build --wfail` (the default targets `OpenCDR` and `Gate`), in a process group that is killed when the build ends.
5. **report**: the pinned files and the checker binary are checked against what the statements step and the checker step recorded, after the build; the checker runs over the package's built oleans (`LEAN_PATH`). It prints the eight statements with their types and axioms, the package scan (the theorems of `OpenCDR*` and `Gate`, the declared axioms, the non-standard axioms used), and the closure of definitions the statements unfold. Its report must equal `proofs/gate-expected.txt` exactly; the report ends with the SHA-256 of the closure dump (a file of every type and definition value in the closure), which the step computes.
6. **gate**: `lake env lean Gate.lean` prints exactly the eight `gate checked` lines, in order, then `package axioms: 2000 theorems use only the standard axioms` (the belt: a package module can override `#gate_check` with its own syntax, so the report of step 5 is the check).
7. **kernel**: `leanchecker` replays every module Lake built (every `.olean`, the checker included), except the umbrella `OpenCDR`, which must hold imports only. Every import of every source file must be Lean, Init, Std, Lake or a module Lake built, and a built module without a source file fails the step. A replay that ends on a signal (exit 128 or more) is run once more, at most twice per module, and the step's summary counts the retries; a normal non-zero exit is leanchecker's verdict and is never retried, and a second signal fails the step with the diagnostics of the last attempt.
8. **tables**: `tools/gen_ucd_tables.py --check` (the Lean tables are the pinned UCD 18.0.0 generation).
9. **mutants**: `scripts/proofs-mutants.sh`, every spec mutant of `proofs/mutants/` killed (the verifier column, `v01`–`v15`, is in section 5 since #275 D2). Each patch is applied to its own scratch copy of `proofs/` (the build products copied too), and only the modules its `Killed-by:` line names are built: three workers, `lake build <modules>`. The kill rule is unchanged: a build failure whose first error is in a named file is a kill; a failure elsewhere is OUTSIDE; a pass is SURVIVED. The 27 spec mutants: the full default build took 1147 s on one run; the targeted build took 135 s, with all 27 killers (location and statement) identical.
10. **verifier**: `dist/verifier/verifier.wasm` is current; the step reports `rebuilt` when the stamp or the module changed across its `make` call, and `current` otherwise.
11. **pins**: the pinned files still hash to what step 2 recorded; a rewrite during the run fails here.

**What the gate does not settle.** Building the package elaborates every unpinned file under `proofs/`, and elaboration runs arbitrary code. Steps 3 to 5 are built to keep that code from deciding the verdict (an out-of-tree checker over the oleans, and the build's process group killed when the build ends); a child that calls `setsid()` escapes the group, and a kernel-valid olean that changes nothing the checker reads passes. Unpinned sources need a human review before merge. Owner decision #312 went against CODEOWNERS and against a merge-pr rule for the gate: the gate protects against accidents and statement drift, not against a PR that edits its own gate.

`--only STEP` runs one step as a development aid; its summary says it is not a gate result. `make proofs` runs no flag.

`make proofs-measure` (#275 D2) is the measurement of section 6: it reads the build's smoke output (checked against the module's sha256) and probes the shipped module, and prints one `key=value` line per key. It is not part of `make proofs`; the nightly job puts its output in the job summary.

- **#87 wrote** `proofs/OpenCDR/Verifier.lean`, importing `Wire`, `Tables` and `Abi` only (`Tables/V1.lean` imports `Tables` only; Gate excludes `Spec` and `Text` from both). It defines `build : Tables → VerifierAbi`, `certified`, `tables_wellFormed`, the `@[export]` wrappers and `exports_eq`.
- **The C runtime and glue** go in `crates/opencdr-verifier/runtime/`.
- **The mutant patches** go in `proofs/mutants/`.
- **The module's exports** are `memory`, `opencdr_window`, `opencdr_verify_step` and `opencdr_verify_end` (`images-ir.md` §4.2).
- **The differential smoke** is the fixed cases plus 60 s of fuzzing, and it runs in `make proofs` only; long fuzzing is a scheduled job.

## 8. Slices

1. **T4 and the spec sign-off** (`proofs/**`; architect or implementer). Prove `canonical`; the independent person review of §2 signs off; add the spec mutants of §5. After #87, `lake build Gate` passes (T1 and T2 proved). **Status (#131):** T4 proved; the spec mutants run (§5, 24 of 24 killed); the checklist is filled by an independent agent reviewer ([ir-proofs-review.md](ir-proofs-review.md)); `Gate` has been green since #87 (T1 and T2 proved). Sign-off: the owner signed off `Spec.lean`, `Text.lean` and `Wire.lean` (#269).
2. **Table generator** (`tools/gen_ucd_tables.py`, `crates/opencdr-ir/src/tables/v1.rs`, `proofs/OpenCDR/IR/Tables/V1.lean`). One `uv` script writes both, from the pinned UCD files with SHA-256 recorded. `make tables-check` regenerates and diffs. It also runs the §4 exhaustive tests.
3. **Lean verifier, T1 and T2** (#87). Covers `Verifier.lean`, the wasm build in `crates/opencdr-verifier/`, `scripts/proofs.sh` (with `measure`), and the `proofs` and `proofs-measure` Makefile targets (`proofs` joins `GATES` and `check`). It also adds the verifier mutants and the allow list.
4. **Reference verifier and differential** (`crates/opencdr-ir`). Covers the Rust reference written from the spec by an author who did not write the Lean verifier, its fuzz and mutation gates, and the differential: wasm, Rust, bignum-trapping native, the spec's `parse` against the encoder's reader. The implemented differential, its gates and the follow-ups are in [ir-reference-verifier.md](ir-reference-verifier.md).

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

**#178 amendment (§3.1).**

| Finding | Resolution |
|---|---|
| sec 1, arch 2: the oracle is Unicode 17 while the tables are 18.0.0 | the primary oracle is a reference normaliser built from the pinned 18.0.0 files; `unicodedata` cross-checks it on the overlap. The 34 marks new in Unicode 18 are covered by the reference only. **Partly declined:** "fail if `unidata_version` differs" would fail today, since no Python ships 18.0 |
| sec 2, arch 1, arch 9: a missing or overlapping table fails open; temporary defaults | `Tables.maybeWellFormed`: `maybe` disjoint from `allowed`; every `composing` second in `maybe`; a non-empty `maybe` requires a non-empty `composing` and the Hangul span in `decomposable`. Four negative kernel cases. Defaults are deleted by task A's commit, and the spec edit ships in the same PR. `Tables.v1` kernel cases move to task A |
| sec 3: the security paragraph overclaims | reworded: the property is differentially checked, not proved; a wrong table can admit `Co`, `Cn` or a non-ignorable invisible mark, but never `Cc`, `Cf`, `Zl`, `Zp`, a default ignorable or a bidi control |
| sec 4: carried-state gaps | §3.1 fixes `p` from `rev`'s head, admits after a mark, keeps the sentinel out of lookups, and updates the state on context-set branches |
| sec 5: kernel coverage | added: e U+0316 U+0301, 가 U+0301, U+09C7 U+0316 U+09BE, `é` LRM U+0301, U+0316 U+0301, U+0BC7 U+0BBE |
| sec 6: smoke too thin, generator common-mode | edge sample over every range of `maybe`, `decomposable` and `ccc` and every `composing` row; the oracle is the reference normaliser; the full pair set runs at the epic gate |
| sec 7, arch 10: fuel worst case; U+0301 family flips | one family per `Maybe` code point (3- and 4-byte included); U+0301 becomes accepted, with the refused control `é` U+0323 |
| arch 3, arch 8: a fourth copy of the rule | no transcription: tests check properties of the shipped module against a normaliser; Rust gets `TextClass::Maybe` and the generated constants only. **Declined:** a shared golden-vector file, since the Lean cases are the one owner of the expected verdicts |
| arch 4: no link between the fused pass and `cpsOk` | bounded exhaustive `decide` (length ≤ 3, 12 code points, 1,884 lists), task B |
| arch 5: no mutants | M1–M5 in §3.1 |
| arch 6: file size | `Verifier/Maybe.lean`, `Verifier/TreeBridgeMaybe.lean`, `VerifierMaybeCases.lean` |
| arch 7: builder copies | one generic `fill` with a projection for all eight trees; a no-overflow kernel theorem on `Tables.v1` |
| arch 9 (process): `TESTING_PLAN.md` gate | **declined**: no new user-facing surface. IMG-4, validated on #127, already says kept text is "plain, readable, normalised text"; #178 removes a false refusal under it |
| arch 11: `tables-check` wiring | the new checks are `tables_exhaustive.py` test methods |
| arch 12: estimates; static-data claim | labelled as estimates measured by task C. The trees are literal constructor terms built at initialisation, not static data: static constructor objects truncate `UInt64` fields on wasm32 unless `LEAN_EMSCRIPTEN` is defined; the build's gate checks the emitted C |
| arch 13: `pairKey` in the spec | **declined**: `WellFormed` and the verifier share the one definition, so the bridge is literal; `Tables.lean` is data-only and verifier-importable |
| arch 14: slicing order | "Order and writers" in §3.1 |

**#131 (T4, the spec review, the spec mutants).** T4 is proved with no spec change: every field `docOk` admits already fits its wire width. `review-arch` reviewed the diff; `review-sec`, as independent reviewer, filled [ir-proofs-review.md](ir-proofs-review.md), and its findings and resolutions are in §7 of that page.

| Finding | Resolution |
|---|---|
| arch B1, M1: a mutant can be killed for the wrong reason (s10, s13 broke proofs by conjunct position) | `metaOk_entries`, `pageFits_of_ok` and `okAt_bad` no longer depend on positions; the runner checks the killer's file and prints the line; the kill table records each line (§5) |
| arch M2, m4, m5: no baseline, fuzz allowed, no timeout | the runner builds the unmutated tree first, applies with `--fuzz=0`, and bounds each build (`MUTANT_TIMEOUT`) |
| arch M3: audit mutants cannot be killed (axiom checks only in `Gate`, which the default build skips) | the T4, `safeIRb_iff` and T5 axiom checks moved into `Theorems.lean`; mutant s14 (`sorry` in T4) is killed by them |
| arch M4: `Gate` checked names, not statements | `Gate` states `t1_t2` (T1 and T2 for every well-formed table) and `v1_wellFormed` and checks them by term. `exports_eq` stays a name, because its statement depends on #87's export wrappers |
| arch M5: "one byte form" overclaimed for T4 | reworded in `Theorems.lean` and the ADR-0004 T4 row: T4 gives one reading per stream; one byte form per document is `SafeIR`'s definition |
| arch M6: guardrail lines missing on T1, T2, T5, `safeIRb_iff` | each states what it rules out and who relies on it |
| arch M7: kill table claimed before it existed | §5 has it |
| arch M8: unmutated definitions | s13–s24 added; s17 led to a new spec case (the text cap). **Deferred to #87:** the verifier column of §5 and M1–M5 of §3.1 as committed patches (most are killable now by `VerifierCases`, `VerifierMaskCases` and `VerifierMaybeCases`; T1 and T2 are needed only for the rest), `le` endianness, and the data rows (`layoutsV1`, `metaFields`, `Params.flags`) |
| arch m1, m2, m6, m7, m8, n1, n2 | duplicate `le_length`/`u32_length` removed from `VerifierCases`; the `scoped` simp note names `open OpenCDR.IR.Proofs`; unused hypothesis dropped; docstring bound corrected; README wording; s07 renamed; W16 byte count |
| arch m3: the runner skips the toolchain pin | **declined here**: the pin guards the emitted C; `make proofs` (#87) runs it once before every Lean step, the mutants included |
| arch n3, n4, n5 | **declined**: the two `Proofs` namespaces never meet (`Theorems` names both in full); the list lemmas move when a second proof needs them; the `metaFields` lookup lemma is small and kernel-checked |
