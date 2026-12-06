import OpenCDR.IR.Text
import OpenCDR.IR.Verifier.Utf8
import OpenCDR.IR.Proofs.Sim.Bridge

/-!
# The UTF-8 decoder of the verifier is the spec's (#87, slice B, the text bridge)

`Verifier.decodeUtf8` reads the bytes as word operations (`UInt64`, `leW`, `inByte`); `Text.utf8Decode` reads
them as naturals (Unicode Table 3-7). This module proves that the two decoders agree on every byte list: the
verifier's code points, read as naturals, are the spec's, and both refuse the same lists. It is the first step of
the text bridge (`TextBridge.lean`): the text predicate is decided on the decoded code points.

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- A byte's word is its value. Rules out a byte whose word differs from the byte it came from. -/
theorem toNat_toUInt64_byte (b : UInt8) : (b.toUInt64).toNat = b.toNat := UInt8.toNat_toUInt64 b

/-- The verifier's byte-range test is the spec's `byteIn` on the bounds' values. Rules out a continuation-byte range
that the verifier tests at a bound other than the spec's. -/
theorem inByte_eq (b : UInt8) (lo hi : UInt64) :
    inByte b lo hi = OpenCDR.IR.Text.byteIn b lo.toNat hi.toNat := by
  unfold inByte OpenCDR.IR.Text.byteIn
  have e1 := leW_iff lo b.toUInt64
  have e2 := leW_iff b.toUInt64 hi
  rw [toNat_toUInt64_byte] at e1 e2
  cases h1 : leW lo b.toUInt64 <;> cases h2 : leW b.toUInt64 hi <;> simp_all

/-- A difference of words, where the subtrahend is not above the minuend, is the difference of values. Rules out a
wrapped difference in the decoder's continuation arithmetic. -/
theorem toNat_sub_of_le' (x c : UInt64) (h : c.toNat ≤ x.toNat) : (x - c).toNat = x.toNat - c.toNat :=
  UInt64.toNat_sub_of_le x c (UInt64.le_iff_toNat_le.mpr h)

/-- `a * k + b`, read as words, is the sum of values when it stays below `2⁶⁴`. Rules out a wrapped decoder value. -/
theorem toNat_mul_add (a k b : UInt64) (hlt : a.toNat * k.toNat + b.toNat < 2 ^ 64) :
    (a * k + b).toNat = a.toNat * k.toNat + b.toNat := by
  rw [UInt64.toNat_add, UInt64.toNat_mul]
  generalize hP : a.toNat * k.toNat = P at *
  rw [Nat.mod_eq_of_lt (show P < 2 ^ 64 by omega)]
  exact Nat.mod_eq_of_lt (by omega)

/-- The literal words the decoder uses, as their values (`rfl`). -/
theorem u64_lit_toNat_0x80 : (0x80 : UInt64).toNat = 128 := rfl
theorem u64_lit_toNat_0xBF : (0xBF : UInt64).toNat = 191 := rfl
theorem u64_lit_toNat_0xC0 : (0xC0 : UInt64).toNat = 192 := rfl
theorem u64_lit_toNat_0xE0 : (0xE0 : UInt64).toNat = 224 := rfl
theorem u64_lit_toNat_0xF0 : (0xF0 : UInt64).toNat = 240 := rfl

/-- A sum of words, when it stays below `2⁶⁴`, is the sum of values. Rules out a wrapped continuation sum. -/
theorem toNat_add_small (a b : UInt64) (h : a.toNat + b.toNat < 2 ^ 64) : (a + b).toNat = a.toNat + b.toNat := by
  rw [UInt64.toNat_add]; exact Nat.mod_eq_of_lt h

