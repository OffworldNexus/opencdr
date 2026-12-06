# IR v1 proofs

```console
$ cd proofs && lake build               # everything: passes, with the one pre-existing `sorry` warning (T4)
$ lake build --wfail                    # fails until #87: the same T4 `sorry` is an error under --wfail
$ lake build Gate                       # the final gate: fails today on `canonical` (T4), by design
$ lake env lean OpenCDR/IR/Cases.lean   # re-run only the spec's kernel-evaluated cases
$ lake env lean OpenCDR/IR/VerifierCases.lean   # re-run only the shipped verifier's cases
```

The Lean specification of what the shipped IR verifier accepts, the theorems it must satisfy, and kernel-evaluated cases. Decision: [ADR-0004](../docs/decisions/ADR-0004-ir-proofs.md); detail: [ir-proofs.md](../docs/design/ir-proofs.md). Toolchain: Lean `v4.36.0` (`lean-toolchain`) through `elan`; no Mathlib, no other dependency.

!!! warning "Expected today"
    `lake build` passes with a `declaration uses 'sorry'` warning for T4 `canonical`, the only warning. `lake build --wfail` and `lake build Gate` fail on `canonical` (`Gate` also on `safeIRb_iff`, which depends on it, and on the package-wide axiom scan). T1 and T2 are #87, which also lands `make proofs`; this is the current status, not a regression.

!!! warning "Known gap: `Maybe` code points (ADR-0002 decision 5, ADR-0004 decision 9)"
    The verifier follows `Spec.lean`, which admits only `NFC_Quick_Check = Yes` code points. ADR-0002 decision 5 and ADR-0004 decision 9 also admit a `Maybe` code point that cannot compose with what precedes it. The spec edit and the pair table are pending. Until they land, honest metadata text in Bengali, Tamil, Malayalam, Oriya, Kannada, Telugu and Sinhala (vowel signs and viramas) and the Hindi nukta is refused. That is a false rejection only, never a false acceptance; T2 does not hold against the ADR until then.

