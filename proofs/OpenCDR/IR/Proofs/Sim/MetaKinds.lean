import OpenCDR.IR.Proofs.Sim.MetaChecks
import OpenCDR.IR.Proofs.Sim.TextBridge

/-!
# One check per kind of the closed field table (#87, slice B, `Meta`)

For each kind `k`, on the frame `metaBody i vb`: `Verifier.metaValueOk` succeeds exactly when the value bytes have the
kind's length and the spec's `metaValueOk` accepts the value read back from them (`kindLen`, `pv`,
`MetaValues.lean`). `value_check` dispatches over the kinds; `metaKind_eq` maps the verifier's field table to the
spec's `metaFields`.

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier OpenCDR.IR.Proofs
open OpenCDR.IR.Text (Tables)

/-- **The count check is the spec's** (`1..16,777,215`, four bytes). Rules out a zero or oversized count, or a count
field of another length. Relied on by `value_check`. -/
theorem count_check (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) (hw : 10 + vb.length ≤ 4096) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (10 + vb.length)) .count = some ()
      ↔ (vb.length = kindLen .count vb ∧ OpenCDR.IR.metaValueOk T .count (pv .count vb) = true) := by
  simp only [Verifier.metaValueOk, kindLen, pv]
  rw [lenW _ _ hw]
  by_cases hn : vb.length = 4
  · rw [u32At_meta i vb 10 (by decide) (by decide)]
    simp only [hn, UInt64.reduceToNat, Nat.reduceAdd, Nat.reduceSub, beq_self_eq_true, Nat.le_refl, ↓reduceIte,
      need, some_bind_eq, countOk_eq, ofNat_field vb 0 4 (by decide), OpenCDR.IR.metaValueOk, true_and]
    split <;> simp_all
  · have : ¬ 10 + vb.length = 14 := by omega
    simp [this, hn, need]

/-- **The altitude check is the spec's** (±10⁹ mm, a signed `i32`). Rules out an altitude out of range or read
unsigned. Relied on by `value_check`. -/
theorem altitude_check (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) (hw : 10 + vb.length ≤ 4096) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (10 + vb.length)) .altitude = some ()
      ↔ (vb.length = kindLen .altitude vb ∧ OpenCDR.IR.metaValueOk T .altitude (pv .altitude vb) = true) := by
  simp only [Verifier.metaValueOk, kindLen, pv]
  rw [lenW _ _ hw]
  by_cases hn : vb.length = 4
  · rw [u32At_meta i vb 10 (by decide) (by decide)]
    have hf := field_lt vb 0 4
    simp only [hn, UInt64.reduceToNat, Nat.reduceAdd, Nat.reduceSub, beq_self_eq_true, Nat.le_refl, ↓reduceIte,
      need, some_bind_eq, altitudeOk_eq _ (by rw [ofNat_field vb 0 4 (by decide)]; simpa using hf),
      ofNat_field vb 0 4 (by decide), OpenCDR.IR.metaValueOk, true_and]
    split <;> simp_all
  · have : ¬ 10 + vb.length = 14 := by omega
    simp [this, hn, need]

/-- **The UTC offset check is the spec's** (−720..840 minutes, a multiple of 15, a signed `i16`; S3). Rules out an
offset out of range or off the quarter hour. Relied on by `value_check`. -/
theorem utc_check (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) (hw : 10 + vb.length ≤ 4096) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (10 + vb.length)) .utcOffset = some ()
      ↔ (vb.length = kindLen .utcOffset vb ∧ OpenCDR.IR.metaValueOk T .utcOffset (pv .utcOffset vb) = true) := by
  simp only [Verifier.metaValueOk, kindLen, pv]
  rw [lenW _ _ hw]
  by_cases hn : vb.length = 2
  · rw [u16At_meta i vb 10 (by decide) (by decide)]
    have hf := field_lt vb 0 2
    simp only [hn, UInt64.reduceToNat, Nat.reduceAdd, Nat.reduceSub, beq_self_eq_true, Nat.le_refl, ↓reduceIte,
      need, some_bind_eq, utcOk_eq _ (by rw [ofNat_field vb 0 2 (by decide)]; simpa using hf),
      ofNat_field vb 0 2 (by decide), OpenCDR.IR.metaValueOk, true_and]
    split <;> simp_all
  · have : ¬ 10 + vb.length = 12 := by omega
    simp [this, hn, need]