theorem u64_lit_toNat_64 : (64 : UInt64).toNat = 64 := rfl
theorem u64_lit_toNat_4096 : (4096 : UInt64).toNat = 4096 := rfl
theorem u64_lit_toNat_262144 : (262144 : UInt64).toNat = 262144 := rfl
theorem u64_lit_toNat_0x7F : (0x7F : UInt64).toNat = 127 := rfl
theorem u64_lit_toNat_0xC2 : (0xC2 : UInt64).toNat = 194 := rfl
theorem u64_lit_toNat_0xDF : (0xDF : UInt64).toNat = 223 := rfl
theorem u64_lit_toNat_0xE0' : (0xE0 : UInt64).toNat = 224 := rfl
theorem u64_lit_toNat_0xEF : (0xEF : UInt64).toNat = 239 := rfl
theorem u64_lit_toNat_0xED : (0xED : UInt64).toNat = 237 := rfl
theorem u64_lit_toNat_0x9F : (0x9F : UInt64).toNat = 159 := rfl
theorem u64_lit_toNat_0xA0 : (0xA0 : UInt64).toNat = 160 := rfl
theorem u64_lit_toNat_0x90 : (0x90 : UInt64).toNat = 144 := rfl
theorem u64_lit_toNat_0x8F : (0x8F : UInt64).toNat = 143 := rfl
theorem u64_lit_toNat_0xF4 : (0xF4 : UInt64).toNat = 244 := rfl
theorem u64_lit_toNat_0xF0' : (0xF0 : UInt64).toNat = 240 := rfl

/-- Two-byte value: `(x − 0xC0) · 64 + (y − 0x80)`, read as words, is the value of the naturals. -/
theorem val2 (x y : UInt64) (hx : 0xC0 ≤ x.toNat) (hy : 0x80 ≤ y.toNat)
    (hlt : (x.toNat - 192) * 64 + (y.toNat - 128) < 2 ^ 64) :
    ((x - 0xC0) * 64 + (y - 0x80)).toNat = (x.toNat - 192) * 64 + (y.toNat - 128) := by
  have hc : (0xC0 : UInt64).toNat ≤ x.toNat := by rw [u64_lit_toNat_0xC0]; exact hx
  have hd : (0x80 : UInt64).toNat ≤ y.toNat := by rw [u64_lit_toNat_0x80]; exact hy
  have hl : (x - 0xC0).toNat * (64 : UInt64).toNat + (y - 0x80).toNat < 2 ^ 64 := by
    rw [toNat_sub_of_le' x 0xC0 hc, toNat_sub_of_le' y 0x80 hd, u64_lit_toNat_64, u64_lit_toNat_0xC0,
      u64_lit_toNat_0x80]
    omega
  rw [toNat_mul_add _ _ _ hl, toNat_sub_of_le' x 0xC0 hc, toNat_sub_of_le' y 0x80 hd, u64_lit_toNat_64,
    u64_lit_toNat_0xC0, u64_lit_toNat_0x80]

/-- A product by a word, when it stays below `2⁶⁴`, is the product of values. -/
theorem toNat_mul_only (a k : UInt64) (h : a.toNat * k.toNat < 2 ^ 64) : (a * k).toNat = a.toNat * k.toNat := by
  rw [UInt64.toNat_mul]; exact Nat.mod_eq_of_lt h

