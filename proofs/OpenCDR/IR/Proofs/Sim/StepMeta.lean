import OpenCDR.IR.Proofs.Sim.MetaKinds
import OpenCDR.IR.Proofs.Sim.ParamsBytes

/-!
# The `Meta` step: one metadata frame (#87, slice B, T1/T2 layer 2)

`Machine.metaStep` judges one `Meta` frame: the tag, a field still to come, the frame (`metaFrameOk`: the id after the
previous one, a known field, its value checked by kind) and the field's bit in the parameters' mask. This module proves
the single-frame iff the plan names (ir-proofs-t1t2-plan.md §1, the `Meta` row): on a machine in phase `Meta` and a
window holding the frame, the step returns a state exactly when the frame is `metaFrame e` for an entry `e` that the
spec's `metaEntryOk` accepts, whose field is above the previous one and kept by the mask, and a field is still to come;
the state is `metaState m e.field`.

* `meta_shape`: a frame with the `Meta` tag and its true body length is `metaBody` of its id and value bytes;
* `metaFrameOk_iff`: `metaFrameOk` on such a frame is the spec's entry condition (with `value_check`, `value_spec`,
  `metaKind_eq`);
* `mask_eq`: the verifier's mask test is `fieldKept`;
* `metaStep_iff`: the iff on `stepMachine`.

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier OpenCDR.IR.Proofs
open OpenCDR.IR.Text (Tables)

/-- The state after an accepted `Meta` frame of field `id`: one more field done, `id` the last, and the phase moves
on to `FrameStart` after the last declared field. -/
def metaState (m : Machine) (id : Nat) : Machine :=
  { m with metaDone := m.metaDone + 1, lastMeta := UInt64.ofNat id,
           phase := if decide (m.metaDone + 1 = m.metaCount) then phaseStart else phaseMeta }

/-- A frame with its true body length is its tag, its id and its value bytes. Rules out a `Meta` frame whose declared
length disagrees with its bytes. -/
theorem meta_shape (f : List UInt8) (h10 : 10 ≤ f.length) (htag : field f 0 4 = TAG_META)
    (hlen : field f 4 4 + 8 = f.length) : f = metaBody (field f 8 2) (f.drop 10) := by
  have hdrop : (f.drop 8).length = field f 4 4 := by rw [List.length_drop]; omega
  have hfe := frame_split f (by omega) hdrop
  rw [htag] at hfe
  have hs := drop_split f 8 2 (by omega)
  calc f = frame TAG_META (f.drop 8) := hfe
    _ = metaBody (field f 8 2) (f.drop 10) := by rw [hs]; rfl

/-- The inputs of a `Meta` frame check: the lookups agree, the id is a `u16`, the frame is within the window. -/
structure MetaFrameIn (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) : Prop where
  agree : LookupsAgree T L
  id : i < 65536
  window : 10 + vb.length ≤ 4096

