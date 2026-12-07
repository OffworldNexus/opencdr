import OpenCDR.IR.Spec
import OpenCDR.IR.Proofs.Canonical
import OpenCDR.IR.Proofs.Sim.StepFrames

/-!
# Typed metadata values, as the spec reads them back from their bytes (#87, slice B, `Meta`)

A `Meta` frame is `frame TAG_META (u16 id ++ vb)`, where `vb` are the value bytes. The verifier checks `vb` field by
field at fixed offsets; the spec says `vb = v.bytes` for a value `v` that `metaValueOk` accepts. This module states the
spec side once, as a property of `vb` alone:

* `pv k vb`: the value of kind `k` whose fields are read from `vb` at the offsets the verifier reads (as `parseMeta`);
* `kindLen k vb`: the length a value of kind `k` must have (text: two length bytes plus the declared length);
* `value_spec`: some `v` of kind `k` with `vb = v.bytes` passes `metaValueOk` exactly when `vb` has the kind's length
  and `pv k vb` passes it. So the verifier's checks on the fields of `vb` decide the spec's existential.

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Proofs
open OpenCDR.IR.Text (Tables)

/-- The `Meta` frame of field `i` with value bytes `vb`. -/
abbrev metaBody (i : Nat) (vb : List UInt8) : Frame := frame TAG_META (u16 i ++ vb)

theorem metaFrame_eq (e : MetaEntry) : metaFrame e = metaBody e.field e.value.bytes := rfl

theorem metaBody_length (i : Nat) (vb : List UInt8) : (metaBody i vb).length = 10 + vb.length := by
  simp only [metaBody, length_frame, List.length_append, u16_length]; omega

/-- The value of kind `k` read from the value bytes `vb`, at the offsets of `parseMeta`. -/
def pv : MetaKind → List UInt8 → MetaValue
  | .text _, v => .text (v.drop 2)
  | .dateTime, v => .dateTime (field v 0 2) (field v 2 1) (field v 3 1) (field v 4 1) (field v 5 1) (field v 6 1)
  | .utcOffset, v => .utcOffset (toInt 16 (field v 0 2))
  | .rational, v => .rational (field v 0 4) (field v 4 4)
  | .count, v => .count (field v 0 4)
  | .gps, v => .gps (toInt 32 (field v 0 4)) (toInt 32 (field v 4 4))
  | .altitude, v => .altitude (toInt 32 (field v 0 4))

/-- The length the value bytes of kind `k` must have: the fixed width, or two length bytes and the text. -/
def kindLen : MetaKind → List UInt8 → Nat
  | .text _, v => 2 + field v 0 2
  | .dateTime, _ => 7
  | .utcOffset, _ => 2
  | .rational, _ => 8
  | .count, _ => 4
  | .gps, _ => 8
  | .altitude, _ => 4

/-! ## Bytes read back -/

/-- Past the last byte, nothing. -/
theorem drop_end (vb : List UInt8) (o : Nat) (h : vb.length = o) : vb.drop o = [] :=
  List.drop_eq_nil_of_le (by omega)

/-- A text value: the value bytes are the length and the text, exactly when the length field is the text's. -/
theorem text_bytes (vb : List UInt8) (h : vb.length = 2 + field vb 0 2) :
    vb = (MetaValue.text (vb.drop 2)).bytes := by
  have hd := drop_split vb 0 2 (by omega)
  simp only [List.drop_zero, Nat.zero_add] at hd
  simp only [MetaValue.bytes, List.length_drop]
  rw [show vb.length - 2 = field vb 0 2 by omega]
  exact hd

