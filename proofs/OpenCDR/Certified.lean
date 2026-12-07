import OpenCDR.IR.Proofs.Sim.Simulation
import OpenCDR.IR.Theorems
import OpenCDR.IR.Tables.V1

/-!
# T1 and T2 for the shipped verifier (#87, ADR-0004 decision 3)

`certified`: for every well-formed table `T`, `Verifier.build T` is `Sound` and `Complete` for `Profile.v1 T` in the
host model of `Abi.lean`. Both directions come from one equivalence, `doc_iff` (`Proofs/Sim/Simulation.lean`):

* **T1** (`sound`): an accepted stream decodes its 32 parameter bytes to some `v` (`accepts_iff`); the bytes are the
  spec's `paramsOf b`, which `Params.ok` accepts and which serialise back to `b` (`decodeParams_sound`); and the
  frames are `serialise d` for a `d` that `docOk` accepts (`doc_iff`, forward).
* **T2** (`complete`): a `SafeIR` stream's parameters are valid (`docOk` begins with `Params.ok`), so their bytes
  decode (`decodeParams_iff`) to the same parameters (`paramsOf_bytes`), and `doc_iff` backward accepts the frames.

`Complete` rules out the vacuous verifier; `gray8_accepted` is one stream the shipped verifier accepts through
`Abi.run`, checked by kernel evaluation of the verifier, independently of T2.

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.Verifier

open OpenCDR.IR OpenCDR.IR.Text OpenCDR.IR.Verifier OpenCDR.IR.Proofs.Sim

/-- The step context of a well-formed table and a decoded parameter value. -/
def ctxOf (T : Tables) (hw : T.WellFormed = true) (v : VParams) (bnd : ParamBounds v) : MetaCtx :=
  { T := T, L := Lookups.ofTables T, p := v, bnd := bnd, agree := lookupsAgree_ofTables T hw }

/-- **T1 for the shipped verifier.** -/
theorem sound (T : Tables) (hw : T.WellFormed = true) : Sound (Profile.v1 T) (build T) := by
  intro b frames hb hacc
  obtain ⟨v, hv, hm⟩ := (accepts_iff T _ frames).mp hacc
  have hb32 : b.length = 32 := hb
  obtain ⟨hpv, hok, hbytes⟩ := decodeParams_sound T b hb32 v hv
  have hok' : (paramsOfV v).ok (Profile.v1 T) = true := by rw [hpv]; exact hok
  obtain ⟨d, hd, hs⟩ := (doc_iff (ctxOf T hw v (paramBounds_of_decode T b hb32 v hv)) hok' frames).mp hm
  exact ⟨paramsOf b, hbytes, d, by rw [← hpv]; exact hd, hs⟩

/-- **T2 for the shipped verifier.** -/
theorem complete (T : Tables) (hw : T.WellFormed = true) : Complete (Profile.v1 T) (build T) := by
  rintro p frames ⟨d, hd, hs⟩
  have hok := docOk_ok _ p d hd
  have hlen := params_bytes_length p
  obtain ⟨v, hv⟩ := (decodeParams_iff T p.bytes hlen).mpr ⟨p, hok, rfl⟩
  obtain ⟨hpv, -, -⟩ := decodeParams_sound T p.bytes hlen v hv
  have hpe : paramsOfV v = p := hpv.trans (paramsOf_bytes T p hok)
  rw [accepts_iff]
  refine ⟨v, hv, (doc_iff (ctxOf T hw v (paramBounds_of_decode T p.bytes hlen v hv))
    (by show (paramsOfV v).ok (Profile.v1 T) = true; rw [hpe]; exact hok)
    frames).mpr ⟨d, ?_, hs⟩⟩
  show docOk (Profile.v1 T) (paramsOfV v) d = true
  rw [hpe]; exact hd

/-- **T1 and T2 for the shipped verifier, for every well-formed table** (what `Gate.t1_t2` states). -/
theorem certified : ∀ T : Tables, T.WellFormed = true → Certified (Profile.v1 T) (build T) :=
  fun T hw => ⟨sound T hw, complete T hw⟩

/-- The generated tables are well formed (`Tables.v1_wellFormed`, by kernel evaluation). -/
theorem tables_wellFormed : Tables.v1.WellFormed = true := Tables.v1_wellFormed

/-! ## Non-vacuity: a minimal stream accepted through `Abi.run` -/

/-- Parameters for one gray 8-bit pixel: sides 1, sRGB, layout 3, no animation, no metadata, one page. -/
def gray8Params : Params :=
  { maxWidth := 1, maxHeight := 1, colorSpace := 1, layout := 3, animation := false, metaMode := .none,
    pages := false, alphaTwin := false, maxPixels := 1, metaMask := 0 }

/-- A one-pixel gray 8-bit still image: one page, one picture, one band of one byte. -/
def gray8Doc : Doc :=
  { metadata := [], pages := [⟨1, 1, 3, 1, 1, 0, [⟨0, [[0x80]]⟩]⟩] }

/-- **The shipped verifier accepts a minimal gray 8-bit stream** under its 32 parameter bytes, through `Abi.run` and
`finish`, by kernel evaluation of the verifier itself (no theorem used, T2 included). Rules out a `Complete` proved of
a verifier that accepts nothing, independently of the proof of `Complete`. -/
theorem gray8_accepted :
    Accepts (build Tables.v1) (RawParams.ofBytes gray8Params.bytes) (serialise gray8Doc) := by
  have h : (run (build Tables.v1) (RawParams.ofBytes gray8Params.bytes) State.zero (serialise gray8Doc)).map
      (finish (RawParams.ofBytes gray8Params.bytes)) = some true := by decide +kernel
  cases hr : run (build Tables.v1) (RawParams.ofBytes gray8Params.bytes) State.zero (serialise gray8Doc) with
  | none => rw [hr] at h; cases h
  | some s => rw [hr] at h; exact ⟨s, hr, Option.some.inj h⟩

/-- The stream is `SafeIR` (the spec's side, by kernel evaluation of `docOk`). -/
theorem gray8_safe : SafeIR (Profile.v1 Tables.v1) gray8Params (serialise gray8Doc) := ⟨gray8Doc, by decide, rfl⟩

end OpenCDR.Verifier