/-- **`metaFrameOk` is the spec's entry condition.** On the frame of field `i` and value bytes `vb`, after the field
`last`, the verifier's frame check returns `id` exactly when `vb` is the bytes of a value `v` such that the spec's
`metaEntryOk` accepts `⟨i, v⟩`, the field is above `last`, and `id` is the field. Rules out an unknown field, a field
out of order or repeated, and a value the spec refuses. Relied on by `metaStep_iff`. -/
theorem metaFrameOk_iff (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) (h : MetaFrameIn T L i vb) :
    ∀ last id : UInt64, metaFrameOk L (metaBody i vb) (UInt64.ofNat (metaBody i vb).length) last = some id ↔
      ∃ v : MetaValue, vb = v.bytes ∧ metaEntryOk T ⟨i, v⟩ = true ∧ last.toNat < i ∧ id = UInt64.ofNat i := by
  intro last id
  obtain ⟨hA, hi, hw⟩ := h
  have hid : u16At (metaBody i vb) 8 = some (UInt64.ofNat i) := by
    rw [u16At_eq _ _ (by decide)]
    have h8 : (8 : UInt64).toNat = 8 := rfl
    rw [h8, metaBody_length]
    simp only [show 8 + 2 ≤ 10 + vb.length by omega, ↓reduceIte]
    rw [show (8 : Nat) = 8 + 0 from rfl, field_frame_body, field_left (by simp), field_u16, Nat.mod_eq_of_lt hi]
  have hiw : (UInt64.ofNat i).toNat = i := toNat_ofNat_lt' i (by omega)
  unfold metaFrameOk
  rw [hid, some_bind_eq, need_bind_some_iff, ltW_iff, hiw, metaKind_eq, hiw]
  unfold metaEntryOk
  cases hk : metaFields.lookup i with
  | none => simp [hk]
  | some k =>
    have hcap : ∀ c, k = .text c → c < 65536 := fun c hc => by have := metaFields_cap i k hk c hc; omega
    have hv := value_check T L k i vb ⟨hA, hw, hcap⟩
    have hs := value_spec T k vb hcap
    simp only [Option.map_some, some_bind_eq, hk]
    constructor
    · rintro ⟨hl, hval⟩
      cases hm : Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (metaBody i vb).length) (vkind k) with
      | none => rw [hm] at hval; simp at hval
      | some u =>
        rw [hm] at hval
        simp only [some_bind_eq, pure_some_eq, Option.some.injEq] at hval
        obtain ⟨v, hvb, hok⟩ := hs.mpr (hv.mp hm)
        exact ⟨v, hvb, hok, hl, hval.symm⟩
    · rintro ⟨v, hvb, hok, hl, rfl⟩
      refine ⟨hl, ?_⟩
      rw [hv.mpr (hs.mp ⟨v, hvb, hok⟩)]
      rfl


