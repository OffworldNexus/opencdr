# IR v1 proofs

```console
$ cd proofs && lake build               # spec, ABI model, statements, proofs, kernel cases: passes (one `sorry` warning)
$ lake build Gate                        # the final gate: fails today on `canonical` (T4), by design
$ lake env lean OpenCDR/IR/Cases.lean    # re-run only the kernel-evaluated cases
```

The Lean specification of what the shipped IR verifier accepts, the theorems it must satisfy, and kernel-evaluated cases. Decision: [ADR-0004](../docs/decisions/ADR-0004-ir-proofs.md); detail: [ir-proofs.md](../docs/design/ir-proofs.md). Toolchain: Lean `v4.36.0` (`lean-toolchain`) through `elan`; no Mathlib, no other dependency.

!!! warning "Expected today"
    `lake build` passes with a `declaration uses 'sorry'` warning for T4 `canonical`. `lake build Gate` fails on `canonical`, on `safeIRb_iff` (which depends on it) and on the package-wide axiom scan. This is the current status, not a regression. `make proofs` is NOT WIRED until #87 lands the verifier and `scripts/proofs.sh`.

```mermaid
flowchart LR
  wire["IR/Wire.lean"] --> abi["IR/Abi.lean"] --> thm["IR/Theorems.lean"]
  tables["IR/Tables.lean"] --> text["IR/Text.lean"] --> spec["IR/Spec.lean"] --> thm
  wire --> spec
  text --> bidi["IR/Proofs/Bidi.lean"] --> thm
  thm --> cases["IR/Cases.lean"]
  thm --> gate["Gate.lean"]
  audit["Audit.lean"] --> gate
  ver["Verifier.lean (#87)"] -. "Wire, Tables, Abi only" .-> abi
```

| File | What |
|---|---|
| `OpenCDR/IR/Wire.lean` | constants, tags, little-endian fields: no acceptance rule |
| `OpenCDR/IR/Tables.lean` | the shape of the generated Unicode tables and their well-formedness |
| `OpenCDR/IR/Text.lean` | UTF-8 decoder from Unicode Table 3-7; the code-point rules stated position by position; `hardDeny`; a model of UAX #9 rules X1–X8 |
| `OpenCDR/IR/Spec.lean` | `Profile` slots (layouts = channels × depth, colour-space rows with a minimum depth, the page slot, tables); `Params` with the pages and alpha-twin flags; `Doc`, `docOk`, `serialise` (28-byte header); **`SafeIR`**; `parse` and `safeIRb` for kernel evaluation |
| `OpenCDR/IR/Abi.lean` | the host model: `State` (64 bytes), `RawParams` (24 bytes), `Window` (≤ 4096 bytes), `VerifierAbi`, `run`, `Accepts`; imports `Wire` only |
| `OpenCDR/IR/Theorems.lean` | obligations T1 `Sound` and T2 `Complete` (bundled as `Certified`); spec theorems T4 `canonical` (`sorry`) and T5 `text_bidi_contained` (proved); `safeIRb_iff` |
| `OpenCDR/IR/Proofs/Bidi.lean` | the proof of T5 |
| `OpenCDR/IR/Cases.lean` | witnesses without `sorry`, under `Profile.v1` (colour spaces 1 and 2 at 8 bit, no 16-bit row): minimal gray8, RGBA8 and RGBA16 streams; two-page, alpha-twin and colour-space cases; a 16-bit row (4, `.d16`) only in the `withRec2020` test profile; the hostile cases of `images-ir.md` §8; accept-all fails T1, reject-all fails T2 |
| `OpenCDR/Audit.lean` | `#assert_standard_axioms`, `#assert_package_axioms`, `#assert_verifier_subset` (T3), `#assert_imports_exclude` |
| `OpenCDR/IR/AuditCases.lean` | the audits refuse a loop over `frame_len`, well-founded recursion, `partial` and unlisted primitives; `Abi` does not reach the spec |
| `Gate.lean` | the Lean part of `make proofs` |

!!! note "Rules for this directory"
    The spec files never import a verifier. A change to `Spec.lean`, `Text.lean` or `Wire.lean` changes IR v1 and needs an ADR. The verifier (#87, `OpenCDR/Verifier.lean`) imports `Wire`, `Tables` and `Abi` only (`#assert_imports_exclude` checks it), and its author is not the spec's reviewer.

!!! note "Counters: `Nat` in the spec, fixed width in the verifier"
    The spec counts pages, frames and rows in mathematical `Nat`: it is a predicate and is never compiled to wasm. Declared counts reach 2³² − 1, and on wasm32 a Lean `Nat` above 2³¹ − 1 is a heap bignum whose runtime entry points trap. #87's verifier must keep every counter (pages, frames, rows, metadata) in the `UInt32`/`UInt64` words of `State` (8 × `u64`, `Abi.lean`), never in a `Nat`; the subset audit already refuses any `UInt32`/`UInt64` → `Nat` road.

`Cases.fixture` is a test table, not `Tables.v1`. The generated `Tables.v1` (pinned UCD 18.0.0) comes from the table generator shared with `opencdr-ir`.
