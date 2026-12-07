import OpenCDR.IR.Proofs.Sim.Params

/-!
# The 32 parameter bytes as the spec's `Params`: the decoder accepts exactly the valid blocks (#87, layer 1b)

The decoder's test and value (`Params.lean`, `decCond_iff_words`) are read off the byte fields here: `NCf` is the
field-level form of the test, `paramsOf` the spec's parameters of a block, and the iffs below relate them to the
spec's `Params.ok` and to `Params.bytes`:

* `decCond_iff_bytes`: the decoder's test on a 32-byte block is `NCf`.
* `ok_paramsOf` and `bytes_paramsOf`: a block satisfying `NCf` is `Params.ok` and serialises back to itself.
* `NCf_of_params`: every valid parameter value serialises to a block that satisfies `NCf`.
* `decodeParams_iff`: `(∃ v, decodeParams (ofBytes b) = some v) ↔ ∃ p, Params.ok P p ∧ p.bytes = b`
  (T2 completeness and T1 soundness of the parameter block).
* `decodeParams_sound`: an accepted block decodes to the parameters it carries (`paramsOfV v = paramsOf b`).
* `params_bytes_length`: every serialised block is 32 bytes.

Rules out a block the decoder accepts that the spec refuses, a valid block it refuses, and an accepted block whose
bytes do not re-serialise to the same 32 bytes.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-! ## The 32 bytes as a parameter block -/

/-- The decoder's checks, read off the fields of the 32 bytes (the conjunction `decCond` decides). -/
def NCf (b : List UInt8) : Prop :=
  field b 0 2 = 1 ∧ field b 2 2 = 1 ∧ (field b 14 2 / 32) % 8 = 0 ∧ (field b 14 2 / 2) % 4 ≤ 2
    ∧ field b 4 4 ≤ 65535 ∧ field b 8 4 ≤ 65535
    ∧ ((field b 12 2 = 1 ∨ field b 12 2 = 2) ∧ 1 ≤ field b 14 2 / 256 ∧ field b 14 2 / 256 ≤ 8)
    ∧ ((field b 14 2 / 16) % 2 = 1 → (field b 14 2 / 256 = 1 ∨ field b 14 2 / 256 = 5))
    ∧ field b 24 2 + 65536 * field b 26 2 + 4294967296 * field b 28 4 < 16384
    ∧ ((field b 14 2 / 2) % 4 = 0 ↔ field b 24 2 + 65536 * field b 26 2 + 4294967296 * field b 28 4 = 0)

/-- **The decoder's test on a byte block is `NCf`.** Rules out an accepted block that violates a check the
spec states (the version, the reserved flags, the mode, the sides, the colour space, the alpha twin, the
metadata mask). -/
theorem decCond_iff_bytes (b : List UInt8) (hb : b.length = 32) :
    decCond (RawParams.ofBytes b) = true ↔ NCf b := by
  obtain ⟨w0, w1, -, w3⟩ := raw_words b hb
  exact decCond_iff_words (RawParams.ofBytes b)
    ⟨field b 0 2, field b 2 2, field b 4 4, field b 8 4, field b 12 2, field b 14 2, field b 24 2,
      field b 26 2, field b 28 4, w0, w1, w3, field_lt b 0 2, field_lt b 2 2, field_lt b 4 4,
      field_lt b 8 4, field_lt b 12 2, field_lt b 14 2⟩

/-- The metadata mode of a code: 0 none, 1 keep, 2 external (the inverse of `MetaMode.code` on 0 to 2). -/
def MetaMode.ofCode (m : Nat) : MetaMode :=
  if m = 0 then .none else if m = 1 then .keep else .external

/-- The spec's parameters read off a byte block (the decoder's values, as the spec's fields). -/
def paramsOf (b : List UInt8) : Params where
  maxWidth := field b 4 4
  maxHeight := field b 8 4
  colorSpace := field b 12 2
  layout := field b 14 2 / 256
  animation := decide (field b 14 2 % 2 = 1)
  metaMode := MetaMode.ofCode (field b 14 2 / 2 % 4)
  pages := decide (field b 14 2 / 8 % 2 = 1)
  alphaTwin := decide (field b 14 2 / 16 % 2 = 1)
  maxPixels := field b 16 8
  metaMask := field b 24 2 + 65536 * field b 26 2 + 4294967296 * field b 28 4

