import OpenCDR.Audit
import OpenCDR.IR.Proofs.Sim.StepMeta

/-!
# Slice B of the T1/T2 proof (#87, task #273): the text bridge and the `Meta` step

Each main lemma depends only on the standard axioms. The modules are proof-only: `AuditCases.lean` checks that neither
the verifier's closure (`OpenCDR.Verifier`) nor the shipped root (`OpenCDRWasm`) imports them.
-/

namespace OpenCDR.IR.AuditCases

/-! ## The text bridge -/
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.scan_find
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.wellFormedParts
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.inSorted_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.cccOf_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.joiningOf_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.composing_agree
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.lookupsAgree_ofTables
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.decide_eq_toNat
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.isIsolateOpen_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.isBidiMark_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.hardDeny_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.viramaBefore_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.joinsLeft_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.joinsRight_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.hangulComposes_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.composesW_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.marks_any_iff_head
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.carry_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.maybeOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.okAt_small
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.okAt_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.cpsOkFrom_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.isolatesBalanced_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.cpsOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.textOk_agree
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.textOk_eq

/-! ## The `Meta` step -/
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.value_spec
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.drop_split
#assert_standard_axioms OpenCDR.IR.Proofs.i16_toInt
#assert_standard_axioms OpenCDR.IR.Proofs.i32_toInt
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.byteAt_field
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.xor_top
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.utcOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.biased_range
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.gpsOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.altitudeOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.countOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.ratOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.daysIn_toNat
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.dateOk_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.count_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.altitude_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.utc_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.rational_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.gps_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.date_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.text_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.metaKind_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.metaFields_cap
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.value_check
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.meta_shape
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.metaFrameOk_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.mask_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.metaStep_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.metaEntry_bounds

end OpenCDR.IR.AuditCases
