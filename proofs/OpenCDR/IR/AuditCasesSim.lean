import OpenCDR.Audit
import OpenCDR.IR.VerifierKillCases
import OpenCDR.IR.Proofs.Sim.Run
import OpenCDR.IR.Proofs.Sim.StepRows
import OpenCDR.IR.Proofs.Sim.Anims
import OpenCDR.IR.Proofs.Sim.Metas
import OpenCDR.IR.Proofs.Sim.Pages
import OpenCDR.IR.Proofs.Sim.Simulation
import OpenCDR.Certified
import OpenCDR.Exports
import OpenCDRWasm

/-!
# Slice C of the T1/T2 proof (#87, task #274): the run, the segments, `doc_iff`, T1 and T2, the exports

Each main lemma depends only on the standard axioms. The modules are proof-only: neither the verifier's closure
(`OpenCDR.Verifier`) nor the shipped root (`OpenCDRWasm`) imports them, nor the spec. Every module named in the
exclusion lists below is imported here, so a misspelt name fails the build instead of passing the check.
-/

namespace OpenCDR.IR.AuditCases

-- No proof module, present or future (`OpenCDR.IR.Proofs`), and none of the certificate, the cases or the spec, is in
-- the verifier's closure or the shipped module's.
#assert_imports_exclude_prefix OpenCDR.Verifier [OpenCDR.IR.Proofs, OpenCDR.Certified, OpenCDR.Exports,
  OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Theorems, OpenCDR.IR.Cases, OpenCDR.IR.VerifierCases,
  OpenCDR.IR.AuditCases, OpenCDR.IR.AuditCasesTextMeta, OpenCDR.IR.AuditCasesSim, OpenCDR.Audit]
#assert_imports_exclude_prefix OpenCDRWasm [OpenCDR.IR.Proofs, OpenCDR.Certified, OpenCDR.Exports,
  OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Theorems, OpenCDR.IR.Tables.V1, OpenCDR.IR.Cases,
  OpenCDR.IR.VerifierCases, OpenCDR.IR.AuditCases, OpenCDR.IR.AuditCasesTextMeta, OpenCDR.IR.AuditCasesSim,
  OpenCDR.Audit]

-- The prefix check refuses what it must: `Simulation` imports `Pages`.
/-- error: OpenCDR.IR.Proofs.Sim.Simulation imports OpenCDR.IR.Proofs.Sim.Pages, under OpenCDR.IR.Proofs.Sim.Pages -/
#guard_msgs in
#assert_imports_exclude_prefix OpenCDR.IR.Proofs.Sim.Simulation [OpenCDR.IR.Proofs.Sim.Pages]

-- The export binding refuses a declaration under another symbol.
/-- error: OpenCDR.Wasm.finishExport is not exported as opencdr_lean_step (it is exported as opencdr_lean_finish) -/
#guard_msgs in
#assert_export_name OpenCDR.Wasm.finishExport opencdr_lean_step

/-! ## The run and the segments -/
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.run_accM
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.accepts_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.unpack_pack
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.ctrl_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.done_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.end_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.rows_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.bands_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.bandLengths_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.anim_one
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.anims_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.meta_one
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.metas_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.ascFrom_length
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.strictlyAscending_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.colorFits_admitted
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.pageOk_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.page_anims
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.headerState_fits
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.laterPages_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.metaOk_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.firstAnims_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.firstPage_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.docOk_cons_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.doc_iff

/-! ## T1, T2 and the exports -/
#assert_standard_axioms OpenCDR.Verifier.sound
#assert_standard_axioms OpenCDR.Verifier.complete
#assert_standard_axioms OpenCDR.Verifier.certified
#assert_standard_axioms OpenCDR.Verifier.tables_wellFormed
#assert_standard_axioms OpenCDR.Verifier.gray8_accepted
#assert_standard_axioms OpenCDR.Verifier.gray8_safe
#assert_standard_axioms OpenCDR.Verifier.exports_eq
#assert_standard_axioms OpenCDR.Verifier.exported_certified

/-! The kill cases of the verifier mutants v02 and v07 (#275 D2) import neither the verifier's proofs (the `Sim` modules) nor the
certificate. The spec's own proofs (`Canonical`, `Bidi`) come in through `Cases` and are not the verifier's. -/
#assert_imports_exclude_prefix OpenCDR.IR.VerifierKillCases [OpenCDR.IR.Proofs.Sim, OpenCDR.Certified, OpenCDR.Exports]

end OpenCDR.IR.AuditCases