/-- **The rational check is the spec's** (two `u32` terms, both at least 1, coprime). Rules out a zero or unreduced
rational. Relied on by `value_check`. -/
theorem rational_check (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) (hw : 10 + vb.length ≤ 4096) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (10 + vb.length)) .rational = some ()
      ↔ (vb.length = kindLen .rational vb ∧ OpenCDR.IR.metaValueOk T .rational (pv .rational vb) = true) := by
  simp only [Verifier.metaValueOk, kindLen, pv]
  rw [lenW _ _ hw]
  by_cases hn : vb.length = 8
  · rw [u32At_meta i vb 10 (by decide) (by decide), u32At_meta i vb 14 (by decide) (by decide)]
    have hf0 := field_lt vb 0 4
    have hf4 := field_lt vb 4 4
    simp only [hn, UInt64.reduceToNat, Nat.reduceAdd, Nat.reduceSub, beq_self_eq_true, Nat.le_refl, ↓reduceIte,
      Nat.reduceLeDiff, need, some_bind_eq, OpenCDR.IR.metaValueOk, true_and]
    have e := ratOk_eq (UInt64.ofNat (field vb 0 4)) (UInt64.ofNat (field vb 4 4))
      (by rw [ofNat_field vb 0 4 (by decide)]; simpa using hf0) (by rw [ofNat_field vb 4 4 (by decide)]; simpa using hf4)
    rw [ofNat_field vb 0 4 (by decide), ofNat_field vb 4 4 (by decide)] at e
    rw [e]
    split <;> simp_all
  · have : ¬ 10 + vb.length = 18 := by omega
    simp [this, hn, need]

/-- **The GPS check is the spec's** (latitude ±9·10⁸, longitude ±1.8·10⁹ e7 degrees, signed `i32`s). Rules out a
position off the globe. Relied on by `value_check`. -/
theorem gps_check (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) (hw : 10 + vb.length ≤ 4096) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (10 + vb.length)) .gps = some ()
      ↔ (vb.length = kindLen .gps vb ∧ OpenCDR.IR.metaValueOk T .gps (pv .gps vb) = true) := by
  simp only [Verifier.metaValueOk, kindLen, pv]
  rw [lenW _ _ hw]
  by_cases hn : vb.length = 8
  · rw [u32At_meta i vb 10 (by decide) (by decide), u32At_meta i vb 14 (by decide) (by decide)]
    have hf0 := field_lt vb 0 4
    have hf4 := field_lt vb 4 4
    simp only [hn, UInt64.reduceToNat, Nat.reduceAdd, Nat.reduceSub, beq_self_eq_true, Nat.le_refl, ↓reduceIte,
      Nat.reduceLeDiff, need, some_bind_eq, OpenCDR.IR.metaValueOk, true_and]
    have e := gpsOk_eq (UInt64.ofNat (field vb 0 4)) (UInt64.ofNat (field vb 4 4))
      (by rw [ofNat_field vb 0 4 (by decide)]; simpa using hf0) (by rw [ofNat_field vb 4 4 (by decide)]; simpa using hf4)
    rw [ofNat_field vb 0 4 (by decide), ofNat_field vb 4 4 (by decide)] at e
    rw [e]
    split <;> simp_all
  · have : ¬ 10 + vb.length = 18 := by omega
    simp [this, hn, need]

/-- **The date check is the spec's** (year 1–9999, month 1–12, the day within the month, leap years, a time of day).
Rules out an impossible date, such as 29 February of a common year. Relied on by `value_check`. -/
theorem date_check (T : Tables) (L : Lookups) (i : Nat) (vb : List UInt8) (hw : 10 + vb.length ≤ 4096) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (10 + vb.length)) .dateTime = some ()
      ↔ (vb.length = kindLen .dateTime vb ∧ OpenCDR.IR.metaValueOk T .dateTime (pv .dateTime vb) = true) := by
  simp only [Verifier.metaValueOk, kindLen, pv]
  rw [lenW _ _ hw]
  by_cases hn : vb.length = 7
  · rw [u16At_meta i vb 10 (by decide) (by decide), byteAt_meta i vb 12 (by decide),
      byteAt_meta i vb 13 (by decide), byteAt_meta i vb 14 (by decide), byteAt_meta i vb 15 (by decide),
      byteAt_meta i vb 16 (by decide)]
    simp only [hn, UInt64.reduceToNat, Nat.reduceAdd, Nat.reduceSub, beq_self_eq_true, Nat.le_refl,
      Nat.reduceLeDiff, ↓reduceIte, need, some_bind_eq, dateOk_eq, ofNat_field vb _ 2 (by decide),
      ofNat_field vb _ 1 (by decide), OpenCDR.IR.metaValueOk, true_and]
    split <;> simp_all
  · have : ¬ 10 + vb.length = 17 := by omega
    simp [this, hn, need]