/-- **The verifier's mask test is `fieldKept`.** Bit `id − 1` of the parameters' mask, for an id of the table. Rules
out a field kept against the policy's `meta_fields`, or dropped though the policy keeps it. -/
theorem mask_eq (p : VParams) (i : Nat) (hi : i < 15) :
    (leW 1 (UInt64.ofNat i) && decide (((p.metaMask >>> (UInt64.ofNat i - 1)) &&& 1) = 1))
      = fieldKept (paramsOfV p) i := by
  have hiw : (UInt64.ofNat i).toNat = i := toNat_ofNat_lt' i (by omega)
  unfold fieldKept paramsOfV
  simp only [leW_eq, hiw, UInt64.reduceToNat]
  by_cases h0 : 1 ≤ i
  · have hs : (UInt64.ofNat i - 1).toNat = i - 1 := by
      rw [toNat_sub_of_le' _ _ (by rw [hiw]; simpa using h0), hiw]; rfl
    rw [decide_eq_toNat, UInt64.toNat_and, UInt64.toNat_shiftRight, hs, Nat.mod_eq_of_lt (by omega : i - 1 < 64)]
    simp only [UInt64.reduceToNat, Nat.and_one_is_mod, h0, decide_true, Bool.true_and]
  · simp [h0]

/-- **One `Meta` frame: the step succeeds iff the frame is a kept entry the spec accepts.** On a machine in phase
`Meta` and a window holding the frame, the step returns `m'` exactly when the frame is `metaFrame e` for an entry `e`
that `metaEntryOk` accepts (a field of the closed table, its value of the field's kind and in range, text within its
cap and passing the text predicate), whose field is above the last one, that the mask keeps (`fieldKept`), while a
declared field is still to come; and `m'` is `metaState m e.field`. Rules out an unknown, repeated, out-of-order or
dropped field, a malformed or out-of-range value, text the spec refuses, and a field past the declared count. Relied on
by the metadata segment of T1 and T2 (slice C). -/
theorem metaStep_iff (c : MetaCtx) (m : Machine) (f : List UInt8) (hi : MetaIn m f) (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' ↔
      ∃ e : MetaEntry, f = metaFrame e ∧ metaEntryOk c.T e = true ∧ m.lastMeta.toNat < e.field ∧
        fieldKept (paramsOfV c.p) e.field = true ∧ m.metaDone.toNat < m.metaCount.toNat ∧
        m' = metaState m e.field := by
  obtain ⟨⟨T, L, p, -⟩, hA⟩ := c
  obtain ⟨hm, hf⟩ := hi
  simp only
  have hcw : CONTROL_WINDOW = 4096 := rfl
  have hR : decide (m.phase = phaseRows) = false := by rw [hm]; decide
  have hB : decide (m.phase = phaseBegin) = false := by rw [hm]; decide
  have hMe : decide (m.phase = phaseMeta) = true := by rw [hm]; decide
  have hH : ¬ m.phase = phaseHeader := by rw [hm]; decide
  have hlenW : (UInt64.ofNat f.length).toNat = f.length := toNat_ofNat_lt' _ (by omega)
  unfold stepMachine
  simp only [hR, hB, hMe, hH, takeExact_frame f hf, metaStep, Bool.false_eq_true, ↓reduceIte]
  constructor
  · intro h
    cases h0 : u32At f 0 with
    | none => simp [h0] at h
    | some t =>
      cases h4 : u32At f 4 with
      | none => simp [h0, h4] at h
      | some bl =>
        simp only [h0, h4, some_bind_eq] at h
        rw [need_bind_some_iff] at h
        obtain ⟨hlen, h⟩ := h
        rw [decide_eq_true_eq] at hlen
        simp only [decide_false, Bool.false_eq_true, ↓reduceIte] at h
        rw [need_bind_some_iff, Bool.and_eq_true, decide_eq_true_eq, ltW_iff] at h
        obtain ⟨⟨htag, hcount⟩, h⟩ := h
        cases hfo : metaFrameOk L f (UInt64.ofNat f.length) m.lastMeta with
        | none => rw [hfo] at h; exact absurd h (by simp)
        | some id =>
          rw [hfo, some_bind_eq, need_bind_some_iff, pure_some_eq, Option.some.injEq] at h
          obtain ⟨hmask, rfl⟩ := h
          have hv0 := u32At_val f 0 t (by decide) h0
          have hv4 := u32At_val f 4 bl (by decide) h4
          have h10 : 10 ≤ f.length := by
            unfold metaFrameOk at hfo
            cases h8 : u16At f 8 with
            | none => simp [h8] at hfo
            | some _ =>
              rw [u16At_eq _ _ (by decide)] at h8
              have h8' : (8 : UInt64).toNat = 8 := rfl
              rw [h8'] at h8
              by_cases hc : 8 + 2 ≤ f.length
              · omega
              · simp [hc] at h8
          have htagN : field f 0 4 = TAG_META := by
            have h00 : (0 : UInt64).toNat = 0 := rfl
            rw [h00, htag] at hv0
            exact hv0.symm
          have hblN : field f 4 4 + 8 = f.length := by
            have h44 : (4 : UInt64).toNat = 4 := rfl
            rw [h44] at hv4
            have := congrArg UInt64.toNat hlen
            rw [hlenW, toNat_add_small _ _ (by rw [hv4]; have := field_lt f 4 4; simp at this ⊢; omega),
              hv4] at this
            exact this
          have hshape := meta_shape f h10 htagN hblN
          have hin : MetaFrameIn T L (field f 8 2) (f.drop 10) :=
            ⟨hA, by have := field_lt f 8 2; simpa using this, by rw [List.length_drop]; omega⟩
          rw [hshape] at hfo
          obtain ⟨v, hvb, hok, hlast, hid⟩ := (metaFrameOk_iff T L _ _ hin m.lastMeta id).mp hfo
          have hi15 : field f 8 2 < 15 := by
            unfold metaEntryOk at hok
            cases hk : metaFields.lookup (field f 8 2) with
            | none => simp [hk] at hok
            | some k => exact metaFields_id hk
          subst hid
          refine ⟨⟨field f 8 2, v⟩, ?_, hok, hlast, ?_, hcount, rfl⟩
          · rw [metaFrame_eq]
            simp only
            rw [← hvb]
            exact hshape
          · rw [← mask_eq p _ hi15]
            exact hmask
  · rintro ⟨⟨i, v⟩, rfl, hok, hlast, hkept, hcount, rfl⟩
    have hi15 : i < 15 := by
      unfold metaEntryOk at hok
      cases hk : metaFields.lookup i with
      | none => simp [hk] at hok
      | some k => exact metaFields_id hk
    rw [metaFrame_eq] at hf ⊢
    simp only at hf ⊢
    have hlen := metaBody_length i v.bytes
    have hin : MetaFrameIn T L i v.bytes := ⟨hA, by omega, by omega⟩
    have hfo := (metaFrameOk_iff T L i v.bytes hin m.lastMeta (UInt64.ofNat i)).mpr ⟨v, rfl, hok, hlast, rfl⟩
    have h0 : u32At (metaBody i v.bytes) 0 = some (UInt64.ofNat TAG_META) := u32At_frame_tag _ _ (by decide)
    have h4 : u32At (metaBody i v.bytes) 4 = some (UInt64.ofNat (u16 i ++ v.bytes).length) :=
      u32At_frame_len _ _ (by simp; omega)
    have hbl : UInt64.ofNat (u16 i ++ v.bytes).length + 8 = UInt64.ofNat (metaBody i v.bytes).length := by
      apply UInt64.toNat_inj.mp
      rw [toNat_add_small _ _ (by rw [toNat_ofNat_lt' _ (by simp; omega)]; simp; omega),
        toNat_ofNat_lt' _ (by simp; omega), toNat_ofNat_lt' _ (by omega), hlen]
      simp
      omega
    have htag : (UInt64.ofNat TAG_META : UInt64) = tagMeta := by decide
    have hmask := mask_eq p i hi15
    rw [hkept] at hmask
    simp only [h0, h4, some_bind_eq, need_bind_some_iff, hbl, htag, decide_true, Bool.true_and, ltW_iff,
      decide_eq_true_eq, hcount, true_and, hfo, hmask, pure_some_eq, metaState, ↓reduceIte]

/-- **An accepted entry fits the step's words and window.** An entry that `metaEntryOk` accepts has a field below 15
(so `metaState`'s `lastMeta` fits its 16 bits) and a frame of at most 1,036 bytes (a 1,024-byte text, its two length
bytes, the id and the frame header), within `CONTROL_WINDOW`. Rules out a T2 obligation `metaStep_iff` cannot meet: its
window hypothesis holds for every frame the spec serialises. Relied on by T2's metadata segment (slice C). -/
theorem metaEntry_bounds (T : Tables) (e : MetaEntry) (h : metaEntryOk T e = true) :
    e.field < 15 ∧ (metaFrame e).length ≤ 1036 := by
  obtain ⟨i, v⟩ := e
  unfold metaEntryOk at h
  cases hk : metaFields.lookup i with
  | none => simp [hk] at h
  | some k =>
    simp only [hk] at h
    have hcap := metaFields_cap i k hk
    refine ⟨metaFields_id hk, ?_⟩
    rw [metaFrame_eq, metaBody_length]
    cases k <;> cases v <;> simp only [OpenCDR.IR.metaValueOk, Bool.false_eq_true] at h
    · rename_i cap b
      have := hcap cap rfl
      simp only [Bool.and_eq_true, decide_eq_true_eq] at h
      simp only [MetaValue.bytes, List.length_append, u16_length]
      omega
    all_goals simp [MetaValue.bytes]

end OpenCDR.IR.Proofs.Sim
