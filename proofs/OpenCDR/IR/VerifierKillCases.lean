import OpenCDR.Verifier
import OpenCDR.IR.Cases

/-!
# Kernel cases that kill the verifier mutants v02 and v07 (ADR-0004; #275 D2)

Each mutant of `proofs/mutants/v02-*` and `v07-*` is killed by a case of this file, which must fail under the mutant and
pass without it. The other verifier mutants are killed by `VerifierCases`, `VerifierMaskCases` or `VerifierMaybeCases`,
whose cases are the case group of their `Killed-by:` lines.

This file imports `Verifier` and `Cases` only: no `Certified`, no `Sim` module (the kill rule needs the case group to be
independent of the proofs it is compared with). `#assert_imports_exclude_prefix` in `AuditCases` checks that.
-/

namespace OpenCDR.Verifier.KillCases

open OpenCDR.IR OpenCDR.IR.Cases OpenCDR.IR.Text

abbrev vf : VerifierAbi := OpenCDR.Verifier.build fixture

/-- The verifier's acceptance of a document: the host's threading (`run`) and the final test (`finish`). -/
def acceptsB (V : VerifierAbi) (r : RawParams) (frames : List Frame) : Bool :=
  match run V r State.zero frames with
  | some s => V.finish r s
  | none => false

/-- The verifier's verdict and the spec's `safeIRb` on one document; a case is `(true, true)` or `(false, false)`. -/
def verdict (p : Params) (fs : List Frame) : Bool × Bool :=
  (acceptsB vf (RawParams.ofBytes p.bytes) fs, safeIRb P p fs)

/-! ### v02: a frame whose tag has bit 15 set is refused (the closed frame set, ir-contract) -/

/-- The gray8 stream with one frame of an unknown tag (`0x8001`, empty body) before `End`. -/
def unknownTagStream : List Frame :=
  (serialise gray8).dropLast ++ [frame 0x8001 [], endFrame]

example : verdict (params 3) unknownTagStream = (false, false) := by decide +kernel

example : verdict (params 3) (serialise gray8) = (true, true) := by decide +kernel

/-! ### v07: ZWNJ between a joining letter and a letter, across a transparent mark (RFC 5892 A.1, right context) -/

example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x0628, ZWNJ, 0x064E, 0x0627])⟩])) = (true, true) := by
  decide +kernel

example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x0628, ZWNJ, 0x0627])⟩])) = (true, true) := by
  decide +kernel

end OpenCDR.Verifier.KillCases
