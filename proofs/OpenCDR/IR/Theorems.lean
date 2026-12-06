import OpenCDR.IR.Abi
import OpenCDR.IR.Spec
import OpenCDR.IR.Proofs.Bidi
import OpenCDR.IR.Proofs.Canonical
import OpenCDR.Audit

/-!
# The theorem list for IR v1 (ADR-0004)

Two kinds of statement:

* **Obligations** on a verifier (`Sound`, `Complete`): `Prop`s over any `VerifierAbi`.
  They are definitions here, not theorems: an arbitrary verifier does not satisfy them. #87 proves
  `Certified (Profile.v1 T) (Verifier.build T)` for every well-formed `T`, without `sorry`.
* **Spec theorems** (`canonical`, `text_bidi_contained`): true facts about the spec alone, which
  validate that `SafeIR` and the text predicate mean what downstream code relies on.

T4 is proved in `Proofs/Canonical.lean`, T5 in `Proofs/Bidi.lean`. The axiom checks at the end of this file
make the default build fail if either proof, or `safeIRb_iff`, ever depends on `sorry` (mutant s14).
-/

namespace OpenCDR.IR

open Text

/-! ## Verifier obligations -/

/-- **T1 soundness.** If the host accepts a document under some 32 parameter bytes, those bytes are
valid parameters `p` and the frames are `SafeIR` under `p`.

*Rules out:* any stream the encoder cannot safely consume reaching it (ADR-0004 decision 3).
*Relied on by:* the security argument of `images-ir.md` §5 and every encoder sizing buffers from the
header. An obligation on a verifier, proved for the shipped one by #87. -/
def Sound (P : Profile) (V : VerifierAbi) : Prop :=
  ∀ (paramBytes : List UInt8) (frames : List Frame), paramBytes.length = PARAMS_BYTES →
    Accepts V (RawParams.ofBytes paramBytes) frames →
      ∃ p, p.bytes = paramBytes ∧ SafeIR P p frames

/-- **T2 completeness.** Every `SafeIR` stream is accepted under its parameters.

*Rules out:* a verifier refusing honest images, and a vacuous T1 (reject-all satisfies it).
*Relied on by:* honest decoders and the differential oracle. An obligation, proved by #87. -/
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
document, so no two valid documents share a byte stream (that a document has one byte form is
`SafeIR`'s definition: the stream *is* `serialise d`).

*Rules out:* a parser differential across the trust boundary. Without it, a stream could be valid as
`d` to the verifier and read as another document by the encoder: a field written truncated to its
wire width (a `frame_count` of 65,536 in a `u16`, a width of 2³² read back as 0) or a frame boundary
that reads two ways. *Relied on by:* the encoder's stream reader, which may then trust every field
it reads to be the validated value (its differential against `parse` is slice 4); `safeIRb_iff`,
which turns every kernel-evaluated refusal in `Cases.lean` into a refusal of `SafeIR`. -/
theorem canonical (P : Profile) (p : Params) (d : Doc) (h : docOk P p d = true) :
    parse (serialise d) = some d :=
  Proofs.parse_serialise P p d h

/-- The executable form decides `SafeIR` (follows from `canonical`).

*Rules out:* a kernel case that refuses a stream with `safeIRb` while some valid document still
serialises to it: each `safeIRb … = false` case is a proof that `SafeIR` refuses the stream.
*Relied on by:* the refusal cases of `Cases.lean` (R3) and the verdict pairs of `VerifierCases`. -/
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
an isolate or embedding opened around it, nor leave one open after it.

*Rules out:* explicit-formatting spoofing through metadata text: embeddings, overrides and unbalanced
isolates (Trojan Source, CVE-2021-42574), whatever the generated tables admit. It covers the
explicit-embedding state (UAX #9 X1–X8) only: LRM, RLM, ALM and strong letters at a field's edge
still decide how neutrals beside it resolve.
*Relied on by:* consumers that wrap a field in FSI…PDI or `<bdi>`: the isolation stays intact. -/
theorem text_bidi_contained (T : Tables) (cps : List Nat) (h : cpsOk T cps = true)
    (fsiRtl : List Nat → Bool) (st : Bidi.XState) : Bidi.xRun fsiRtl st cps = st :=
  Text.Proofs.cpsOk_bidi_contained T cps h fsiRtl st

/-! The default build fails if a spec theorem leans on `sorry` or a non-standard axiom. -/

#assert_standard_axioms OpenCDR.IR.canonical
#assert_standard_axioms OpenCDR.IR.safeIRb_iff
#assert_standard_axioms OpenCDR.IR.text_bidi_contained

end OpenCDR.IR
