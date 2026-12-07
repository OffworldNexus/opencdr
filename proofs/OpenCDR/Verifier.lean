import OpenCDR.IR.Abi
import OpenCDR.IR.Tables
import OpenCDR.IR.Verifier.Machine
import OpenCDR.IR.Verifier.Lookups

set_option compiler.extract_closed false

/-!
# The shipped IR v1 verifier as a `VerifierAbi` (ADR-0004; the wasm module is #166)

`step L` and `finish` are the host ABI (`images-ir.md` §4.2) over the built trees `L`. `build T` is the
same over `Lookups.ofTables T`: the trees are built once per `build` and shared by every step, so the
wasm module takes `Lookups.ofTables Tables.v1` as a closed term (`runtime/OpenCDRWasm.lean`).

It imports only `Wire`, `Tables` and `Abi` (through `Abi`), and the verifier modules under
`OpenCDR.IR.Verifier`, which import nothing else of the package. `Spec.lean` and `Text.lean` are never
reached (`AuditCases` checks the boundary mechanically).

Acceptance is the ADR contract: a non-zero return refuses; `step` returns `none` for every refusal;
`finish` is `true` only after `End` with every declared page present.
-/

namespace OpenCDR.Verifier

open OpenCDR.IR OpenCDR.IR.Verifier

/-- `opencdr_verify_step`: the next state, or `none` for any non-zero code. -/
def step (L : OpenCDR.IR.Verifier.Lookups) (raw : RawParams) (s : State) (len : UInt64)
    (w : Window) : Option State :=
  match decodeParams raw with
  | none => none
  | some p => (stepMachine L p (unpack s) len w.bytes.data.toList).map pack

/-- `opencdr_verify_end`: `true` iff the parameters are valid and the stream is complete. -/
def finish (raw : RawParams) (s : State) : Bool :=
  (decodeParams raw).isSome && decide ((unpack s).phase = phaseDone)

/-- The verifier for the tables `T` (well-formedness is `Tables.WellFormed`, checked by the gate). -/
def build (T : OpenCDR.IR.Text.Tables) : VerifierAbi :=
  ⟨step (Lookups.ofTables T), finish⟩

end OpenCDR.Verifier
