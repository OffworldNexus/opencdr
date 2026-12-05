import OpenCDR.IR.Abi
import OpenCDR.IR.Tables
import OpenCDR.IR.Verifier.Machine

/-!
# The shipped IR v1 verifier as a `VerifierAbi` (ADR-0004; the wasm module is #166)

`build T` is the step function and the finish test of the host ABI (`images-ir.md` §4.2) for the
generated tables `T`. It imports only `Wire`, `Tables` and `Abi` (through `Abi`), and the verifier
modules under `OpenCDR.IR.Verifier`, which import nothing else of the package. `Spec.lean` and
`Text.lean` are never reached (`AuditCases` checks the boundary mechanically).

Acceptance is the ADR contract: a non-zero return refuses; `step` returns `none` for every refusal;
`finish` is `true` only after `End` with every declared page present.
-/

namespace OpenCDR.Verifier

open OpenCDR.IR OpenCDR.IR.Verifier

/-- `opencdr_verify_step`: the next state, or `none` for any non-zero code. -/
def step (T : OpenCDR.IR.Text.Tables) (raw : RawParams) (s : State) (len : UInt64) (w : Window) :
    Option State :=
  match decodeParams raw with
  | none => none
  | some p => (stepMachine T p (unpack s) len w.bytes.data.toList).map pack

/-- `opencdr_verify_end`: `true` iff the parameters are valid and the stream is complete. -/
def finish (raw : RawParams) (s : State) : Bool :=
  (decodeParams raw).isSome && decide ((unpack s).phase = phaseDone)

/-- The verifier for the tables `T` (well-formedness is `Tables.WellFormed`, checked by the gate). -/
def build (T : OpenCDR.IR.Text.Tables) : VerifierAbi := ⟨step T, finish⟩

end OpenCDR.Verifier
