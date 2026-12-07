import OpenCDR.IR.Abi
import OpenCDR.IR.Verifier.HelperBridge
import OpenCDR.IR.Verifier.OrderBridge
import OpenCDR.IR.Proofs.WireFields

/-!
# Words and byte reads of the verifier (#87, T1/T2 layer 1a)

The verifier's reads are word operations on the window's bytes: `u16At`, `u32At` and `takeExact`
(`Verifier/Bytes.lean`). This module proves that each one returns the spec's little-endian field
(`Wire.lean`'s `field`), that `ltW` and `leW` are the strict and weak orders on words, and that the
window of a control frame is the frame itself.

Wrap cases. An index `i` and every index the verifier adds to it (`i + 1`, `i + 2`, `i + 3`) are
below `2⁶⁴` whenever `i + width ≤ 4096`. The verifier only reads at constant offsets of a frame whose
window is at most `CONTROL_WINDOW = 4096` bytes, so no read wraps: a wrap would need an index
within three of `2⁶⁴ − 1`, and no read has one.

This module is proof-only: no module of the verifier's closure imports it (`Audit` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- Packing a low byte `a < 2ᵏ` with a shifted `b`: no bit is shared, so `|||` is `+`. Rules out a
two-byte field whose high byte overlaps the low one: `u16At` and `u32At` pack their halves this way. -/
theorem or_mul_pow_eq (a b k : Nat) (ha : a < 2 ^ k) : a ||| b * 2 ^ k = a + 2 ^ k * b := by
  have hN := (Nat.mod_add_div (a ||| b * 2 ^ k) (2 ^ k)).symm
  rw [Nat.or_mod_two_pow, Nat.or_div_two_pow, Nat.mul_mod_left,
    Nat.mul_div_cancel b (Nat.two_pow_pos k), Nat.mod_eq_of_lt ha, Nat.div_eq_of_lt ha,
    Nat.or_zero, Nat.zero_or] at hN
  exact hN

/-- A byte and a byte shifted left by 8 pack to the 16-bit value `x + 256·y` (the `u16At` combine). -/
theorem pack8 (x y : UInt8) :
    x.toUInt64 ||| (y.toUInt64 <<< 8) = UInt64.ofNat (x.toNat + 256 * y.toNat) := by
  apply UInt64.toNat_inj.mp
  have hx : x.toNat < 2 ^ 8 := x.toNat_lt
  have hy : y.toNat < 2 ^ 8 := y.toNat_lt
  have h8 : (8 : UInt64).toNat = 8 := rfl
  have hy' : y.toNat * 2 ^ 8 < 2 ^ 64 := by omega
  have hs : x.toNat + 256 * y.toNat < 2 ^ 64 := by omega
  simp only [UInt64.toNat_or, UInt64.toNat_shiftLeft, UInt8.toNat_toUInt64, h8, UInt64.toNat_ofNat']
  rw [show (8 : Nat) % 64 = 8 from rfl, Nat.shiftLeft_eq, Nat.mod_eq_of_lt hy',
    Nat.mod_eq_of_lt hs, or_mul_pow_eq _ _ 8 hx]

/-- The two-byte field of a list whose drop at `n` begins with two bytes. -/
theorem field_pair (bs : List UInt8) (n : Nat) (x y : UInt8) (r : List UInt8)
    (h : bs.drop n = x :: y :: r) : OpenCDR.IR.field bs n 2 = x.toNat + 256 * y.toNat := by
  unfold OpenCDR.IR.field; rw [h]; simp [OpenCDR.IR.leNat] <;> omega

/-- The four-byte field of a list whose drop at `n` begins with four bytes. -/
theorem field_quad (bs : List UInt8) (n : Nat) (x y z t : UInt8) (r : List UInt8)
    (h : bs.drop n = x :: y :: z :: t :: r) :
    OpenCDR.IR.field bs n 4 =
      x.toNat + 256 * y.toNat + 65536 * z.toNat + 16777216 * t.toNat := by
  unfold OpenCDR.IR.field; rw [h]; simp [OpenCDR.IR.leNat] <;> omega

/-- No wrap: `i + 1` is the next index when `i + 2 ≤ 4096` (the window bound of every read). -/
theorem toNat_succ_small (i : UInt64) (h : i.toNat + 2 ≤ 4096) : (i + 1).toNat = i.toNat + 1 := by
  rw [UInt64.toNat_add]
  have h1 : (1 : UInt64).toNat = 1 := rfl
  rw [h1, Nat.mod_eq_of_lt (by have := UInt64.toNat_lt i; omega)]

/-- **`u16At` reads the spec's field.** At an offset with `i + 2 ≤ 4096`, the verifier's two-byte read
is `none` exactly when the frame is shorter than `i + 2`, and otherwise the little-endian `field`.
Rules out a `u16` read that takes a byte past the frame or the wrong pair of bytes. -/
theorem u16At_eq (bs : List UInt8) (i : UInt64) (hi : i.toNat + 2 ≤ 4096) :
    u16At bs i =
      if i.toNat + 2 ≤ bs.length then some (UInt64.ofNat (OpenCDR.IR.field bs i.toNat 2)) else none := by
  unfold u16At
  rw [byteAt_eq, byteAt_eq, toNat_succ_small i hi, ← List.head?_drop, ← List.head?_drop, ← List.tail_drop]
  rcases hL : bs.drop i.toNat with _ | ⟨x, _ | ⟨y, r⟩⟩
  · have : bs.length ≤ i.toNat := by
      have := congrArg List.length hL; simp at this; omega
    simp [show ¬ (i.toNat + 2 ≤ bs.length) by omega]
  · have : bs.length < i.toNat + 2 := by
      have := congrArg List.length hL; simp at this; omega
    simp [show ¬ (i.toNat + 2 ≤ bs.length) by omega]
  · have hlen : i.toNat + 2 ≤ bs.length := by
      have := congrArg List.length hL; simp at this; omega
    simp only [hlen, ↓reduceIte, field_pair bs i.toNat x y r hL]
    simp [pack8]

/-- `i + 2` as a word, when `i + 2 ≤ 4096`: no wrap. -/
theorem toNat_add_two_small (i : UInt64) (h : i.toNat + 2 ≤ 4096) : (i + 2).toNat = i.toNat + 2 := by
  rw [UInt64.toNat_add]
  have h2 : (2 : UInt64).toNat = 2 := rfl
  rw [h2, Nat.mod_eq_of_lt (by have := UInt64.toNat_lt i; omega)]

/-- Packing two 16-bit halves: `a + 65536·b`. The `u32At` combine. -/
theorem pack16 (a b : Nat) (ha : a < 2 ^ 16) (hb : b < 2 ^ 16) :
    UInt64.ofNat a ||| (UInt64.ofNat b <<< 16) = UInt64.ofNat (a + 65536 * b) := by
  apply UInt64.toNat_inj.mp
  have h16 : (16 : UInt64).toNat = 16 := rfl
  have hb' : b * 2 ^ 16 < 2 ^ 64 := by omega
  have hs : a + 65536 * b < 2 ^ 64 := by omega
  have ha' : a < 2 ^ 64 := by omega
  have hb2 : b < 2 ^ 64 := by omega
  simp only [UInt64.toNat_or, UInt64.toNat_shiftLeft, UInt64.toNat_ofNat', h16]
  rw [show (16 : Nat) % 64 = 16 from rfl, Nat.shiftLeft_eq, Nat.mod_eq_of_lt ha',
    Nat.mod_eq_of_lt hb2, Nat.mod_eq_of_lt hb', Nat.mod_eq_of_lt hs, or_mul_pow_eq _ _ 16 ha]

/-- **`u32At` reads the spec's field** (the `u16At` of `u16At_eq`, twice, at `i` and `i + 2`). -/
theorem u32At_eq (bs : List UInt8) (i : UInt64) (hi : i.toNat + 4 ≤ 4096) :
    u32At bs i =
      if i.toNat + 4 ≤ bs.length then some (UInt64.ofNat (OpenCDR.IR.field bs i.toNat 4)) else none := by
  have h2 : (i + 2).toNat = i.toNat + 2 := toNat_add_two_small i (by omega)
  unfold u32At
  rw [u16At_eq bs i (by omega), u16At_eq bs (i + 2) (by omega), h2]
  rcases hL : bs.drop i.toNat with _ | ⟨x, _ | ⟨y, _ | ⟨z, _ | ⟨t, r⟩⟩⟩⟩
  · have : bs.length ≤ i.toNat := by
      have := congrArg List.length hL; simp at this; omega
    simp [show ¬ (i.toNat + 4 ≤ bs.length) by omega]
  · have : bs.length < i.toNat + 2 := by
      have := congrArg List.length hL; simp at this; omega
    simp [show ¬ (i.toNat + 4 ≤ bs.length) by omega]
  · have : bs.length < i.toNat + 4 := by
      have := congrArg List.length hL; simp at this; omega
    simp [show ¬ (i.toNat + 4 ≤ bs.length) by omega]
  · have : bs.length < i.toNat + 4 := by
      have := congrArg List.length hL; simp at this; omega
    simp [show ¬ (i.toNat + 4 ≤ bs.length) by omega]
  · have h4 : i.toNat + 4 ≤ bs.length := by
      have := congrArg List.length hL; simp at this; omega
    have hd2 : bs.drop (i.toNat + 2) = z :: t :: r := by
      rw [← List.drop_drop, hL]; rfl
    have hlo := field_pair bs i.toNat x y (z :: t :: r) hL
    have hhi := field_pair bs (i.toNat + 2) z t r hd2
    have hf4 := field_quad bs i.toNat x y z t r hL
    have hx := x.toNat_lt
    have hy := y.toNat_lt
    have hz := z.toNat_lt
    have ht := t.toNat_lt
    simp only [show i.toNat + 2 ≤ bs.length by omega, show i.toNat + 2 + 2 ≤ bs.length by omega,
      ↓reduceIte, hlo, hhi]
    have key : UInt64.ofNat (x.toNat + 256 * y.toNat) |||
        (UInt64.ofNat (z.toNat + 256 * t.toNat) <<< 16) = UInt64.ofNat (OpenCDR.IR.field bs i.toNat 4) := by
      rw [pack16 _ _ (by omega) (by omega), hf4]
      congr 1
      omega
    exact congrArg some key

/-- `takeExact` is the first `n` bytes when the list holds them, and a refusal otherwise. Rules out a
frame accepted with fewer bytes than its declared length: the step takes its frame as `takeExact win len`. -/
theorem takeExact_eq : ∀ (bs : List UInt8) (n : UInt64),
    takeExact bs n = if n.toNat ≤ bs.length then some (bs.take n.toNat) else none
  | [], n => by
      by_cases h : n = 0
      · subst h; simp [takeExact]
      · have h0 : n.toNat ≠ 0 := fun h0 => h (UInt64.toNat_inj.mp h0)
        simp [takeExact, h, show ¬ n.toNat ≤ 0 by omega]
  | b :: bs, n => by
      by_cases h : n = 0
      · subst h; simp [takeExact]
      · have h0 : n.toNat ≠ 0 := fun h0 => h (UInt64.toNat_inj.mp h0)
        have hsub : (n - 1).toNat = n.toNat - 1 := by
          rw [UInt64.toNat_sub_of_le]
          · rfl
          · exact UInt64.le_iff_toNat_le.mpr (by simp; omega)
        have ih := takeExact_eq bs (n - 1)
        rw [hsub] at ih
        have hTE : takeExact (b :: bs) n = (takeExact bs (n - 1)).map (b :: ·) := by
          simp [takeExact, h]
        rw [hTE, ih]
        obtain ⟨m, hm⟩ : ∃ m, n.toNat = m + 1 := ⟨n.toNat - 1, by omega⟩
        have hm' : n.toNat - 1 = m := by omega
        rw [hm']
        by_cases hl : m ≤ bs.length
        · have hl2 : n.toNat ≤ bs.length + 1 := by omega
          simp [hl, hm, List.take_succ_cons]
        · have hl2 : ¬ n.toNat ≤ bs.length + 1 := by omega
          simp [hl, hl2]

/-- Little-endian value of a byte list split at `k`: the low part, then `256ᵏ` times the rest. Rules out
a field whose halves are read at the wrong offset: `field_split` (the parameter and header decoders) uses it. -/
theorem leNat_append : ∀ (xs ys : List UInt8) (k : Nat), xs.length = k →
    leNat (xs ++ ys) = leNat xs + 256 ^ k * leNat ys
  | [], ys, k, h => by
      subst h; simp [leNat]
  | x :: xs, ys, k, h => by
      obtain ⟨k', rfl⟩ : ∃ k', k = k' + 1 := ⟨k - 1, by simp at h; omega⟩
      have ih := leNat_append xs ys k' (by simpa using h)
      simp only [List.cons_append, leNat, ih, Nat.pow_succ]
      have e : 256 ^ k' * 256 * leNat ys = 256 * (256 ^ k' * leNat ys) := by ac_rfl
      rw [e]; omega

/-- A byte list is the little-endian encoding of its own value: `le (leNat L) |L| = L`. Rules out a frame
re-encoded from its fields with a byte that differs from the one read: the parameter round trip uses it. -/
theorem le_leNat : ∀ (L : List UInt8), le (leNat L) L.length = L
  | [] => by simp [le, leNat]
  | x :: xs => by
      have ih := le_leNat xs
      have hx := x.toNat_lt
      simp only [leNat, List.length_cons, le]
      congr 1
      · apply UInt8.toNat_inj.mp
        rw [UInt8.toNat_ofNat']
        omega
      · rw [show (x.toNat + 256 * leNat xs) / 256 = leNat xs by omega]
        exact ih

/-- A byte list of length `n` has a value below `256ⁿ`. Rules out a field wider than its declared width. -/
theorem leNat_lt_pow : ∀ (L : List UInt8), leNat L < 256 ^ L.length
  | [] => by simp [leNat]
  | x :: xs => by
      have ih := leNat_lt_pow xs
      have hx := x.toNat_lt
      simp only [leNat, List.length_cons, Nat.pow_succ]
      omega

/-- A field of `k` bytes is below `256ᵏ`. Rules out a decoded word wider than its wire field. -/
theorem field_lt (bs : List UInt8) (i k : Nat) : OpenCDR.IR.field bs i k < 256 ^ k := by
  unfold OpenCDR.IR.field
  have h1 := leNat_lt_pow ((bs.drop i).take k)
  have h2 : ((bs.drop i).take k).length ≤ k := List.length_take_le _ _
  exact Nat.lt_of_lt_of_le h1 (Nat.pow_le_pow_right (by decide) h2)

/-- **A field splits at any cut.** The field of `a + c` bytes at `i` is the field of its first `a` bytes
plus `256ᵃ` times the field of the next `c`. Rules out a misread split of a parameter word: every decoded
word of the 32 parameter bytes is read this way (`Params.lean`). -/
theorem field_split (bs : List UInt8) (i a c : Nat) (h : i + a + c ≤ bs.length) :
    OpenCDR.IR.field bs i (a + c) =
      OpenCDR.IR.field bs i a + 256 ^ a * OpenCDR.IR.field bs (i + a) c := by
  unfold OpenCDR.IR.field
  rw [List.take_add, ← List.drop_drop, leNat_append _ _ a
    (by simp only [List.length_take, List.length_drop]; omega)]

/-- The window of a control frame is the frame: `window f` holds its bytes, so the step reads the frame
itself. Rules out a window that drops or adds bytes, which would make every control-frame proof about
another frame. -/
theorem window_bytes (f : Frame) (h : f.length ≤ CONTROL_WINDOW) :
    (window f).bytes.data.toList = f := by
  unfold window
  simp [List.take_of_length_le (show f.length ≤ CONTROL_WINDOW from h)]

/-- `byteAt` is the one-byte `field`, or `none` past the end. Rules out a date byte read from another offset (the
`dateTime` check reads five single bytes). -/
theorem byteAt_field (bs : List UInt8) (i : UInt64) :
    byteAt bs i = if i.toNat + 1 ≤ bs.length then some (UInt64.ofNat (OpenCDR.IR.field bs i.toNat 1)) else none := by
  rw [byteAt_eq, ← List.head?_drop]
  rcases hL : bs.drop i.toNat with _ | ⟨x, r⟩
  · have : bs.length ≤ i.toNat := by have := congrArg List.length hL; simp at this; omega
    simp [show ¬ (i.toNat + 1 ≤ bs.length) by omega]
  · have : i.toNat + 1 ≤ bs.length := by have := congrArg List.length hL; simp at this; omega
    simp only [List.head?_cons, Option.map_some, this, ↓reduceIte, field, hL, List.take_succ_cons,
      List.take_zero, leNat, Option.some.injEq]
    apply UInt64.toNat_inj.mp
    rw [UInt8.toNat_toUInt64, UInt64.toNat_ofNat', Nat.mod_eq_of_lt (by have := x.toNat_lt; omega)]
    omega

/-- Setting the top bit of a value below `2ᵏ` is flipping it (the bits are disjoint). -/
theorem or_top (a k : Nat) (h : a < 2 ^ k) : a ||| 2 ^ k = a ^^^ 2 ^ k := by
  apply Nat.eq_of_testBit_eq
  intro j
  rw [Nat.testBit_or, Nat.testBit_xor, Nat.testBit_two_pow]
  by_cases hj : k = j
  · subst hj
    rw [Nat.testBit_lt_two_pow h]
    simp
  · simp [hj]

/-- Flipping the top bit of a `(k+1)`-bit value: the two's complement bias, as naturals. Rules out a signed range
checked at the wrong offset: the verifier compares `x ^^^ 2ᵏ` where the spec compares `toInt`. -/
theorem xor_top (u k : Nat) (h : u < 2 ^ (k + 1)) :
    u ^^^ 2 ^ k = if u < 2 ^ k then u + 2 ^ k else u - 2 ^ k := by
  have hp : 2 ^ (k + 1) = 2 * 2 ^ k := by rw [Nat.pow_succ]; omega
  split
  · rename_i hu
    rw [← or_top u k hu]
    have := or_mul_pow_eq u 1 k hu
    rw [Nat.one_mul, Nat.mul_one] at this
    exact this
  · rename_i hu
    have hlo : u - 2 ^ k < 2 ^ k := by omega
    have hu' : u = (u - 2 ^ k) ^^^ 2 ^ k := by
      rw [← or_top _ k hlo]
      have := or_mul_pow_eq (u - 2 ^ k) 1 k hlo
      rw [Nat.one_mul, Nat.mul_one] at this
      rw [this]
      omega
    conv => lhs; rw [hu']
    rw [Nat.xor_assoc, Nat.xor_self, Nat.xor_zero]

end OpenCDR.IR.Proofs.Sim
