import OpenCDR
import OpenCDR.Audit

/-!
# The Lean part of `make proofs` (ADR-0004 decision 6)

`lake build --wfail Gate` succeeds only when the theorems below use the standard axioms alone and
every theorem of the package does too. Today it fails on `canonical` (T4) and on `safeIRb_iff`,
which follows from it. #87 adds, for the shipped verifier `OpenCDR.Verifier`:

    #assert_standard_axioms OpenCDR.Verifier.certified        -- ∀ T, T.WellFormed → Certified …
    #assert_standard_axioms OpenCDR.Verifier.tables_wellFormed -- Tables.v1.WellFormed = true
    #assert_standard_axioms OpenCDR.Verifier.exports_eq        -- exported functions = certified term
    #assert_verifier_subset OpenCDR.Verifier.exported allowing [ …reviewed primitives… ]
    #assert_imports_exclude OpenCDR.Verifier [OpenCDR.IR.Spec, OpenCDR.IR.Text]
-/

#assert_standard_axioms OpenCDR.IR.canonical
#assert_standard_axioms OpenCDR.IR.safeIRb_iff
#assert_standard_axioms OpenCDR.IR.text_bidi_contained
#assert_package_axioms
