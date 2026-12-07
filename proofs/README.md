# IR v1 proofs

```console
$ make proofs                           # the whole Lean gate (scripts/proofs.sh): the steps below, first failure stops
$ cd proofs && lake build --wfail       # the default target (spec, proofs, verifier, cases, audits): no warning, no `sorry`
$ lake env lean Gate.lean              # the final gate (also a default target): prints `gate checked <name>` per check
$ ../scripts/proofs-mutants.sh          # the spec mutants of ir-proofs.md §5: every one must be killed
$ lake env lean OpenCDR/IR/Cases.lean   # re-run only the spec's kernel-evaluated cases
$ lake env lean OpenCDR/IR/VerifierCases.lean   # re-run only the shipped verifier's cases
```

`make proofs` (`scripts/proofs.sh`, #275) runs these steps, in order: **toolchain** (the pin, `bin/leanchecker` present, `setsid` and `timeout`), **statements** (the statement pin `statements.sha256`, 47 files; the hashes, the expected report and the expected lists are copied into the run here), **checker** (`proofs/Checker.lean` is built out of tree, in a temporary directory, with the pinned toolchain, and its own olean is replayed), **build** (`lake build --wfail`, in a process group that is killed when the build ends), **report** (the pinned files and the checker binary are unchanged since they were recorded; the checker reads the package's built oleans; its report, and the hash of the closure it dumps, equal `gate-expected.txt`), **gate** (`lake env lean Gate.lean`: the eight `gate checked` lines and the axiom line, exactly; a belt, since a package module can override `#gate_check`), **kernel** (`leanchecker` replays every module Lake built, except the umbrella `OpenCDR`, which must hold imports only; a replay that dies on a signal is run once more, since a crash gives no verdict and a full replay does (#275, `replay_once`)), **tables** (`tools/gen_ucd_tables.py --check`, which needs the UCD cache or the network and never skips), **mutants** (`scripts/proofs-mutants.sh`), **verifier** (`dist/verifier/verifier.wasm` is current, and the step says whether it rebuilt it), **pins** (the pinned files still hash to what the statements step recorded). `make proofs` runs the script alone; `bash scripts/proofs.sh --only STEP` is a development aid whose summary says it is not a gate result. `make check` runs `make proofs` after `check-core`; CI runs it in the `proofs` job when a path of the Lean gate changed in the pull request.

**The boundary, stated plainly.** The gate catches mistakes and statement drift: a changed statement or definition in the closure, a sorry, a new axiom, a theorem removed or added, a changed mutant or a changed checker, and a checker that disagrees with the pinned report. It does not make unpinned Lean safe to elaborate. Building the package elaborates every unpinned file under `proofs/`, and elaboration runs arbitrary code (an `initialize` can spawn a process, write a file, or read the environment). The gate limits what that code can do to the verdict: the checker is built out of tree and reads the package's oleans only, the checker imports Lean alone, and the build's process group is killed when the build ends, so a child that stays in the group does not survive the step. A child that calls `setsid()` leaves the group, and nothing here stops it; a forged olean that is kernel-valid and changes no definition or statement the checker reads passes too. So the unpinned sources under `proofs/` need a human review before they are merged, and who signs the pinned files is owner decision #312. The `decide +native` and `bv_decide` refusal (`Audit.lean`) is a belt that applies only in modules that import `OpenCDR.Audit`; a theorem that uses them is still caught by the checker's axiom scan.

Measured on this machine (8 cores), the last full `make proofs` run (#275, the review-sec pass): every cache warm (`~/.elan`, `proofs/.lake`, `dist/verifier`, the UCD files), the verifier current, the package build a no-op.

| Step | Time | What dominates |
|---|---|---|
| toolchain | 58 s | hashing the installed `lib/lean` for the digest (59–86 s on earlier runs) |
| statements | 1 s | 47 hashes |
| checker (out of tree: `lake build checker` and the replay of its olean) | 22 s | compiling `Checker.lean` against Lean alone |
| build (`lake build --wfail`, no-op) | 0 s | cold: about 250 s |
| report (the checker over the package's oleans) | 41 s | importing the package and dumping the closure |
| gate (`lake env lean Gate.lean`) | 4 s | 25 s on the first run after a build (cold page cache); 2–15 s on later runs |
| kernel (`leanchecker`, 61 modules) | 144 s | the replay of each module's declarations (78 s, 83 s, 206 s and 356 s on earlier runs; the load of the machine varies) |
| tables | 1 s | `gen_ucd_tables.py --check` with the cache |
| mutants (27 spec mutants, 3 workers) | 172 s | one targeted build per mutant; the full default build took 1,147 s on one run and 1,809 s on another; 135 s and 244 s on the two targeted runs since |
| verifier (current) | 2 s | a stale module adds about 330 s (two clean builds) |
| pins | 1 s | the pinned files unchanged since the statements step |
| **total** | **446 s (about 7.5 min)** | |

The first full run of this pass failed at the kernel step on a bug of the change (the `Checker` entry was missing from the module map; the step refused it as designed). Its fix is the `Checker` line and the removal of the stale products of the removed in-tree executable.

Before the mutant change (fix pass 1) a warm run took 2,081 s of steps: over the 25-minute trigger that the plan's Q3 names for a path-filtered CI job.

The Lean specification of what the shipped IR verifier accepts, the theorems it must satisfy, and kernel-evaluated cases. Decision: [ADR-0004](../docs/decisions/ADR-0004-ir-proofs.md); detail: [ir-proofs.md](../docs/design/ir-proofs.md). Toolchain: Lean `v4.36.0` (`lean-toolchain`) through `elan`; no Mathlib, no other dependency. The toolchain is pinned by digest in `lean-toolchain.sha256` (#185). The build checks the toolchain it uses, in its own work directory and under `ELAN_TOOLCHAIN` set from `lean-toolchain`, before it builds anything; the digest covers every file under `bin/lean`, `bin/lake`, `bin/leanchecker` (the kernel replay of `make proofs`, #275), `include/lean` and `lib/lean`, and symlinks by their targets. It is trust on first use: the digest of the local x86_64-Linux install, not an upstream release checksum. `make rs-test` with a current stamp reuses a built module without re-checking the pin. `scripts/verifier-build.sh --toolchain-digest` prints the two pin lines to regenerate the file after a reviewed toolchain change. The Maybe rule is tested against an independent normaliser (`tools/tests/ucd_reference.py`), not proved.

!!! note "What the gate proves (#87)"
    `Gate` states T1 and T2 for the shipped verifier (`t1_t2`, for every well-formed table, where well-formed includes `Tables.bounded`, ADR-0004 decision 3), that the generated tables are well formed (`v1_wellFormed`), that the wasm module's two exports are that verifier over `Tables.v1` (`exports_eq`, `exports_t1_t2`, with the C symbols bound by `#assert_export_name`), and one stream accepted by kernel evaluation (`gray8_accepted`). Each `#gate_check` prints `gate checked <name>`; a cached `lake build` does not replay the lines, so `make proofs` runs `lake env lean Gate.lean`. T1 is about whole streams the host accepts: the host passes each frame to the encoder before `opencdr_verify_end`, and a prefix the verifier accepts need not extend to a `SafeIR` stream.

```mermaid
flowchart LR
  wire["IR/Wire.lean"] --> abi["IR/Abi.lean"] --> thm["IR/Theorems.lean"]
  tables["IR/Tables.lean"] --> text["IR/Text.lean"] --> spec["IR/Spec.lean"] --> thm
  tables --> v1["IR/Tables/V1.lean<br/>Tables.v1, generated"] --> auditcases["IR/AuditCases.lean"]
  wire --> spec
  text --> bidi["IR/Proofs/Bidi.lean"] --> thm
  spec --> canon["IR/Proofs/Canonical.lean"] --> thm
  thm --> cases["IR/Cases.lean"]
  thm --> gate["Gate.lean"]
  spec --> sim["IR/Proofs/Sim/*.lean<br/>doc_iff"] --> cert["Certified.lean<br/>T1, T2"] --> gate
  cert --> exports["Exports.lean"] --> gate
  wasm["runtime/OpenCDRWasm.lean"] --> exports
  audit["Audit.lean"] --> gate
  subgraph verifier["shipped verifier (#165; T1, T2 at #87)"]
    parts["IR/Verifier/*.lean"] --> ver["Verifier.lean"]
  end
  wire --> parts
  tables --> parts
  abi --> ver
  ver --> auditcases["IR/AuditCases.lean"]
  ver --> vcases["IR/VerifierCases.lean"]
  cases --> vcases
  vcases --> vmask["IR/VerifierMaskCases.lean"]
  audit --> auditcases
```

The verifier has no edge to `Spec.lean` or `Text.lean`: it imports `Wire`, `Tables` and `Abi` only, and `#assert_imports_exclude` checks that.

| File | What |
|---|---|
| `OpenCDR/IR/Wire.lean` | constants, tags, little-endian fields: no acceptance rule |
| `OpenCDR/IR/Tables.lean` | the shape of the generated Unicode tables and their well-formedness |
| `OpenCDR/IR/Tables/V1.lean` | `Tables.v1`, generated from UCD 18.0.0 by `tools/gen_ucd_tables.py` (`make tables-check` proves it current): `allowed`, `ccc`, `joining`, `emojiVsBases`, and (#178) `maybe`, `decomposable` and `composing`; well-formedness proved by `decide +kernel`, and `invisibleRanges`, the generated invisible set; imports `Tables` only. The row lists are the spec's reference: the runtime does not link them |
| `OpenCDR/IR/Tables/V1Trees.lean` | #178 task C, generated by the same command: the eight range trees of `Tables.v1` as literal constructor terms, built at initialisation and not static data (`Lookups.v1`, the runtime's tables). Each tree is the `fill` of its list with `treeBudget`, computed by `tools/ucd_tables/render_trees.py`; `AuditCases` proves by `decide +kernel` that each equals `build` of its list and that `Lookups.v1 = Lookups.ofTables Tables.v1`. Built at initialisation (`compiler.extract_closed false`, see `runtime.c`); imports `Verifier/RangeTree` only |
| `OpenCDR/IR/Text.lean` | UTF-8 decoder from Unicode Table 3-7; the code-point rules stated position by position; `hardDeny`; a model of UAX #9 rules X1–X8 |
| `OpenCDR/IR/Spec.lean` | `Profile` slots (layouts = channels × depth, colour-space rows with a minimum depth, the page slot, tables); `Params` with the pages and alpha-twin flags; `Doc`, `docOk`, `serialise` (28-byte header); **`SafeIR`**; `parse` and `safeIRb` for kernel evaluation |
| `OpenCDR/IR/Abi.lean` | the host model: `State` (64 bytes), `RawParams` (`PARAMS_BYTES` = 32 bytes, four `u64` words; the fourth holds `meta_fields`), `Window` (≤ 4096 bytes), `VerifierAbi`, `run`, `Accepts`; imports `Wire` only |
| `OpenCDR/IR/Theorems.lean` | obligations T1 `Sound` and T2 `Complete` (bundled as `Certified`); spec theorems T4 `canonical` and T5 `text_bidi_contained` (both proved); `safeIRb_iff` |
| `OpenCDR/IR/Proofs/Bidi.lean` | the proof of T5 |
| `OpenCDR/IR/Proofs/Canonical.lean`, `Proofs/WireFields.lean` | the proof of T4 (#131): every field `docOk` admits fits its wire width (`PageFits`, `parseMeta_metaFrame`), and the reader's `takeWhile` boundaries are unambiguous; `WireFields` reads little-endian fields back. Their simp lemmas are `scoped` to `OpenCDR.IR.Proofs` |
| `mutants/*.patch` | the spec mutants of ir-proofs.md §5 (#131), one rule broken per patch, each with the files that must kill it (`Killed-by:`); `scripts/proofs-mutants.sh` applies each to a scratch copy and fails if any survives |
| `OpenCDR/IR/Cases.lean` | witnesses without `sorry`, under `Profile.v1` (colour spaces 1 and 2 at 8 bit, no 16-bit row): minimal gray8, RGBA8 and RGBA16 streams; two-page, alpha-twin and colour-space cases; a 16-bit row (4, `.d16`) only in the `withRec2020` test profile; the hostile cases of `images-ir.md` §8; accept-all fails T1, reject-all fails T2 |
| `OpenCDR/Verifier.lean` | the shipped verifier as a `VerifierAbi`: `step L` and `finish` over built lookups, and `build T` = `step (Lookups.ofTables T)` (#165); the wasm exports are #166; T1 and T2 are `Certified.lean` (#87) |
| `OpenCDR/IR/Verifier/*.lean` | the verifier's parts, each importing only `Wire`, `Tables`, `Abi` and its siblings (checked by `#assert_imports_exclude` in `AuditCases`): `Bytes` (word reads, `ltW`/`leW`), `Layout` (v1 layouts, colour spaces, the parameter bytes), `Utf8`, `RangeTree` (the balanced constructor tree and its `find`, #245), `Maybe` (the `NFC_Quick_Check = Maybe` rule of #178 over the `composing` tree: `maybeOk`, `composesW`, `hangulComposes`, `packKey`), `Predicate` (the text predicate over `Lookups`, carried state per code point, and the fixed `hardDenyRanges`; mirrors `Text.lean`), `Lookups` (`joinCode`, the projections and the builders: `Lookups.ofTables T` builds eight trees, `allowed`, `ccc`, `joining`, `emojiVsBases`, `hardDeny`, `maybe`, `decomposable` and `composing`; the runtime reads the literal `Lookups.v1` of `Tables/V1Trees.lean` instead, and `AuditCases` proves them equal), `Meta` (the 14 typed fields), `Machine` (the phase machine, one frame per step) |
| `OpenCDR/IR/Verifier/HelperBridge.lean` | #185, proof-only, not in the verifier's closure: four of the verifier's Init-free helpers equal their stdlib meanings. `sameBytes_iff` (byte equality is list equality, for `Begin`), `dropW_eq` (the window's offset skip is `List.drop`), `byteAt_eq` (a byte read is list indexing), `nearestNonT_eq` (the joining lookup is `dropWhile` and `head?`). The Euclid fuel `Fuel` is not bridged: its completeness is #87's (T2) |
| `OpenCDR/IR/Verifier/TreeBridge.lean` | #245, the reference side and the bridge. It holds the list functions the trees replace (`inSorted`, `inAny`, `cccOf`, `joiningOf`; the verifier does not compile them). It relates: `inTree` of the `allowed` tree to `inSorted`; `inTree` of the `emojiVsBases` tree to `inSorted`; the `ccc` tree's `find` to `cccOf`; the `joining` tree's `find` to `joiningOf`; the `hardDeny` tree to `inAny hardDenyRanges`. Each holds for every sorted, disjoint table. It imports no table. The instances at `Tables.v1`, and the depth facts, are in `AuditCases`. `textOk_eq` (`Proofs/Sim/TextBridge.lean`) equates `textOk` over the trees with `Text.textOk` |
| `OpenCDR/IR/Verifier/OrderBridge.lean` | #245 and #178, the order and the in-order lemma: `ltW` and `leW` are the order on `Nat`; `RangeTree.entries` is the sequence of a tree, and `build` keeps the rows in order (`build_entries`, for any depth and any input list, placed or left over) |
| `OpenCDR/IR/Verifier/TreeBridgeMaybe.lean` | #178, the bridges of the three new trees: `maybe` and `decomposable` answer as the sorted list they hold; `composing` answers the key `packKey b a` as the rows of `T.composing` do (a row whose second code point is `b` and whose range holds `a`). Stated for every sorted, disjoint table; the instances at `Tables.v1` and the depth facts (each tree within 12 levels, no leftover) are in `AuditCases`. Hangul and `maybeOk` are not bridged here: `VerifierMaybeCases` checks them |
| `OpenCDR/IR/VerifierCases.lean` | the shipped verifier on the kernel: every case runs through `Abi.run` or `step` on a synthetic window; the frame and grammar cases are paired with the spec's `safeIRb` (`verdict`); constants and tables checked against the spec; the `hardDeny` breakpoint check |
| `OpenCDR/IR/VerifierMaybeCases.lean` | the `Maybe` rule (#178) on the kernel: every `nfcFixture` and `hardDenyFirstFixture` case of `Cases.lean` run through the shipped verifier and the spec's `textOk`, each pair stating the verdict; bounded equivalence over every list of one to three code points on a twelve-code-point alphabet (1,884 lists; 1,171 accepted, 713 refused); the five mutants M1–M5 of the rule are checked by mutating the verifier's source (ir-proofs.md §3.1) |
| `OpenCDR/IR/VerifierMaskCases.lean` | the metadata field mask (#181) on the kernel: bit `id − 1`, mode and mask agreement, reserved bits, hostile ids, and the 28-cell field/mask matrix |
| `OpenCDR/Audit.lean` | `#assert_standard_axioms`, `#assert_package_axioms`, `#assert_verifier_subset` (T3), `#assert_imports_exclude` |
| `OpenCDR/IR/AuditCases.lean` | the audits refuse a loop over `frame_len`, well-founded recursion, `partial` and unlisted primitives; `Abi` does not reach the spec; the shipped verifier (`build`, hence `step` and `finish`) passes the subset audit with its primitive allow list and does not import the spec or `Text` |
| `OpenCDR/IR/Proofs/Sim/Words.lean` | #87 slice A, proof-only: the verifier's word reads (`u16At_eq`, `u32At_eq`, `takeExact_eq`) equal the spec's little-endian `field`; `field_split`, `leNat_append`, `window_bytes`. Imports `HelperBridge` and `OrderBridge` (the one home of `ltW`/`leW`, `byteAt_eq`, `toNat_ofNat_lt'`) |
| `OpenCDR/IR/Proofs/Sim/Gcd.lean` | Lamé's bound: at most 47 Euclid calls below 2³², `gcdFuel_spec` (the fuel-`k` function is the gcd iff the calls fit), `gcdFuel_fuel64`, `ratOk_iff` |
| `OpenCDR/IR/Proofs/Sim/Params.lean` | the decoder's test as arithmetic on the nine fields (`ParamWords`, `decCond_iff_words`), `raw_words`, `bytes_split`/`bytes_encode`, the spec's colour-space and alpha-twin tests (`colourFits_iff`, `spec_colorFits`, `spec_alphaTwin`) |
| `OpenCDR/IR/Proofs/Sim/ParamsBytes.lean` | the 32 bytes as the spec's `Params`: `decodeParams_iff` (T2 completeness and T1 soundness of the block), `decodeParams_sound`, `ok_bounds`, `flags_anim_pages`, `paramsOf_bytes` (the round trip `paramsOf p.bytes = p`), `params_bytes_length` |
| `OpenCDR/IR/Proofs/Sim/StepFrames.lean` | single-frame iffs: `begin_step`, `start_step`, `end_step`; `control_window_refuses` (a frame longer than the control window, or than its window, returns `none`) |
| `OpenCDR/IR/Proofs/Sim/Bridge.lean` | the `Option` plumbing of the step and the word ↔ natural bridges, each stated below `2⁶⁴`: `need_bind_some_iff`, `ofNat_eq_iff'`, `leW_ofNat_l/r`, `u64_*_toNat` |
| `OpenCDR/IR/Proofs/Sim/Context.lean` | the context the machine-level iffs take: `StepCtx` (the tables, the lookups, the decoded parameters and their bounds), `HeaderIn`, `FrameWords`; `paramBounds_of_decode` discharges the bounds from `decodeParams` |
| `OpenCDR/IR/Proofs/Sim/HeaderSpec.lean` | the spec's header conditions: `specBpp`, `pageFieldsOk`, `headerFirstOk`, `headerLaterOk`; `pixelBytes_specBpp` and `specBpp_le` (kernel-checked) |
| `OpenCDR/IR/Proofs/Sim/StepHeader.lean` | the first header on `headerStep`: `headerState`, the frame lemmas (`hdr_frame_of`, `hdr_fields`), `headerRec_eq`, `loop_guard_iff`, `header_first_core` |
| `OpenCDR/IR/Proofs/Sim/StepHeaderMachine.lean` | the later header (`header_later_core`), the window that reads the frame's tag and length (`header_window`), and the machine-level iffs `header_first_step` and `header_later_step` |
| `OpenCDR/IR/Proofs/Sim/Run.lean` | #87 slice C: `Abi.run` restated over machines (`accM`, `run_accM`, `accepts_iff`), the packed widths (`Fits`, `unpack_pack`), the control window (`ctrl_step`), the one owner of the host's admission fact (`admitted_of_window`), and the end of the stream (`end_iff`, `done_iff`) |
| `OpenCDR/IR/Proofs/Sim/{StepRows,Anims,Metas,Pages}.lean` | the segment iffs, each in continuation style: a band (`rows_step`) and the bands of a picture (`bands_iff`, with `bandLengths_eq` tying them to the spec's `bandLengths`); the pictures of a page (`anims_iff`); the metadata run (`metas_iff`); the spec's page check split (`pageOk_iff`), a page's pictures (`page_anims`) and the pages after the first with `End` (`laterPages_iff`) |
| `OpenCDR/IR/Proofs/Sim/Simulation.lean` | the first page (`firstPage_iff`) and the document equivalence `doc_iff`: from the zero machine, the run accepts exactly `serialise d` for a `d` that `docOk` accepts |
| `OpenCDR/Certified.lean` | T1 (`sound`) and T2 (`complete`) for `build T` and every well-formed `T`: `certified`, `tables_wellFormed`; `gray8_accepted`, a stream accepted by kernel evaluation of the verifier |
| `OpenCDR/Exports.lean` | `exported` (the wasm module's two Lean exports as a `VerifierAbi`), `exports_eq` (`= build Tables.v1`; the `else none` branch is unreachable for a `Window`) and `exported_certified`. Imports `OpenCDRWasm`; the shipped root never imports it back |
| `OpenCDR/IR/AuditCasesSim.lean` | slice C's axiom checks, and `#assert_imports_exclude_prefix`: no `OpenCDR.IR.Proofs` module, nor the certificate, the cases or the spec, is in the closure of `OpenCDR.Verifier` or `OpenCDRWasm`; each new audit command is shown to refuse what it must |
| `Gate.lean` | the Lean part of `make proofs`: `t1_t2`, `v1_wellFormed`, `exports_eq`, `exports_t1_t2`, `gray8_accepted` stated here (so this file pins them), each checked and printed by `#gate_check`; the export symbols bound by `#assert_export_name`; the subset audit on the two exports; the package-wide axiom scan |

!!! note "The verifier's input stamp: the import closure, not the proofs"
    `dist/verifier/.inputs.sha256` (the Makefile's stamp) hashes the modules `OpenCDRWasm` imports, transitively. The closure is read from the import header of each source (`scripts/verifier-build.sh`, `import_modules`): every `import` token on every header line, with `public`, `meta` and CRLF accepted, and anything else refused. It is hashed with `runtime/`, the lakefile, the lake manifest, the toolchain pin and the build scripts. The build also checks that the closure Lean compiled (its emitted `// Imports:` headers) equals the closure the stamp hashes, and dies with both differences if not. The proof-only modules (the `Sim` rows above, `Audit`, the cases) are not in the closure, so an edit to them leaves the stamp unchanged; `AuditCases` checks that the verifier and the shipped root `OpenCDRWasm` import none of them.

`runtime/OpenCDRWasm.lean` is the Lean half of the verifier's wasm module (#166): `@[export]` wrappers over `Verifier.step` and `finish`, with `lookupsV1 = Lookups.v1` (the literal trees of `Tables/V1Trees.lean`, #245 and #178). They are a nullary constant, so they are built once, at module initialisation, in the runtime's persistent region of 160 KiB of its 640 KiB arena (task C; `runtime/runtime.c`). `make verifier` builds it, with the C runtime in `runtime/`, into `dist/verifier/verifier.wasm`.

**Mutants (#275 D2).** `proofs/mutants/` holds 42 patches: the 27 spec mutants (`s01`–`s27`, one group of files each) and the 15 verifier mutants (`v01`–`v15`, two groups: a kernel case file that does not import a proof, and the `Sim` proof the rule feeds). A verifier mutant is killed only when both groups fail in a file they name; a mutant one group alone kills is `SURVIVED-ONE-GROUP`, and the run fails. `MANIFEST` lists the 42 names and their count; a patch added or removed without it fails the run. The kill table with the killers of each mutant is in `docs/design/ir-proofs.md` section 5. The verifier cases that are not in `VerifierCases.lean`, `VerifierMaskCases.lean` or `VerifierMaybeCases.lean` are in `VerifierKillCases.lean`, which imports `Verifier` and `Cases` only (`AuditCasesSim` checks it does not reach a `Sim` module or the certificate).

**Measurements (#275 D2).** `make proofs-measure` prints one `key=value` line per key of the fallback conditions F1–F6 (`docs/design/ir-proofs.md` section 6), from the build's smoke output and from probes of the shipped module (`scripts/proofs-measure.py`). The nightly job (`.github/workflows/proofs-nightly.yml`) runs a cold build, the verifier, the kernel replay and a 200,000-stream differential with a date seed, and puts the measurements in its job summary. There is no fuzz corpus under `proofs/` yet. F4 is measure-only (ADR-0004 decision 7): its `oracle_present` is 0 until the Rust reference (#133) exists.

!!! note "Rules for this directory"
    The spec files never import a verifier. A change to `Spec.lean`, `Text.lean` or `Wire.lean` changes IR v1 and needs an ADR. The verifier (`OpenCDR/Verifier.lean` and `OpenCDR/IR/Verifier/*`, #165; T1 and T2 are proved in `Certified.lean`, #87) imports `Wire`, `Tables` and `Abi` only (`#assert_imports_exclude` checks it), and its author is not the spec's reviewer.

!!! note "Metadata field mask (#181): `meta_fields`, bit `id − 1`"
    `VerifierParams` is 32 bytes: the 24 of ADR-0001 decision 6, then `meta_fields u16` at offset 24 (`Params.metaMask` in the spec, `VParams.metaMask` in the verifier) and six zero bytes. The mask is zero exactly when the metadata mode is `none`; bits 14 and 15 are zero, and so are bytes 26–31 (the verifier checks `w3 >>> 14 = 0` on the whole fourth word). A `Meta` frame whose field bit is not in the mask is refused (`invalid-ir`) at that frame, with the state untouched. The spec's `Params.ok` and `metaOk` state the same rules. Each `verdict` case in `VerifierMaskCases` pairs the verifier with `safeIRb`; the `vf.step` examples there are verifier-only, since the spec has no step. The cases cover in-mask and out-of-mask fields, the bit boundary, mode and mask agreement, the reserved bits, hostile ids, and a 28-cell field/mask matrix (`matrixCell`, one example per bit). The mask is an upper bound: it enforces which fields may appear, but an in-mask field may be absent, and whether it appears is the decoder's choice.

!!! note "Mutants of the `Maybe` rule (#178): five, checked on the verifier source"
    M1–M5 (ir-proofs.md §3.1) were applied one at a time to the verifier's source in a scratch copy; `lake build OpenCDR.IR.VerifierMaybeCases` failed on each, in the part-1 cases that compare the verifier with the spec. The mutants are not in the tree, so the record is the table in ir-proofs.md §3.1.

!!! note "Mutants (ir-proofs.md §5): the spec column runs; the verifier column is #87's"
    `scripts/proofs-mutants.sh` applies each patch of `proofs/mutants/` to its own scratch copy (27 mutants: the 12 spec mutants of §5, 12 added by #131, one of them an audit mutant, and three of #87's `Bounded` check, s25–s27) and requires `lake build` to fail in a file the patch names (`Killed-by:`). It never touches the tree; the kill table is in ir-proofs.md §5. The verifier column of §5 (band-length check removed, unknown tag skipped, `width ≤ max_width` made `<`, `W × H ≤ max_pixels` removed, stray PDI accepted, ZWJ checking the next code point, ZWNJ without the `T` skip, frames after `End`, `finish` without `End`, `Meta` order `≤`, `gcd` removed, the `Meta` mask check removed, the bit at `id`, `w3 >>> 14` dropped, the mode/mask equivalence one-way) patches `OpenCDR/IR/Verifier/*` and is #87's, with wiring the script into `make proofs`.

!!! note "Counters: `Nat` in the spec, fixed width in the verifier"
    The spec counts pages, frames and rows in mathematical `Nat`: it is a predicate and is never compiled to wasm. Declared counts reach 2³² − 1, and on wasm32 a Lean `Nat` above 2³¹ − 1 is a heap bignum whose runtime entry points trap. The verifier keeps every counter (pages, frames, rows, metadata) in the `UInt64` words of `State` (8 × `u64`, `Abi.lean`), never in a `Nat`; the subset audit refuses any `UInt32`/`UInt64` → `Nat` road.

`Cases.fixture` is a test table, not `Tables.v1`. The generated `Tables.v1` (pinned UCD 18.0.0) comes from the table generator shared with `opencdr-ir`.