/-- The text of a `Meta` frame starts at byte 12: the value bytes after their length. -/
theorem drop_metaBody (i : Nat) (vb : List UInt8) : (metaBody i vb).drop 12 = vb.drop 2 := by
  have e : metaBody i vb = (u32 TAG_META ++ u32 (u16 i ++ vb).length ++ u16 i) ++ vb := by
    simp [metaBody, frame, List.append_assoc]
  rw [e, List.drop_append, List.drop_eq_nil_of_le (by simp)]
  simp

/-- The inputs of a value check: the lookups agree, the frame is within the window, and a text kind has a `u16` cap
(every kind of `metaFields` has: 64, 256, 1024). -/
structure KindIn (T : Tables) (L : Lookups) (k : OpenCDR.IR.MetaKind) (vb : List UInt8) : Prop where
  agree : LookupsAgree T L
  window : 10 + vb.length ≤ 4096
  cap : ∀ c, k = .text c → c < 65536

/-- **The text check is the spec's**: a length of 1 to the cap, the declared length the frame's, and the text predicate
(`textOk_agree`). Rules out empty text, text beyond its cap, a length field that disagrees with the frame, and text
the spec refuses. Relied on by `value_check`. -/
theorem text_check (T : Tables) (L : Lookups) (cap i : Nat) (vb : List UInt8) (h : KindIn T L (.text cap) vb) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (10 + vb.length)) (.text (UInt64.ofNat cap)) = some ()
      ↔ (vb.length = kindLen (.text cap) vb ∧ OpenCDR.IR.metaValueOk T (.text cap) (pv (.text cap) vb) = true) := by
  obtain ⟨hA, hw, hcap⟩ := h
  have hc : cap < 65536 := hcap cap rfl
  simp only [Verifier.metaValueOk, kindLen, pv]
  rw [u16At_meta i vb 10 (by decide) (by decide)]
  by_cases hn : 2 ≤ vb.length
  · have hf := field_lt vb 0 2
    have hF : (UInt64.ofNat (field vb 0 2)).toNat = field vb 0 2 := ofNat_field vb 0 2 (by decide)
    have hlen : decide (UInt64.ofNat (10 + vb.length) = 12 + UInt64.ofNat (field vb 0 2))
        = (10 + vb.length == 12 + field vb 0 2) := by
      rw [decide_eq_toNat, toNat_ofNat_lt' _ (by omega), toNat_add_small _ _ (by rw [hF]; simp; omega), hF]
      rfl
    simp only [UInt64.reduceToNat, show 10 + 2 ≤ 10 + vb.length by omega, ↓reduceIte, Nat.reduceSub,
      some_bind_eq, need_some_iff, leW_eq, hF, toNat_ofNat_lt' cap (by omega), hlen, dropW_eq, drop_metaBody,
      textOk_agree T L hA, OpenCDR.IR.metaValueOk, List.length_drop, Bool.and_eq_true, decide_eq_true_eq,
      beq_iff_eq]
    clear hF hlen
    by_cases ht : Text.textOk T (List.drop 2 vb) = true <;> simp only [ht, and_true]
    · constructor <;> intro hh <;> omega
    · simp
  · have : ¬ 10 + 2 ≤ 10 + vb.length := by omega
    simp only [UInt64.reduceToNat, this, ↓reduceIte, Nat.reduceAdd]
    simp only [Option.bind_eq_bind, Option.bind_none, reduceCtorEq, false_iff, not_and]
    intro h
    have := field_lt vb 0 2
    omega

/-- The verifier's kind of a spec kind (the cap as a word). -/
def vkind : OpenCDR.IR.MetaKind → Verifier.MetaKind
  | .text cap => .text (UInt64.ofNat cap)
  | .dateTime => .dateTime
  | .utcOffset => .utcOffset
  | .rational => .rational
  | .count => .count
  | .gps => .gps
  | .altitude => .altitude

/-- **The verifier's field table is the spec's.** `Verifier.metaKind` maps a field id to the kind (and text cap) that
`metaFields` gives it, and refuses the ids it does not list. Rules out a field read as another kind, or with another
text cap, and an id outside 1–14 accepted. -/
theorem metaKind_eq (w : UInt64) : Verifier.metaKind w = (metaFields.lookup w.toNat).map vkind := by
  unfold Verifier.metaKind
  simp only [decide_eq_toNat]
  simp only [UInt64.reduceToNat]
  generalize w.toNat = n
  simp only [metaFields, List.lookup]
  by_cases h1 : n = 1
  · subst h1; rfl
  by_cases h2 : n = 2
  · subst h2; rfl
  by_cases h3 : n = 3
  · subst h3; rfl
  by_cases h4 : n = 4
  · subst h4; rfl
  by_cases h5 : n = 5
  · subst h5; rfl
  by_cases h6 : n = 6
  · subst h6; rfl
  by_cases h7 : n = 7
  · subst h7; rfl
  by_cases h8 : n = 8
  · subst h8; rfl
  by_cases h9 : n = 9
  · subst h9; rfl
  by_cases h10 : n = 10
  · subst h10; rfl
  by_cases h11 : n = 11
  · subst h11; rfl
  by_cases h12 : n = 12
  · subst h12; rfl
  by_cases h13 : n = 13
  · subst h13; rfl
  by_cases h14 : n = 14
  · subst h14; rfl
  simp [beq_eq_false_iff_ne.mpr h1, beq_eq_false_iff_ne.mpr h2, beq_eq_false_iff_ne.mpr h3,
    beq_eq_false_iff_ne.mpr h4, beq_eq_false_iff_ne.mpr h5, beq_eq_false_iff_ne.mpr h6, beq_eq_false_iff_ne.mpr h7,
    beq_eq_false_iff_ne.mpr h8, beq_eq_false_iff_ne.mpr h9, beq_eq_false_iff_ne.mpr h10,
    beq_eq_false_iff_ne.mpr h11, beq_eq_false_iff_ne.mpr h12, beq_eq_false_iff_ne.mpr h13,
    beq_eq_false_iff_ne.mpr h14]

/-- Every text kind of the field table has a cap of at most 1024 (64, 256, 1024). Rules out a text field whose frame
could outgrow the control window. -/
theorem metaFields_cap (i : Nat) (k : OpenCDR.IR.MetaKind) (h : metaFields.lookup i = some k) :
    ∀ c, k = .text c → c ≤ 1024 := by
  have hi := metaFields_id h
  have all : ∀ j, j < 15 → (match metaFields.lookup j with
      | some (.text c) => decide (c ≤ 1024) | _ => true) = true := by decide
  intro c hc
  have := all i hi
  rw [h, hc] at this
  simpa using this

/-- **The verifier's value check is the spec's, for every kind.** On a `Meta` frame of field `i` and value bytes
`vb`, `Verifier.metaValueOk` at the kind of `k` succeeds exactly when `vb` has the kind's length and the spec accepts the
value read back from it. With `value_spec`, that is "`vb` is the bytes of a value the spec accepts". Rules out a value
of the wrong length, a date, offset, rational, count, position or altitude outside its range, and text the spec
refuses or beyond its cap. Relied on by `metaFrameOk_iff`. -/
theorem value_check (T : Tables) (L : Lookups) (k : OpenCDR.IR.MetaKind) (i : Nat) (vb : List UInt8)
    (h : KindIn T L k vb) :
    Verifier.metaValueOk L (metaBody i vb) (UInt64.ofNat (metaBody i vb).length) (vkind k) = some ()
      ↔ (vb.length = kindLen k vb ∧ OpenCDR.IR.metaValueOk T k (pv k vb) = true) := by
  obtain ⟨hA, hw, hc⟩ := h
  rw [metaBody_length]
  cases k with
  | text cap => exact text_check T L cap i vb ⟨hA, hw, hc⟩
  | dateTime => exact date_check T L i vb hw
  | utcOffset => exact utc_check T L i vb hw
  | rational => exact rational_check T L i vb hw
  | count => exact count_check T L i vb hw
  | gps => exact gps_check T L i vb hw
  | altitude => exact altitude_check T L i vb hw

end OpenCDR.IR.Proofs.Sim