/-- Three-byte value `(x − 0xE0) · 4096 + (y − 0x80) · 64 + (z − 0x80)`, read as words, is the naturals' value. -/
theorem val3 (x y z : UInt64) (hx : 0xE0 ≤ x.toNat) (hy : 0x80 ≤ y.toNat) (hz : 0x80 ≤ z.toNat)
    (hlt : (x.toNat - 224) * 4096 + (y.toNat - 128) * 64 + (z.toNat - 128) < 2 ^ 64) :
    ((x - 0xE0) * 4096 + (y - 0x80) * 64 + (z - 0x80)).toNat
      = (x.toNat - 224) * 4096 + (y.toNat - 128) * 64 + (z.toNat - 128) := by
  have hc : (0xE0 : UInt64).toNat ≤ x.toNat := by rw [u64_lit_toNat_0xE0']; exact hx
  have hd : (0x80 : UInt64).toNat ≤ y.toNat := by rw [u64_lit_toNat_0x80]; exact hy
  have he : (0x80 : UInt64).toNat ≤ z.toNat := by rw [u64_lit_toNat_0x80]; exact hz
  have hx64 : (x - 0xE0).toNat = x.toNat - 224 := by rw [toNat_sub_of_le' x 0xE0 hc, u64_lit_toNat_0xE0']
  have hy64 : (y - 0x80).toNat = y.toNat - 128 := by rw [toNat_sub_of_le' y 0x80 hd, u64_lit_toNat_0x80]
  have hz64 : (z - 0x80).toNat = z.toNat - 128 := by rw [toNat_sub_of_le' z 0x80 he, u64_lit_toNat_0x80]
  -- The three summands are below `2⁶⁴` because their sum is (each is at most the sum).
  have hA64 : (x.toNat - 224) * 4096 < 2 ^ 64 :=
    Nat.lt_of_le_of_lt (Nat.le_trans (Nat.le_add_right _ _) (Nat.le_add_right _ _)) hlt
  have hB64 : (y.toNat - 128) * 64 < 2 ^ 64 :=
    Nat.lt_of_le_of_lt (Nat.le_trans (Nat.le_add_left _ _) (Nat.le_add_right _ _)) hlt
  have hAB : (x.toNat - 224) * 4096 + (y.toNat - 128) * 64 < 2 ^ 64 :=
    Nat.lt_of_le_of_lt (Nat.le_add_right _ _) hlt
  have hxk : ((x - 0xE0) * 4096).toNat = (x.toNat - 224) * 4096 := by
    rw [toNat_mul_only (x - 0xE0) 4096 (by rw [hx64, u64_lit_toNat_4096]; exact hA64), hx64,
      u64_lit_toNat_4096]
  have hyk : ((y - 0x80) * 64).toNat = (y.toNat - 128) * 64 := by
    rw [toNat_mul_only (y - 0x80) 64 (by rw [hy64, u64_lit_toNat_64]; exact hB64), hy64, u64_lit_toNat_64]
  have hA : ((x - 0xE0) * 4096 + (y - 0x80) * 64).toNat = (x.toNat - 224) * 4096 + (y.toNat - 128) * 64 := by
    rw [toNat_add_small ((x - 0xE0) * 4096) ((y - 0x80) * 64) (by rw [hxk, hyk]; exact hAB), hxk, hyk]
  rw [toNat_add_small ((x - 0xE0) * 4096 + (y - 0x80) * 64) (z - 0x80) (by rw [hA, hz64]; exact hlt), hA, hz64]

/-- The partial sums of four summands are below `2⁶⁴` when the total is (`omega` on naturals only). -/
theorem parts4 (a b c d : Nat) (h : a + b + c + d < 2 ^ 64) :
    a + b < 2 ^ 64 ∧ a + b + c < 2 ^ 64 ∧ a < 2 ^ 64 ∧ b < 2 ^ 64 ∧ c < 2 ^ 64 ∧ d < 2 ^ 64 := by
  omega

/-- Four-byte value `(x − 0xF0) · 262144 + (y − 0x80) · 4096 + (z − 0x80) · 64 + (w − 0x80)`, read as words, is the
naturals' value. -/
theorem val4 (x y z w : UInt64) (hx : 0xF0 ≤ x.toNat) (hy : 0x80 ≤ y.toNat) (hz : 0x80 ≤ z.toNat)
    (hw : 0x80 ≤ w.toNat)
    (hlt : (x.toNat - 240) * 262144 + (y.toNat - 128) * 4096 + (z.toNat - 128) * 64 + (w.toNat - 128) < 2 ^ 64) :
    ((x - 0xF0) * 262144 + (y - 0x80) * 4096 + (z - 0x80) * 64 + (w - 0x80)).toNat
      = (x.toNat - 240) * 262144 + (y.toNat - 128) * 4096 + (z.toNat - 128) * 64 + (w.toNat - 128) := by
  have hc : (0xF0 : UInt64).toNat ≤ x.toNat := by rw [u64_lit_toNat_0xF0']; exact hx
  have hd : (0x80 : UInt64).toNat ≤ y.toNat := by rw [u64_lit_toNat_0x80]; exact hy
  have he : (0x80 : UInt64).toNat ≤ z.toNat := by rw [u64_lit_toNat_0x80]; exact hz
  have hf : (0x80 : UInt64).toNat ≤ w.toNat := by rw [u64_lit_toNat_0x80]; exact hw
  obtain ⟨hAB, hABC, hA, hB, hC, hD⟩ := parts4 _ _ _ _ hlt
  have hx64 : (x - 0xF0).toNat = x.toNat - 240 := by rw [toNat_sub_of_le' x 0xF0 hc, u64_lit_toNat_0xF0']
  have hy64 : (y - 0x80).toNat = y.toNat - 128 := by rw [toNat_sub_of_le' y 0x80 hd, u64_lit_toNat_0x80]
  have hz64 : (z - 0x80).toNat = z.toNat - 128 := by rw [toNat_sub_of_le' z 0x80 he, u64_lit_toNat_0x80]
  have hw64 : (w - 0x80).toNat = w.toNat - 128 := by rw [toNat_sub_of_le' w 0x80 hf, u64_lit_toNat_0x80]
  have hxk : ((x - 0xF0) * 262144).toNat = (x.toNat - 240) * 262144 := by
    rw [toNat_mul_only (x - 0xF0) 262144 (by rw [hx64, u64_lit_toNat_262144]; exact hA), hx64,
      u64_lit_toNat_262144]
  have hyk : ((y - 0x80) * 4096).toNat = (y.toNat - 128) * 4096 := by
    rw [toNat_mul_only (y - 0x80) 4096 (by rw [hy64, u64_lit_toNat_4096]; exact hB), hy64, u64_lit_toNat_4096]
  have hzk : ((z - 0x80) * 64).toNat = (z.toNat - 128) * 64 := by
    rw [toNat_mul_only (z - 0x80) 64 (by rw [hz64, u64_lit_toNat_64]; exact hC), hz64, u64_lit_toNat_64]
  have hAB2 : ((x - 0xF0) * 262144 + (y - 0x80) * 4096).toNat
      = (x.toNat - 240) * 262144 + (y.toNat - 128) * 4096 := by
    rw [toNat_add_small ((x - 0xF0) * 262144) ((y - 0x80) * 4096) (by rw [hxk, hyk]; exact hAB), hxk, hyk]
  have hABC2 : ((x - 0xF0) * 262144 + (y - 0x80) * 4096 + (z - 0x80) * 64).toNat
      = (x.toNat - 240) * 262144 + (y.toNat - 128) * 4096 + (z.toNat - 128) * 64 := by
    rw [toNat_add_small ((x - 0xF0) * 262144 + (y - 0x80) * 4096) ((z - 0x80) * 64)
      (by rw [hAB2, hzk]; exact hABC), hAB2, hzk]
  rw [toNat_add_small ((x - 0xF0) * 262144 + (y - 0x80) * 4096 + (z - 0x80) * 64) (w - 0x80)
    (by rw [hABC2, hw64]; exact hlt), hABC2, hw64]

/-- The low bound of the four-byte continuation: `0x90` after `0xF0`, else `0x80`. -/
theorem lo4_toNat (x : UInt64) :
    (if decide (x = 0xF0) then (0x90 : UInt64) else 0x80).toNat = if x.toNat = 0xF0 then 0x90 else 0x80 := by
  by_cases h : x.toNat = 0xF0
  · have e : x = 0xF0 := UInt64.toNat_inj.mp (by rw [h]; rfl)
    subst e
    rfl
  · have e : ¬ x = 0xF0 := fun e => h (by rw [e]; rfl)
    simp [e, h]

/-- The high bound of the four-byte continuation: `0x8F` after `0xF4`, else `0xBF`. -/
theorem hi4_toNat (x : UInt64) :
    (if decide (x = 0xF4) then (0x8F : UInt64) else 0xBF).toNat = if x.toNat = 0xF4 then 0x8F else 0xBF := by
  by_cases h : x.toNat = 0xF4
  · have e : x = 0xF4 := UInt64.toNat_inj.mp (by rw [h]; rfl)
    subst e
    rfl
  · have e : ¬ x = 0xF4 := fun e => h (by rw [e]; rfl)
    simp [e, h]

/-- The low bound of the three-byte continuation: `0xA0` after `0xE0`, else `0x80`. Rules out a bound read from the
wrong lead byte. -/
theorem lo3_toNat (x : UInt64) :
    (if decide (x = 0xE0) then (0xA0 : UInt64) else 0x80).toNat = if x.toNat = 0xE0 then 0xA0 else 0x80 := by
  by_cases h : x.toNat = 0xE0
  · have e : x = 0xE0 := UInt64.toNat_inj.mp (by rw [h]; rfl)
    subst e
    rfl
  · have e : ¬ x = 0xE0 := fun e => h (by rw [e]; rfl)
    simp [e, h]

/-- The high bound of the three-byte continuation: `0x9F` after `0xED`, else `0xBF`. -/
theorem hi3_toNat (x : UInt64) :
    (if decide (x = 0xED) then (0x9F : UInt64) else 0xBF).toNat = if x.toNat = 0xED then 0x9F else 0xBF := by
  by_cases h : x.toNat = 0xED
  · have e : x = 0xED := UInt64.toNat_inj.mp (by rw [h]; rfl)
    subst e
    rfl
  · have e : ¬ x = 0xED := fun e => h (by rw [e]; rfl)
    simp [e, h]

/-- One mapped step: a code point consed onto the decoded rest, mapped to naturals, is the spec's cons. -/
theorem step_map (v : UInt64) (w : Nat) (hv : v.toNat = w) (r : List UInt8) (xs : Option (List UInt64))
    (ih : xs.map (List.map UInt64.toNat) = OpenCDR.IR.Text.utf8Decode r) :
    (xs.map (v :: ·)).map (List.map UInt64.toNat) = (OpenCDR.IR.Text.utf8Decode r).map (w :: ·) := by
  rw [← ih, Option.map_map, Option.map_map]
  congr 1
  funext l
  simp [hv]

/-- The verifier's `decodeUtf8`, read as naturals, is the spec's `utf8Decode`, on every byte list of length at most
`n` (`decodeUtf8_eq`). Rules out a decoder that accepts a list the spec refuses, refuses one it accepts, or decodes
a value wrapped at the word's width. Induction on `n`: each branch of Table 3-7 recurses on a strictly shorter tail. -/
theorem decodeUtf8_eq_aux (n : Nat) : ∀ bs : List UInt8, bs.length ≤ n →
    (decodeUtf8 bs).map (List.map UInt64.toNat) = OpenCDR.IR.Text.utf8Decode bs := by
  induction n with
  | zero =>
    intro bs hb
    cases bs with
    | nil => rfl
    | cons _ _ => simp at hb
  | succ n ih =>
    intro bs hb
    cases bs with
    | nil => rfl
    | cons b0 rest =>
      have hr : rest.length ≤ n := by simp at hb; omega
      have hx : (b0.toUInt64).toNat = b0.toNat := toNat_toUInt64_byte b0
      have hb0 : b0.toNat < 256 := b0.toNat_lt
      unfold decodeUtf8 OpenCDR.IR.Text.utf8Decode
      simp only []
      -- one byte: `x ≤ 0x7F`
      by_cases h1 : b0.toNat ≤ 0x7F
      · have c1 : leW b0.toUInt64 0x7F = true :=
          (leW_iff _ _).mpr (by rw [hx, u64_lit_toNat_0x7F]; exact h1)
        simp only [c1, h1, ↓reduceIte]
        exact step_map _ _ hx rest _ (ih rest hr)
      have c1n : leW b0.toUInt64 0x7F = false := Bool.eq_false_iff.mpr fun h => h1 (by
        have := (leW_iff _ _).mp h
        rw [hx, u64_lit_toNat_0x7F] at this
        exact this)
      simp only [c1n, h1, Bool.false_eq_true, ↓reduceIte]
      -- two bytes: `0xC2 ≤ x ≤ 0xDF`
      by_cases h2 : 0xC2 ≤ b0.toNat ∧ b0.toNat ≤ 0xDF
      · have c2 : (leW 0xC2 b0.toUInt64 && leW b0.toUInt64 0xDF) = true := by
          rw [Bool.and_eq_true, leW_iff, leW_iff, hx, u64_lit_toNat_0xC2, u64_lit_toNat_0xDF]
          exact ⟨h2.1, h2.2⟩
        simp only [c2, h2, ↓reduceIte]
        cases rest with
        | nil => rfl
        | cons b1 r =>
          have hr' : r.length ≤ n := by simp at hb; omega
          by_cases hb1 : OpenCDR.IR.Text.byteIn b1 0x80 0xBF = true
          · have ci : inByte b1 0x80 0xBF = true := by
              rw [inByte_eq, u64_lit_toNat_0x80, u64_lit_toNat_0xBF]; exact hb1
            have hb1' := hb1
            unfold OpenCDR.IR.Text.byteIn at hb1'
            simp only [Bool.and_eq_true, decide_eq_true_eq] at hb1'
            simp only [ci, hb1, ↓reduceIte]
            have hv : ((b0.toUInt64 - 0xC0) * 64 + (b1.toUInt64 - 0x80)).toNat
                = (b0.toNat - 0xC0) * 64 + (b1.toNat - 0x80) := by
              rw [val2 b0.toUInt64 b1.toUInt64 (by rw [hx]; omega)
                (by rw [toNat_toUInt64_byte]; omega) (by rw [hx, toNat_toUInt64_byte]; omega), hx,
                toNat_toUInt64_byte]
            exact step_map _ _ hv r _ (ih r hr')
          · have ci : inByte b1 0x80 0xBF = false := by
              rw [inByte_eq, u64_lit_toNat_0x80, u64_lit_toNat_0xBF]
              exact Bool.eq_false_iff.mpr hb1
            simp [ci, hb1]
      have c2n : (leW 0xC2 b0.toUInt64 && leW b0.toUInt64 0xDF) = false := by
        apply Bool.eq_false_iff.mpr
        intro h
        apply h2
        have := h
        rw [Bool.and_eq_true, leW_iff, leW_iff, hx, u64_lit_toNat_0xC2, u64_lit_toNat_0xDF] at this
        exact this
      simp only [c2n, h2, Bool.false_eq_true, ↓reduceIte]
      -- three bytes: `0xE0 ≤ x ≤ 0xEF`
      by_cases h3 : 0xE0 ≤ b0.toNat ∧ b0.toNat ≤ 0xEF
      · have c3 : (leW 0xE0 b0.toUInt64 && leW b0.toUInt64 0xEF) = true := by
          rw [Bool.and_eq_true, leW_iff, leW_iff, hx, u64_lit_toNat_0xE0', u64_lit_toNat_0xEF]
          exact ⟨h3.1, h3.2⟩
        simp only [c3, h3, ↓reduceIte]
        cases rest with
        | nil => rfl
        | cons b1 rest1 =>
          cases rest1 with
          | nil => rfl
          | cons b2 r =>
            have hr' : r.length ≤ n := by simp at hb; omega
            have hb1l := b1.toNat_lt
            have hb2l := b2.toNat_lt
            have hlo3 : 0x80 ≤ (if b0.toNat = 0xE0 then 0xA0 else 0x80) := by
              by_cases e : b0.toNat = 0xE0 <;> simp [e]
            have hhi3 : (if b0.toNat = 0xED then 0x9F else 0xBF) ≤ 0xBF := by
              by_cases e : b0.toNat = 0xED <;> simp [e]
            have hiff3 : (inByte b1 (if decide (b0.toUInt64 = 0xE0) then 0xA0 else 0x80)
                (if decide (b0.toUInt64 = 0xED) then 0x9F else 0xBF) && inByte b2 0x80 0xBF)
                = (OpenCDR.IR.Text.byteIn b1 (if b0.toNat = 0xE0 then 0xA0 else 0x80)
                    (if b0.toNat = 0xED then 0x9F else 0xBF) && OpenCDR.IR.Text.byteIn b2 0x80 0xBF) := by
              simp only [inByte_eq, lo3_toNat, hi3_toNat, hx, u64_lit_toNat_0x80, u64_lit_toNat_0xBF]
            by_cases hc : (OpenCDR.IR.Text.byteIn b1 (if b0.toNat = 0xE0 then 0xA0 else 0x80)
                (if b0.toNat = 0xED then 0x9F else 0xBF) && OpenCDR.IR.Text.byteIn b2 0x80 0xBF) = true
            · have hc' := hc
              rw [← hiff3] at hc'
              simp only [hc', hc, ↓reduceIte]
              have hb2 := hc
              unfold OpenCDR.IR.Text.byteIn at hb2
              simp only [Bool.and_eq_true, decide_eq_true_eq] at hb2
              have hv3 : ((b0.toUInt64 - 0xE0) * 4096 + (b1.toUInt64 - 0x80) * 64 + (b2.toUInt64 - 0x80)).toNat
                  = (b0.toNat - 0xE0) * 4096 + (b1.toNat - 0x80) * 64 + (b2.toNat - 0x80) := by
                rw [val3 b0.toUInt64 b1.toUInt64 b2.toUInt64 (by rw [hx]; omega)
                  (by rw [toNat_toUInt64_byte]; omega) (by rw [toNat_toUInt64_byte]; omega)
                  (by simp only [hx, toNat_toUInt64_byte]; omega), hx, toNat_toUInt64_byte,
                  toNat_toUInt64_byte]
              exact step_map _ _ hv3 r _ (ih r hr')
            · have hc' : ((inByte b1 (if decide (b0.toUInt64 = 0xE0) then 0xA0 else 0x80)
                  (if decide (b0.toUInt64 = 0xED) then 0x9F else 0xBF) && inByte b2 0x80 0xBF)) = false := by
                rw [hiff3]; exact Bool.eq_false_iff.mpr hc
              simp only [hc', hc, Bool.false_eq_true, ↓reduceIte, and_self, Option.map_none]
      have c3n : (leW 0xE0 b0.toUInt64 && leW b0.toUInt64 0xEF) = false := by
        apply Bool.eq_false_iff.mpr
        intro h
        apply h3
        have := h
        rw [Bool.and_eq_true, leW_iff, leW_iff, hx, u64_lit_toNat_0xE0', u64_lit_toNat_0xEF] at this
        exact this
      simp only [c3n, h3, Bool.false_eq_true, ↓reduceIte]
      -- four bytes: `0xF0 ≤ x ≤ 0xF4`
      by_cases h4 : 0xF0 ≤ b0.toNat ∧ b0.toNat ≤ 0xF4
      · have c4 : (leW 0xF0 b0.toUInt64 && leW b0.toUInt64 0xF4) = true := by
          rw [Bool.and_eq_true, leW_iff, leW_iff, hx, u64_lit_toNat_0xF0', u64_lit_toNat_0xF4]
          exact ⟨h4.1, h4.2⟩
        simp only [c4, h4, ↓reduceIte]
        cases rest with
        | nil => rfl
        | cons b1 rest1 =>
          cases rest1 with
          | nil => rfl
          | cons b2 rest2 =>
            cases rest2 with
            | nil => rfl
            | cons b3 r =>
              have hr' : r.length ≤ n := by simp at hb; omega
              have hb1l := b1.toNat_lt
              have hb2l := b2.toNat_lt
              have hb3l := b3.toNat_lt
              have hlo4 : 0x80 ≤ (if b0.toNat = 0xF0 then 0x90 else 0x80) := by
                by_cases e : b0.toNat = 0xF0 <;> simp [e]
              have hiff4 : (inByte b1 (if decide (b0.toUInt64 = 0xF0) then 0x90 else 0x80)
                  (if decide (b0.toUInt64 = 0xF4) then 0x8F else 0xBF) && inByte b2 0x80 0xBF
                  && inByte b3 0x80 0xBF)
                  = (OpenCDR.IR.Text.byteIn b1 (if b0.toNat = 0xF0 then 0x90 else 0x80)
                      (if b0.toNat = 0xF4 then 0x8F else 0xBF) && OpenCDR.IR.Text.byteIn b2 0x80 0xBF
                      && OpenCDR.IR.Text.byteIn b3 0x80 0xBF) := by
                simp only [inByte_eq, lo4_toNat, hi4_toNat, hx, u64_lit_toNat_0x80, u64_lit_toNat_0xBF]
              by_cases hc : (OpenCDR.IR.Text.byteIn b1 (if b0.toNat = 0xF0 then 0x90 else 0x80)
                  (if b0.toNat = 0xF4 then 0x8F else 0xBF) && OpenCDR.IR.Text.byteIn b2 0x80 0xBF
                  && OpenCDR.IR.Text.byteIn b3 0x80 0xBF) = true
              · have hc' := hc
                rw [← hiff4] at hc'
                simp only [hc', hc, ↓reduceIte]
                have hb3 := hc
                unfold OpenCDR.IR.Text.byteIn at hb3
                simp only [Bool.and_eq_true, decide_eq_true_eq] at hb3
                have hv4 : ((b0.toUInt64 - 0xF0) * 262144 + (b1.toUInt64 - 0x80) * 4096
                    + (b2.toUInt64 - 0x80) * 64 + (b3.toUInt64 - 0x80)).toNat
                    = (b0.toNat - 0xF0) * 262144 + (b1.toNat - 0x80) * 4096 + (b2.toNat - 0x80) * 64
                      + (b3.toNat - 0x80) := by
                  rw [val4 b0.toUInt64 b1.toUInt64 b2.toUInt64 b3.toUInt64 (by rw [hx]; omega)
                    (by rw [toNat_toUInt64_byte]; omega) (by rw [toNat_toUInt64_byte]; omega)
                    (by rw [toNat_toUInt64_byte]; omega)
                    (by simp only [hx, toNat_toUInt64_byte]; omega),
                    hx, toNat_toUInt64_byte, toNat_toUInt64_byte, toNat_toUInt64_byte]
                exact step_map _ _ hv4 r _ (ih r hr')
              · have hc' : (inByte b1 (if decide (b0.toUInt64 = 0xF0) then 0x90 else 0x80)
                    (if decide (b0.toUInt64 = 0xF4) then 0x8F else 0xBF) && inByte b2 0x80 0xBF
                    && inByte b3 0x80 0xBF) = false := by
                  rw [hiff4]; exact Bool.eq_false_iff.mpr hc
                simp only [hc', hc, Bool.false_eq_true, ↓reduceIte, and_self, Option.map_none]
      · have c4n : (leW 0xF0 b0.toUInt64 && leW b0.toUInt64 0xF4) = false := by
          apply Bool.eq_false_iff.mpr
          intro h
          apply h4
          have := h
          rw [Bool.and_eq_true, leW_iff, leW_iff, hx, u64_lit_toNat_0xF0', u64_lit_toNat_0xF4] at this
          exact this
        simp only [c4n, h4, Bool.false_eq_true, ↓reduceIte, Option.map_none]

/-- **The verifier's UTF-8 decoder is the spec's.** For every byte list, `decodeUtf8` (the code points as `UInt64`,
read as naturals) equals `Text.utf8Decode`: the same code points, and `none` on the same lists. Rules out a
verifier that reads a sequence the spec refuses (an overlong form, a surrogate, a value above `U+10FFFF`), refuses one
the spec reads, or decodes a wrapped value. Relied on by `textOk_eq` (the text bridge, the first step). -/
theorem decodeUtf8_eq (bs : List UInt8) :
    (decodeUtf8 bs).map (List.map UInt64.toNat) = OpenCDR.IR.Text.utf8Decode bs :=
  decodeUtf8_eq_aux bs.length bs (Nat.le_refl _)

end OpenCDR.IR.Proofs.Sim