/-- The flags word of `paramsOf` is the block's flags word, when the reserved bits are zero and the mode
is 0 to 2. Rules out a block whose re-serialised flags differ from the bytes it came from. -/
theorem flags_paramsOf (b : List UInt8) (h1 : (field b 14 2 / 32) % 8 = 0)
    (h2 : (field b 14 2 / 2) % 4 ≤ 2) : Params.flags (paramsOf b) = field b 14 2 := by
  unfold Params.flags paramsOf
  have hm : field b 14 2 / 2 % 4 = 0 ∨ field b 14 2 / 2 % 4 = 1 ∨ field b 14 2 / 2 % 4 = 2 := by omega
  by_cases a : field b 14 2 % 2 = 1 <;> by_cases pg : field b 14 2 / 8 % 2 = 1 <;>
    by_cases tw : field b 14 2 / 16 % 2 = 1 <;>
    rcases hm with hm | hm | hm <;>
    simp [a, pg, tw, hm, MetaMode.ofCode, MetaMode.code] <;> omega

/-- **The spec accepts the parameters read off a valid block.** Rules out a block the decoder accepts whose
decoded parameters the spec's `Params.ok` refuses: each clause of `ok` is one of the checks of `NCf`. -/
theorem ok_paramsOf (T : Text.Tables) (b : List UInt8) (h : NCf b) :
    Params.ok (Profile.v1 T) (paramsOf b) = true := by
  obtain ⟨n0, n1, n2, n3, n4, n5, n6, n7, n8, n9⟩ := h
  have hpx : field b 16 8 < 2 ^ 64 := field_lt b 16 8
  have hcf := (spec_colorFits T (field b 12 2) (field b 14 2 / 256)).mpr n6
  have hl : field b 14 2 / 256 < 256 := by have := n6.2.2; omega
  have hat := fun (h : field b 14 2 / 16 % 2 = 1) => (spec_alphaTwin T (field b 14 2 / 256) hl).mpr
    (n7 h)
  unfold Params.ok paramsOf
  simp only [Bool.and_eq_true, decide_eq_true_eq, Bool.or_eq_true, Bool.not_eq_true', decide_eq_false_iff_not]
  refine ⟨⟨⟨⟨⟨⟨⟨⟨n4, n5⟩, hpx⟩, hcf⟩, ?_⟩, hl⟩, ?_⟩, n8⟩, ?_⟩
  · by_cases h7 : field b 14 2 / 16 % 2 = 1
    · exact Or.inr (hat h7)
    · exact Or.inl h7
  · rcases n6.1 with h | h <;> simp only [h] <;> decide
  · by_cases hz : field b 14 2 / 2 % 4 = 0
    · have hmz := n9.mp hz
      simp [MetaMode.ofCode, hz, hmz]
    · have hmz : ¬ (field b 24 2 + 65536 * field b 26 2 + 4294967296 * field b 28 4 = 0) :=
        fun h => hz (n9.mpr h)
      have hne : (MetaMode.ofCode (field b 14 2 / 2 % 4) == MetaMode.none) = false := by
        unfold MetaMode.ofCode
        split <;> simp_all <;> split <;> simp_all
      have hne2 : ((field b 24 2 + 65536 * field b 26 2 + 4294967296 * field b 28 4) == 0) = false := by
        simpa using hmz
      rw [hne, hne2]; rfl

/-- **`Params.bytes` has 32 bytes.** Rules out a serialisation whose length is not the parameter block's:
the decoder reads exactly 32 bytes (`PARAMS_BYTES`). -/
theorem params_bytes_length (p : Params) : p.bytes.length = 32 := by
  simp [Params.bytes, u16, u32, u64, IR_VERSION, KIND_IMAGE, OpenCDR.IR.Proofs.le_length]

/-- **The spec's parameters serialise back to the block they were read from.** Rules out a valid block
whose re-serialisation differs from the bytes the decoder accepted (T1 soundness: the decoded parameters
are the bytes). -/
theorem bytes_paramsOf (b : List UInt8) (hb : b.length = 32) (h : NCf b) : (paramsOf b).bytes = b := by
  obtain ⟨n0, n1, n2, n3, -, -, -, -, n8, -⟩ := h
  have z0 : field b 26 2 = 0 := by omega
  have z1 : field b 28 4 = 0 := by omega
  refine Eq.trans ?_ (bytes_encode b hb).symm
  unfold Params.bytes
  rw [flags_paramsOf b n2 n3]
  simp only [paramsOf, u16, u32, u64, IR_VERSION, KIND_IMAGE, n0, n1, z0, z1, Nat.mul_zero,
    Nat.add_zero]

/-! ## The fields of a serialised parameter block -/

/-- **The fields of `p.bytes` are the parameters.** Rules out a serialisation whose fields are read at the
wrong offsets: each field is the `le` of its own value at its own offset (`field_left`, `field_skip`). -/
theorem fields_bytes (p : Params) :
    field p.bytes 0 2 = 1 ∧ field p.bytes 2 2 = 1 ∧ field p.bytes 4 4 = p.maxWidth % 4294967296
      ∧ field p.bytes 8 4 = p.maxHeight % 4294967296 ∧ field p.bytes 12 2 = p.colorSpace % 65536
      ∧ field p.bytes 14 2 = Params.flags p % 65536 ∧ field p.bytes 16 8 = p.maxPixels % 18446744073709551616
      ∧ field p.bytes 24 2 = p.metaMask % 65536 ∧ field p.bytes 26 2 = 0 ∧ field p.bytes 28 4 = 0 := by
  unfold Params.bytes
  simp [u16, u32, u64, IR_VERSION, KIND_IMAGE, OpenCDR.IR.Proofs.field_left,
    OpenCDR.IR.Proofs.field_skip, OpenCDR.IR.Proofs.field_le, OpenCDR.IR.Proofs.le_length]

/-- **The spec's flags are a 16-bit word with the reserved bits zero.** Rules out a parameter value whose
serialised flags exceed the word, or set a reserved bit, or disagree with the metadata mode. -/
theorem flags_facts (p : Params) (hl : p.layout < 256) (hm : p.metaMode.code ≤ 2) :
    Params.flags p < 65536 ∧ Params.flags p / 32 % 8 = 0 ∧ Params.flags p / 2 % 4 = p.metaMode.code
      ∧ (Params.flags p / 16 % 2 = 1 ↔ p.alphaTwin = true) ∧ Params.flags p / 256 = p.layout := by
  unfold Params.flags
  rcases p with ⟨mw, mh, cs, layout, anim, mm, pg, tw, mp, mk⟩
  cases anim <;> cases pg <;> cases tw <;> cases mm <;> simp [MetaMode.code] at hm hl ⊢ <;> omega

/-! ## The decoded value as the spec's parameters -/

/-- The spec's parameters of a decoded value (`decVP`'s fields, as the spec's types). -/
def paramsOfV (v : VParams) : Params where
  maxWidth := v.maxWidth.toNat
  maxHeight := v.maxHeight.toNat
  colorSpace := v.colour.toNat
  layout := v.layout.toNat
  animation := v.animation
  metaMode := MetaMode.ofCode v.metaMode.toNat
  pages := v.pages
  alphaTwin := v.alphaTwin
  maxPixels := v.maxPixels.toNat
  metaMask := v.metaMask.toNat

/-- `x &&& 1 = 1` is the animation bit of the low byte. Rules out an animation flag read from another bit. -/
theorem and1_iff (x : Nat) : x &&& 1 = 1 ↔ x % 2 = 1 := by
  rw [and_mod_byte x 1 (by decide)]
  have := (flag_bits (x % 256) (Nat.mod_lt _ (by decide))).2.2.2.1
  have e : (x % 256) % 2 = x % 2 := by omega
  rw [this, e]

/-- `x &&& 8 = 8` is the pages bit of the low byte. Rules out a pages flag read from another bit. -/
theorem and8_iff (x : Nat) : x &&& 8 = 8 ↔ (x / 8) % 2 = 1 := by
  rw [and_mod_byte x 8 (by decide)]
  have := (flag_bits (x % 256) (Nat.mod_lt _ (by decide))).2.2.1
  have e : (x % 256) / 8 % 2 = x / 8 % 2 := by omega
  rw [this, e]

/-- **The decoder's value is the block's parameters.** Rules out a decoded value that disagrees with the
block's fields on any parameter: every field of `decVP` is the word or shift the spec reads. -/
theorem paramsOfV_decVP (b : List UInt8) (hb : b.length = 32) (h : NCf b) :
    paramsOfV (decVP (RawParams.ofBytes b)) = paramsOf b := by
  obtain ⟨w0, w1, w2, w3⟩ := raw_words b hb
  obtain ⟨n0, n1, n2, n3, n4, n5, n6, n7, n8, n9⟩ := h
  have hV0 : field b 0 2 < 65536 := field_lt b 0 2
  have hV1 : field b 2 2 < 65536 := field_lt b 2 2
  have hW : field b 4 4 < 4294967296 := field_lt b 4 4
  have hH : field b 8 4 < 4294967296 := field_lt b 8 4
  have hCS : field b 12 2 < 65536 := field_lt b 12 2
  have hFL : field b 14 2 < 65536 := field_lt b 14 2
  have eW : (field b 0 2 + 65536 * field b 2 2 + 4294967296 * field b 4 4) / 4294967296 = field b 4 4 := by
    omega
  have eH : (field b 8 4 + 4294967296 * field b 12 2 + 281474976710656 * field b 14 2) % 4294967296
      = field b 8 4 := by omega
  have eCS : (field b 8 4 + 4294967296 * field b 12 2 + 281474976710656 * field b 14 2) / 4294967296 % 65536
      = field b 12 2 := by omega
  have eFL : (field b 8 4 + 4294967296 * field b 12 2 + 281474976710656 * field b 14 2) / 281474976710656
      % 65536 = field b 14 2 := by omega
  have eL : (field b 8 4 + 4294967296 * field b 12 2 + 281474976710656 * field b 14 2) / 281474976710656
      % 65536 / 256 = field b 14 2 / 256 := by omega
  unfold paramsOfV decVP paramsOf
  simp only [UInt64.toNat_shiftRight, UInt64.toNat_and, UInt64.toNat_ofNat,
    Nat.reducePow, Nat.reduceMod, Nat.shiftRight_eq_div_pow, w0, w1, w2, w3, and4294967295, and65535,
    ← UInt64.toNat_inj, and1_iff, and8_iff, and16_iff, and3, eW, eH, eCS, eFL]

/-- **A valid parameter value serialises to a block the decoder's checks accept.** Rules out a spec-valid
parameter value the decoder would refuse (T2 completeness): each check of `NCf` is a clause of `Params.ok`
or a bit of the flags word (`flags_facts`). -/
theorem NCf_of_params (T : Text.Tables) (p : Params) (hok : Params.ok (Profile.v1 T) p = true) :
    NCf p.bytes := by
  have hcode : p.metaMode.code ≤ 2 := by cases p.metaMode <;> simp [MetaMode.code]
  unfold Params.ok at hok
  simp only [Bool.and_eq_true, decide_eq_true_eq, Bool.or_eq_true, Bool.not_eq_true',
    beq_iff_eq, MAX_SIDE] at hok
  obtain ⟨⟨⟨⟨⟨⟨⟨⟨hW, hH⟩, hPX⟩, hcf⟩, halp⟩, hL⟩, hCS⟩, hMK⟩, hMode⟩ := hok
  have hcz : p.metaMode.code = 0 ↔ p.metaMask = 0 := by
    have hiff : (p.metaMode == MetaMode.none) = true ↔ p.metaMask = 0 := by
      rw [hMode]; simp
    rw [← hiff]
    cases hm : p.metaMode <;> simp [MetaMode.code]
  have hW' : p.maxWidth ≤ 65535 := of_decide_eq_true hW
  have hH' : p.maxHeight ≤ 65535 := of_decide_eq_true hH
  have hL' : p.layout < 256 := hL
  have hcf' := (spec_colorFits T p.colorSpace p.layout).mp hcf
  obtain ⟨f0, f2, f4, f8, f12, f14, f16, f24, f26, f28⟩ := fields_bytes p
  obtain ⟨hF1, hF2, hF3, hF4, hF5⟩ := flags_facts p hL' hcode
  have hA : (Params.flags p / 16 % 2 = 1 → Params.flags p / 256 = 1 ∨ Params.flags p / 256 = 5) := by
    intro h
    rw [hF5]
    have hasA : (Profile.v1 T).hasAlphaTwin p.layout = true := by
      rcases halp with h' | h'
      · rw [hF4.mp h] at h'; exact absurd h' (by decide)
      · exact h'
    exact (spec_alphaTwin T p.layout hL').mp hasA
  have hw : p.maxWidth % 4294967296 = p.maxWidth := Nat.mod_eq_of_lt (by omega)
  have hh : p.maxHeight % 4294967296 = p.maxHeight := Nat.mod_eq_of_lt (by omega)
  have hc : p.colorSpace % 65536 = p.colorSpace := Nat.mod_eq_of_lt (by omega)
  have hf : Params.flags p % 65536 = Params.flags p := Nat.mod_eq_of_lt hF1
  have hmk : p.metaMask % 65536 = p.metaMask := Nat.mod_eq_of_lt (by have := hMK; omega)
  have hz : p.metaMask + 65536 * 0 + 4294967296 * 0 = p.metaMask := by omega
  unfold NCf
  rw [f0, f2, f4, f8, f12, f14, f24, f26, f28, hw, hh, hc, hf, hmk]
  refine ⟨rfl, rfl, ?_, ?_, ?_, ?_, ?_, hA, ?_, ?_⟩
  · omega
  · omega
  · omega
  · omega
  · refine ⟨?_, ?_, ?_⟩
    · rcases hcf' with ⟨h1, -⟩ ; omega
    · omega
    · omega
  · omega
  · rw [hz, hF3]; exact hcz

/-- **`decodeParams` accepts exactly the valid parameter blocks.** `(∃ v, decodeParams (ofBytes b) = some v)`
holds iff the spec's `Params.ok` holds for some parameters whose 32 bytes are `b`. T2 completeness: every valid
block is accepted. T1 soundness: every accepted block is a valid block (`decodeParams_sound`). Rules out a
verifier that accepts a parameter block the spec refuses, or refuses one it accepts. -/
theorem decodeParams_iff (T : Text.Tables) (b : List UInt8) (hb : b.length = 32) :
    (∃ v, decodeParams (RawParams.ofBytes b) = some v) ↔
      ∃ p : Params, Params.ok (Profile.v1 T) p = true ∧ p.bytes = b := by
  have hd : (∃ v, decodeParams (RawParams.ofBytes b) = some v) ↔ NCf b := by
    rw [← decCond_iff_bytes b hb]
    simp only [decodeParams_eq]
    by_cases h : decCond (RawParams.ofBytes b) = true
    · simp [h]
    · simp [h]
  rw [hd]
  constructor
  · intro h
    exact ⟨paramsOf b, ok_paramsOf T b h, bytes_paramsOf b hb h⟩
  · rintro ⟨p, hok, hpb⟩
    subst hpb
    exact NCf_of_params T p hok

/-- **A valid parameter value is in bounds.** `Params.ok` bounds the sides by `MAX_SIDE`, the pixels below `2⁶⁴`, the
layout below 256, the colour space below `2¹⁶` and the mask below `2¹⁴`. Rules out a header lemma assumed on a value
the spec refuses: the bounds the header lemmas take are discharged from `ok` (`Context.lean`). -/
theorem ok_bounds (P : Profile) (q : Params) (h : Params.ok P q = true) :
    q.maxWidth ≤ 65535 ∧ q.maxHeight ≤ 65535 ∧ q.maxPixels < 2 ^ 64 ∧ q.layout < 256 ∧ q.colorSpace < 2 ^ 16
      ∧ q.metaMask < 2 ^ 14 := by
  unfold Params.ok MAX_SIDE at h
  simp only [Bool.and_eq_true, decide_eq_true_eq] at h
  obtain ⟨⟨⟨⟨⟨⟨⟨⟨h1, h2⟩, h3⟩, -⟩, -⟩, h6⟩, h7⟩, h8⟩, -⟩ := h
  exact ⟨h1, h2, h3, h6, h7, h8⟩

/-- **The animation and pages bits of the flags word are the spec's flags** (bit 0 and bit 3). Rules out a flags word
that carries the animation or pages flag at another bit: the round trip reads both. -/
theorem flags_anim_pages (p : Params) (hl : p.layout < 256) (hm : p.metaMode.code ≤ 2) :
    (Params.flags p % 2 = 1 ↔ p.animation = true) ∧ (Params.flags p / 8 % 2 = 1 ↔ p.pages = true) := by
  unfold Params.flags
  rcases p with ⟨mw, mh, cs, layout, anim, mm, pg, tw, mp, mk⟩
  cases anim <;> cases pg <;> cases tw <;> cases mm <;> simp [MetaMode.code] at hm hl ⊢ <;> omega

/-- **The round trip: a valid parameter value's 32 bytes read back as the same parameters** (`paramsOf p.bytes = p`,
T2 completeness of the parameter block). Rules out a serialisation the decoder would read as other parameters: every
field of the block is read at its own offset and decodes to the value it encodes. -/
theorem paramsOf_bytes (T : Text.Tables) (p : Params) (hok : Params.ok (Profile.v1 T) p = true) :
    paramsOf p.bytes = p := by
  obtain ⟨hW, hH, hPx, hL, hCS, hMK⟩ := ok_bounds _ p hok
  have hm : p.metaMode.code ≤ 2 := by
    unfold MetaMode.code
    cases p.metaMode <;> decide
  obtain ⟨hflt, -, hcode, halpha, hlay⟩ := flags_facts p hL hm
  obtain ⟨hanim, hpg⟩ := flags_anim_pages p hL hm
  obtain ⟨-, -, f3, f4, f5, f6, f7, f8, f9, f10⟩ := fields_bytes p
  have hflags : field p.bytes 14 2 = Params.flags p := by rw [f6, Nat.mod_eq_of_lt hflt]
  rcases p with ⟨mw, mh, cs, layout, anim, mm, pg, tw, mp, mk⟩
  simp only [paramsOf, Params.mk.injEq] at *
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · rw [f3]; exact Nat.mod_eq_of_lt (by omega)
  · rw [f4]; exact Nat.mod_eq_of_lt (by omega)
  · rw [f5]; exact Nat.mod_eq_of_lt (by omega)
  · rw [hflags]; exact hlay
  · rw [hflags]; exact Bool.eq_iff_iff.mpr (by rw [decide_eq_true_eq]; exact hanim)
  · rw [hflags, hcode]; cases mm <;> rfl
  · rw [hflags]; exact Bool.eq_iff_iff.mpr (by rw [decide_eq_true_eq]; exact hpg)
  · rw [hflags]; exact Bool.eq_iff_iff.mpr (by rw [decide_eq_true_eq]; exact halpha)
  · rw [f7]; exact Nat.mod_eq_of_lt hPx
  · rw [f8, f9, f10]; omega

/-- **An accepted block decodes to the parameters it carries.** The decoded value is the spec's `paramsOf`
of the block, the spec accepts it (`Params.ok`), and it serialises back to the same 32 bytes. Rules out a
decoded value that disagrees with the bytes it came from. -/
theorem decodeParams_sound (T : Text.Tables) (b : List UInt8) (hb : b.length = 32) (v : VParams)
    (h : decodeParams (RawParams.ofBytes b) = some v) :
    paramsOfV v = paramsOf b ∧ Params.ok (Profile.v1 T) (paramsOf b) = true ∧ (paramsOf b).bytes = b := by
  have hc : decCond (RawParams.ofBytes b) = true := by
    rw [decodeParams_eq] at h
    split at h
    · assumption
    · simp at h
  have hn : NCf b := (decCond_iff_bytes b hb).mp hc
  have hv : v = decVP (RawParams.ofBytes b) := by
    rw [decodeParams_eq] at h
    simp only [hc, ↓reduceIte] at h
    exact (Option.some.inj h).symm
  subst hv
  exact ⟨paramsOfV_decVP b hb hn, ok_paramsOf T b hn, bytes_paramsOf b hb hn⟩

end OpenCDR.IR.Proofs.Sim
