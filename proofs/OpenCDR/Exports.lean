import OpenCDR.Certified
import OpenCDR.IR.AuditCases
import OpenCDRWasm

/-!
# The wasm module's exports are the certified verifier (#87, ADR-0004 decision 6)

The module the hosts load is compiled from `runtime/OpenCDRWasm.lean`: `stepExport` and `finishExport`, over the
literal trees `Lookups.v1`. `exports_eq` states that the two exports, read as a `VerifierAbi` (`exported`), are
`build Tables.v1`, the term `certified` is about:

* `stepExport` takes the window as a bare `ByteArray` and re-checks `size ≤ CONTROL_WINDOW`. Every `Window` passes
  that check (`Window.small`), so its `else none` branch is unreachable from the host model;
* `lookupsV1` is `Lookups.v1`, which equals `Lookups.ofTables Tables.v1` by kernel evaluation (`v1_lookups_literal`).

So `exported_certified` holds: T1 and T2 for the exports themselves. This module imports `OpenCDRWasm`; the shipped
root never imports it back (`AuditCases`).
-/

namespace OpenCDR.Verifier

open OpenCDR.IR OpenCDR.IR.Text OpenCDR.IR.Verifier

/-- The wasm module's two Lean exports as a `VerifierAbi`: the glue passes the window's bytes to `stepExport` and
calls `finishExport` at the end. -/
def exported : VerifierAbi :=
  ⟨fun raw s len w => OpenCDR.Wasm.stepExport raw s len w.bytes, OpenCDR.Wasm.finishExport⟩

/-- **The exports are the certified term.** For every parameter block, state, length and `Window`, `stepExport`
answers as `(build Tables.v1).step`, and `finishExport` as `finish`. Rules out a module whose exports compute anything
other than the verifier T1 and T2 are proved for: another table, or a branch a host window can reach. -/
theorem exports_eq : exported = build Tables.v1 := by
  have hl : OpenCDR.Wasm.lookupsV1 = Lookups.ofTables Tables.v1 := OpenCDR.IR.AuditCases.v1_lookups_literal
  unfold exported build
  congr 1
  funext raw s len w
  unfold OpenCDR.Wasm.stepExport
  simp only [w.small, ↓reduceDIte, hl]

/-- **T1 and T2 for the exports.** -/
theorem exported_certified : Certified (Profile.v1 Tables.v1) exported :=
  exports_eq ▸ certified Tables.v1 tables_wellFormed

end OpenCDR.Verifier
