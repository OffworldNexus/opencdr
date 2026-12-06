import OpenCDR.IR.Abi
import OpenCDR.IR.Spec
import OpenCDR.IR.Proofs.Bidi

/-!
# The theorem list for IR v1 (ADR-0004)

Two kinds of statement:

* **Obligations** on a verifier (`Sound`, `Complete`): `Prop`s over any `VerifierAbi`.
  They are definitions here, not theorems: an arbitrary verifier does not satisfy them. #87 proves
  `Certified (Profile.v1 T) (Verifier.build T)` for every well-formed `T`, without `sorry`.
* **Spec theorems** (`canonical`, `text_bidi_contained`): true facts about the spec alone, which
  validate that `SafeIR` and the text predicate mean what downstream code relies on.

`canonical` is still `sorry`; `make proofs` refuses it (ADR-0004). T5 is proved in `Proofs/Bidi.lean`.
-/

namespace OpenCDR.IR

open Text

/-! ## Verifier obligations -/

/-- **T1 soundness.** If the host accepts a document under some 32 parameter bytes, those bytes are
valid parameters `p` and the frames are `SafeIR` under `p`. -/
def Sound (P : Profile) (V : VerifierAbi) : Prop :=
  ∀ (paramBytes : List UInt8) (frames : List Frame), paramBytes.length = PARAMS_BYTES →
    Accepts V (RawParams.ofBytes paramBytes) frames →
      ∃ p, p.bytes = paramBytes ∧ SafeIR P p frames

/-- **T2 completeness.** Every `SafeIR` stream is accepted under its parameters. -/
def Complete (P : Profile) (V : VerifierAbi) : Prop :=
  ∀ (p : Params) (frames : List Frame), SafeIR P p frames →
    Accepts V (RawParams.ofBytes p.bytes) frames

/-- What #87 proves for the shipped verifier (T1 and T2). T3, bounded work per call, is not a
`Prop` here: a Lean statement cannot observe work, so `#assert_verifier_subset` (Audit.lean) and the
measured worst-case fuel enforce it (ADR-0004 decision 4). -/
structure Certified (P : Profile) (V : VerifierAbi) : Prop where
  sound : Sound P V
  complete : Complete P V

/-! ## Spec theorems -/

/-- **T4 canonicity.** The bytes of a valid document determine it: reading them back gives the same
document. So any reader of the canonical form (the encoder's stream reader) sees exactly the value
the verifier validated, and one document has one byte form. -/
theorem canonical (P : Profile) (p : Params) (d : Doc) (h : docOk P p d = true) :
    parse (serialise d) = some d := by
  sorry

/-- The executable form decides `SafeIR` (follows from `canonical`). -/
theorem safeIRb_iff (P : Profile) (p : Params) (frames : List Frame) :
    safeIRb P p frames = true ↔ SafeIR P p frames := by
  constructor
  · intro h
    unfold safeIRb at h
    split at h
    · rename_i d _
      simp only [Bool.and_eq_true, beq_iff_eq] at h
      exact ⟨d, h.1, h.2⟩
    · contradiction
  · rintro ⟨d, hd, rfl⟩
    unfold safeIRb
    rw [canonical P p d hd]
    simp [hd]

/-- **T5 bidi containment.** Text that passes the predicate leaves the UAX #9 explicit-embedding
state exactly as it found it, for every surrounding state and every FSI resolution: it cannot close
an isolate or embedding opened around it, nor leave one open after it. -/
theorem text_bidi_contained (T : Tables) (cps : List Nat) (h : cpsOk T cps = true)
    (fsiRtl : List Nat → Bool) (st : Bidi.XState) : Bidi.xRun fsiRtl st cps = st :=
  Text.Proofs.cpsOk_bidi_contained T cps h fsiRtl st

end OpenCDR.IR