```mermaid
flowchart LR
  wire["IR/Wire.lean"] --> abi["IR/Abi.lean"] --> thm["IR/Theorems.lean"]
  tables["IR/Tables.lean"] --> text["IR/Text.lean"] --> spec["IR/Spec.lean"] --> thm
  tables --> v1["IR/Tables/V1.lean<br/>Tables.v1, generated"] --> auditcases["IR/AuditCases.lean"]
  wire --> spec
  text --> bidi["IR/Proofs/Bidi.lean"] --> thm
  thm --> cases["IR/Cases.lean"]
  thm --> gate["Gate.lean"]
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
| `OpenCDR/IR/Tables/V1.lean` | `Tables.v1`, generated from UCD 18.0.0 by `tools/gen_ucd_tables.py` (`make tables-check` proves it current): `allowed`, `ccc`, `joining` and `emojiVsBases` (the 183 emoji base ranges cover the 371 bases), well-formedness proved by `decide +kernel`, and `invisibleRanges`, the generated invisible set; imports `Tables` only |
| `OpenCDR/IR/Text.lean` | UTF-8 decoder from Unicode Table 3-7; the code-point rules stated position by position; `hardDeny`; a model of UAX #9 rules X1–X8 |
| `OpenCDR/IR/Spec.lean` | `Profile` slots (layouts = channels × depth, colour-space rows with a minimum depth, the page slot, tables); `Params` with the pages and alpha-twin flags; `Doc`, `docOk`, `serialise` (28-byte header); **`SafeIR`**; `parse` and `safeIRb` for kernel evaluation |
| `OpenCDR/IR/Abi.lean` | the host model: `State` (64 bytes), `RawParams` (`PARAMS_BYTES` = 32 bytes, four `u64` words; the fourth holds `meta_fields`), `Window` (≤ 4096 bytes), `VerifierAbi`, `run`, `Accepts`; imports `Wire` only |
| `OpenCDR/IR/Theorems.lean` | obligations T1 `Sound` and T2 `Complete` (bundled as `Certified`); spec theorems T4 `canonical` (`sorry`) and T5 `text_bidi_contained` (proved); `safeIRb_iff` |
| `OpenCDR/IR/Proofs/Bidi.lean` | the proof of T5 |
| `OpenCDR/IR/Cases.lean` | witnesses without `sorry`, under `Profile.v1` (colour spaces 1 and 2 at 8 bit, no 16-bit row): minimal gray8, RGBA8 and RGBA16 streams; two-page, alpha-twin and colour-space cases; a 16-bit row (4, `.d16`) only in the `withRec2020` test profile; the hostile cases of `images-ir.md` §8; accept-all fails T1, reject-all fails T2 |
| `OpenCDR/Verifier.lean` | the shipped verifier as a `VerifierAbi`: `step L` and `finish` over built lookups, and `build T` = `step (Lookups.ofTables T)` (#165); the wasm exports are #166, T1 and T2 are #87 |
| `OpenCDR/IR/Verifier/*.lean` | the verifier's parts, each importing only `Wire`, `Tables`, `Abi` and its siblings (checked by `#assert_imports_exclude` in `AuditCases`): `Bytes` (word reads, `ltW`/`leW`), `Layout` (v1 layouts, colour spaces, the parameter bytes), `Utf8`, `RangeTree` (the balanced constructor tree and its `find`, #245), `Predicate` (the text predicate over `Lookups`, and the fixed `hardDenyRanges`; mirrors `Text.lean`), `Lookups` (`joinCode` and the builders: `Lookups.ofTables T`, closed in `OpenCDRWasm`), `Meta` (the 14 typed fields), `Machine` (the phase machine, one frame per step) |
| `OpenCDR/IR/Verifier/TreeBridge.lean` | #245, the reference side and the bridge. It holds the list functions the trees replace (`inSorted`, `inAny`, `cccOf`, `joiningOf`; the verifier does not compile them). It relates: `inTree` of the `allowed` tree to `inSorted`; `inTree` of the `emojiVsBases` tree to `inSorted`; the `ccc` tree's `find` to `cccOf`; the `joining` tree's `find` to `joiningOf`; the `hardDeny` tree to `inAny hardDenyRanges`. Each holds for every sorted, disjoint table. It imports no table. The instances at `Tables.v1`, and the depth facts, are in `AuditCases`. What it does not state: any equality of `textOk` over the trees with a list-based predicate (T1 and T2, #87) |
| `OpenCDR/IR/VerifierCases.lean` | the shipped verifier on the kernel: every case runs through `Abi.run` or `step` on a synthetic window; the frame and grammar cases are paired with the spec's `safeIRb` (`verdict`); constants and tables checked against the spec; the `hardDeny` breakpoint check |
| `OpenCDR/IR/VerifierMaskCases.lean` | the metadata field mask (#181) on the kernel: bit `id − 1`, mode and mask agreement, reserved bits, hostile ids, and the 28-cell field/mask matrix |
| `OpenCDR/Audit.lean` | `#assert_standard_axioms`, `#assert_package_axioms`, `#assert_verifier_subset` (T3), `#assert_imports_exclude` |
| `OpenCDR/IR/AuditCases.lean` | the audits refuse a loop over `frame_len`, well-founded recursion, `partial` and unlisted primitives; `Abi` does not reach the spec; the shipped verifier (`build`, hence `step` and `finish`) passes the subset audit with its primitive allow list and does not import the spec or `Text` |
| `Gate.lean` | the Lean part of `make proofs` |

`runtime/OpenCDRWasm.lean` is the Lean half of the verifier's wasm module (#166): `@[export]` wrappers over `Verifier.step` and `finish`, with `lookupsFor = Lookups.ofTables Tables.v1` (#245: a closed term, so the range trees are built once, at module initialisation, in the runtime's persistent region of 128 KiB of its 512 KiB arena). `make verifier` builds it, with the C runtime in `runtime/`, into `dist/verifier/verifier.wasm`.

!!! note "Rules for this directory"
    The spec files never import a verifier. A change to `Spec.lean`, `Text.lean` or `Wire.lean` changes IR v1 and needs an ADR. The verifier (`OpenCDR/Verifier.lean` and `OpenCDR/IR/Verifier/*`, #165; the proofs of T1 and T2 are #87) imports `Wire`, `Tables` and `Abi` only (`#assert_imports_exclude` checks it), and its author is not the spec's reviewer.

!!! note "Metadata field mask (#181): `meta_fields`, bit `id − 1`"
    `VerifierParams` is 32 bytes: the 24 of ADR-0001 decision 6, then `meta_fields u16` at offset 24 (`Params.metaMask` in the spec, `VParams.metaMask` in the verifier) and six zero bytes. The mask is zero exactly when the metadata mode is `none`; bits 14 and 15 are zero, and so are bytes 26–31 (the verifier checks `w3 >>> 14 = 0` on the whole fourth word). A `Meta` frame whose field bit is not in the mask is refused (`invalid-ir`) at that frame, with the state untouched. The spec's `Params.ok` and `metaOk` state the same rules. Each `verdict` case in `VerifierMaskCases` pairs the verifier with `safeIRb`; the `vf.step` examples there are verifier-only, since the spec has no step. The cases cover in-mask and out-of-mask fields, the bit boundary, mode and mask agreement, the reserved bits, hostile ids, and a 28-cell field/mask matrix (`matrixCell`, one example per bit). The mask is an upper bound: it enforces which fields may appear, but an in-mask field may be absent, and whether it appears is the decoder's choice.

!!! note "Mutants (ir-proofs.md §5): none yet"
    There is no mutant mechanism in `proofs/` yet (`proofs/mutants/` does not exist; `make proofs` is NOT WIRED until #87). The mask rows of §5 (the `Meta` mask check removed, the bit at `id` not `id − 1`, the `Params.ok` equivalence one-way, `w3 >>> 14` dropped, the mask written as `u8`) are therefore not yet killed by anything. They are for #87's mutant set.

!!! note "Counters: `Nat` in the spec, fixed width in the verifier"
    The spec counts pages, frames and rows in mathematical `Nat`: it is a predicate and is never compiled to wasm. Declared counts reach 2³² − 1, and on wasm32 a Lean `Nat` above 2³¹ − 1 is a heap bignum whose runtime entry points trap. The verifier keeps every counter (pages, frames, rows, metadata) in the `UInt64` words of `State` (8 × `u64`, `Abi.lean`), never in a `Nat`; the subset audit refuses any `UInt32`/`UInt64` → `Nat` road.

`Cases.fixture` is a test table, not `Tables.v1`. The generated `Tables.v1` (pinned UCD 18.0.0) comes from the table generator shared with `opencdr-ir`.
