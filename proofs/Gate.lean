import OpenCDR
import OpenCDR.Audit

/-!
# The Lean part of `make proofs` (ADR-0004 decision 6)

`lake build --wfail Gate` succeeds only when T1 and T2 hold for the shipped verifier, by statement and not by name,
and every theorem of the package uses the standard axioms alone. T4 (`canonical`), `safeIRb_iff` and T5 are proved;
their axiom checks run in the default build (`Theorems.lean`) and again here.

#87 proves the two statements below (`OpenCDR.Verifier.certified` and `OpenCDR.Verifier.tables_wellFormed`,
`Certified.lean`); the propositions are fixed here, so a `certified` of any other type does not pass. This file also
states the following, so the statement pin covers them:

* `exports_eq` and `exports_t1_t2`: the wasm module's two Lean exports, read as a `VerifierAbi`, are
  `Verifier.build Tables.v1`, so T1 and T2 hold for them; `#assert_export_name` binds the C symbols the glue calls
  to those two declarations and to no other;
* `gray8_accepted`: one stream accepted, by kernel evaluation (non-vacuity independent of the proofs);
* the subset audit (T3) on the exports themselves: `stepExport` with the primitives `build`'s audit allows
  (`AuditCases`) less `UInt8.decEq`, which the exports do not reach, plus the two its window-size check uses
  (`ByteArray.size`, `Nat.decLe`: a size, never a word, compared with the literal 4096), and `finishExport` with the
  seven its decoding and unpacking use.

**Scope.** T1 is about whole streams: every stream the host accepts (every step returned `0` and
`opencdr_verify_end` returned `0`) is `serialise d` for a `d` that `docOk` accepts. The host hands each frame to the
encoder as soon as its step returns `0`, before `opencdr_verify_end`; T1 says nothing about the prefix of a stream
that is refused later, and a prefix the verifier accepts need not extend to a `SafeIR` stream (a first header that
declares more metadata fields than the mask admits is accepted, and no stream completes it). The encoder must stay
robust on such a prefix; only a released (accepted) output is covered.
-/

namespace OpenCDR.Gate

open OpenCDR.IR OpenCDR.IR.Text

/-- T1 and T2 for the shipped verifier, for every well-formed table. Well-formed includes `Tables.bounded` (ADR-0004
decision 3, `S1`): every range end and `composing` code point below `0x110000` and every canonical combining class
below `256`. So the theorem covers fewer tables than the shape check alone would: a table with `allowed = [(0x41,
2⁶⁴)]` is not covered. `Tables.v1` is covered (`v1_wellFormed`). -/
theorem t1_t2 : ∀ T : Tables, T.WellFormed = true → Certified (Profile.v1 T) (Verifier.build T) :=
  OpenCDR.Verifier.certified

/-- The generated tables are well formed, so `t1_t2` applies to them. -/
theorem v1_wellFormed : Tables.v1.WellFormed = true :=
  OpenCDR.Verifier.tables_wellFormed

/-- `t1_t2`, read with every name qualified: a declaration that shadows `Certified`, `Profile`, `Tables` or
`Verifier.build` in an enclosing namespace makes this fail, `t1_t2`'s own text unchanged. -/
example : ∀ T : OpenCDR.IR.Text.Tables, T.WellFormed = true →
    OpenCDR.IR.Certified (OpenCDR.IR.Profile.v1 T) (OpenCDR.Verifier.build T) := t1_t2

/-- **The wasm module's exports are the verifier `t1_t2` is about.** The two declarations the C glue calls
(`opencdr_lean_step`, `opencdr_lean_finish`, bound below by `#assert_export_name`), read as the host model's
`VerifierAbi`, are `Verifier.build` over the generated tables. `stepExport`'s `else none` branch is unreachable:
every `Window` is within `CONTROL_WINDOW`. -/
theorem exports_eq :
    (⟨fun raw s len w => OpenCDR.Wasm.stepExport raw s len w.bytes, OpenCDR.Wasm.finishExport⟩ :
      OpenCDR.IR.VerifierAbi) = OpenCDR.Verifier.build OpenCDR.IR.Text.Tables.v1 :=
  OpenCDR.Verifier.exports_eq

/-- **T1 and T2 for the wasm module's exports.** -/
theorem exports_t1_t2 :
    OpenCDR.IR.Certified (OpenCDR.IR.Profile.v1 OpenCDR.IR.Text.Tables.v1)
      ⟨fun raw s len w => OpenCDR.Wasm.stepExport raw s len w.bytes, OpenCDR.Wasm.finishExport⟩ :=
  exports_eq ▸ t1_t2 OpenCDR.IR.Text.Tables.v1 v1_wellFormed

/-- **Non-vacuity, on the kernel.** The shipped verifier accepts a one-pixel gray 8-bit stream through `Abi.run`
(kernel evaluation of the verifier, independent of `t1_t2`). -/
theorem gray8_accepted :
    OpenCDR.IR.Accepts (OpenCDR.Verifier.build OpenCDR.IR.Text.Tables.v1)
      (OpenCDR.IR.RawParams.ofBytes OpenCDR.Verifier.gray8Params.bytes) (OpenCDR.IR.serialise OpenCDR.Verifier.gray8Doc) :=
  OpenCDR.Verifier.gray8_accepted

end OpenCDR.Gate

/-! Each `#gate_check` checks the axioms of one theorem and prints `gate checked <name>`: the printed list is the list
of checks that ran (`make proofs` compares it with its expected list). -/

#gate_check OpenCDR.Gate.t1_t2
#gate_check OpenCDR.Gate.v1_wellFormed
#gate_check OpenCDR.Gate.exports_eq
#gate_check OpenCDR.Gate.exports_t1_t2
#gate_check OpenCDR.Gate.gray8_accepted
#gate_check OpenCDR.IR.canonical
#gate_check OpenCDR.IR.safeIRb_iff
#gate_check OpenCDR.IR.text_bidi_contained
#assert_export_name OpenCDR.Wasm.stepExport opencdr_lean_step
#assert_export_name OpenCDR.Wasm.finishExport opencdr_lean_finish
#assert_verifier_subset OpenCDR.Wasm.stepExport allowing [ByteArray.data, ByteArray.size, Nat.decLe, Array.toList,
  UInt8.ofNat, UInt8.toUInt64, UInt64.ofNat, UInt64.decEq, UInt64.add, UInt64.sub, UInt64.mul, UInt64.div,
  UInt64.mod, UInt64.land, UInt64.lor, UInt64.xor, UInt64.shiftLeft, UInt64.shiftRight]
#assert_verifier_subset OpenCDR.Wasm.finishExport allowing [UInt64.ofNat, UInt64.decEq, UInt64.sub, UInt64.land,
  UInt64.lor, UInt64.xor, UInt64.shiftRight]
#assert_package_axioms