/-- **The spec's value condition, on the value bytes alone.** Some value `v` of kind `k` with `vb = v.bytes` passes
`metaValueOk` exactly when `vb` has the kind's length and the value read back from it (`pv k vb`) passes. Rules out a
value the verifier must judge from bytes that do not determine it: the bytes of an accepted value are its canonical
encoding, so its fields are the ones the verifier reads. The text cap is a `u16` (the table's caps are 64, 256 and
1024). Relied on by `metaFrameOk_iff`. -/
theorem value_spec (T : Tables) (k : MetaKind) (vb : List UInt8) (hk : ∀ c, k = .text c → c < 65536) :
    (∃ v, vb = v.bytes ∧ metaValueOk T k v = true)
      ↔ (vb.length = kindLen k vb ∧ metaValueOk T k (pv k vb) = true) := by
  constructor
  · rintro ⟨v, rfl, hv⟩
    cases k <;> cases v <;> simp only [metaValueOk, Bool.false_eq_true] at hv
    · rename_i cap b
      have hc := hk cap rfl
      simp only [Bool.and_eq_true, decide_eq_true_eq] at hv
      simp only [kindLen, pv, MetaValue.bytes, List.length_append, u16_length,
        field_left (show 0 + 2 ≤ (u16 b.length).length by simp), field_u16, List.drop_left' (u16_length _)]
      rw [Nat.mod_eq_of_lt (by omega)]
      simp only [metaValueOk, hv, Bool.and_eq_true, decide_eq_true_eq, and_self]
    all_goals
      simp only [kindLen, pv, MetaValue.bytes, List.length_append, u8_length, u16_length, u32_length, i16_length,
        i32_length, Nat.reduceAdd, true_and]
      try simp (disch := simp) only [field_left, field_skip, List.length_append, u8_length, u16_length, u32_length,
        i32_length, Nat.reduceAdd, Nat.reduceSub, field_u8, field_u16, field_u32]
      simp only [metaValueOk, intIn, Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq] at hv ⊢
    · have := daysIn_le hv.1.1.1.2
      rw [Nat.mod_eq_of_lt (by omega), Nat.mod_eq_of_lt (by omega), Nat.mod_eq_of_lt (by omega),
        Nat.mod_eq_of_lt (by omega), Nat.mod_eq_of_lt (by omega), Nat.mod_eq_of_lt (by omega)]
      exact hv
    · rw [toInt16 _ (by omega) (by omega)]; exact hv
    · rw [Nat.mod_eq_of_lt (by omega), Nat.mod_eq_of_lt (by omega)]; exact hv
    · rw [Nat.mod_eq_of_lt (by omega)]; exact hv
    · rw [toInt32 _ (by omega) (by omega), toInt32 _ (by omega) (by omega)]; exact hv
    · rw [toInt32 _ (by omega) (by omega)]; exact hv
  · rintro ⟨hl, hv⟩
    refine ⟨pv k vb, ?_, hv⟩
    cases k with
    | text cap => exact text_bytes vb hl
    | dateTime =>
      simp only [kindLen] at hl
      simp only [pv, MetaValue.bytes, u8, u16, List.append_assoc]
      have h0 := drop_split vb 0 2 (by omega)
      have h2 := drop_split vb 2 1 (by omega)
      have h3 := drop_split vb 3 1 (by omega)
      have h4 := drop_split vb 4 1 (by omega)
      have h5 := drop_split vb 5 1 (by omega)
      have h6 := drop_split vb 6 1 (by omega)
      simp only [List.drop_zero, Nat.reduceAdd, drop_end vb 7 hl, List.append_nil] at h0 h2 h3 h4 h5 h6
      rw [h6] at h5; rw [h5] at h4; rw [h4] at h3; rw [h3] at h2; rw [h2] at h0
      exact h0
    | utcOffset =>
      simp only [kindLen] at hl
      simp only [pv, MetaValue.bytes]
      rw [i16_toInt _ (by have := field_lt vb 0 2; omega)]
      have h0 := drop_split vb 0 2 (by omega)
      simp only [List.drop_zero, Nat.zero_add, drop_end vb 2 hl, List.append_nil] at h0
      exact h0
    | rational =>
      simp only [kindLen] at hl
      simp only [pv, MetaValue.bytes, u32]
      have h0 := drop_split vb 0 4 (by omega)
      have h4 := drop_split vb 4 4 (by omega)
      simp only [List.drop_zero, Nat.reduceAdd, drop_end vb 8 hl, List.append_nil] at h0 h4
      rw [h4] at h0
      exact h0
    | count =>
      simp only [kindLen] at hl
      simp only [pv, MetaValue.bytes, u32]
      have h0 := drop_split vb 0 4 (by omega)
      simp only [List.drop_zero, Nat.zero_add, drop_end vb 4 hl, List.append_nil] at h0
      exact h0
    | gps =>
      simp only [kindLen] at hl
      simp only [pv, MetaValue.bytes]
      rw [i32_toInt _ (by have := field_lt vb 0 4; omega), i32_toInt _ (by have := field_lt vb 4 4; omega)]
      simp only [u32]
      have h0 := drop_split vb 0 4 (by omega)
      have h4 := drop_split vb 4 4 (by omega)
      simp only [List.drop_zero, Nat.reduceAdd, drop_end vb 8 hl, List.append_nil] at h0 h4
      rw [h4] at h0
      exact h0
    | altitude =>
      simp only [kindLen] at hl
      simp only [pv, MetaValue.bytes]
      rw [i32_toInt _ (by have := field_lt vb 0 4; omega)]
      have h0 := drop_split vb 0 4 (by omega)
      simp only [List.drop_zero, Nat.zero_add, drop_end vb 4 hl, List.append_nil, u32] at h0 ⊢
      exact h0

end OpenCDR.IR.Proofs.Sim
