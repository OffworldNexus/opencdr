import OpenCDR
import OpenCDR.Audit

/-!
# The Lean part of `make proofs` (ADR-0004 decision 6)

`lake build --wfail Gate` succeeds only when T1 and T2 hold for the shipped verifier, by statement
and not by name, and every theorem of the package uses the standard axioms alone. T4
(`canonical`), `safeIRb_iff` and T5 are proved; their axiom checks run in the default build
(`Theorems.lean`) and again here.

**It fails until #87, by design** (`Unknown constant` on the two names below). #87 defines
`OpenCDR.Verifier.certified` and `OpenCDR.Verifier.tables_wellFormed`; the propositions they must
prove are fixed here, so a `certified` of any other type does not pass. #87 also adds

    -- the wasm exports equal the certified term; its statement depends on the export wrappers
    #assert_standard_axioms OpenCDR.Verifier.exports_eq
    #assert_verifier_subset OpenCDR.Verifier.exported allowing [ …reviewed primitives… ]

(`AuditCases` already applies the subset audit and the import boundary to `OpenCDR.Verifier.build`.)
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

end OpenCDR.Gate

#assert_standard_axioms OpenCDR.IR.canonical
#assert_standard_axioms OpenCDR.IR.safeIRb_iff
#assert_standard_axioms OpenCDR.IR.text_bidi_contained
#assert_standard_axioms OpenCDR.Gate.t1_t2
#assert_standard_axioms OpenCDR.Gate.v1_wellFormed
#assert_package_axioms
