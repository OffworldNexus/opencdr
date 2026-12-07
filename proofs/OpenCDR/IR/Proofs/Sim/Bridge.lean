import OpenCDR.IR.Proofs.Sim.Words
import OpenCDR.IR.Verifier.Machine

/-!
# Bridges between the verifier's words and the spec's naturals (#87, T1/T2 layer 2)

The step proofs compare the verifier's `UInt64` words with the spec's `Nat` fields and unfold the `Option` plumbing
of the step's `do` blocks. This module holds those lemmas, once, for the header lemmas and any later step. Each is
stated for a natural below `2⁶⁴` (or for a field below its width), so none can wrap.

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-! ## The `Option` plumbing of the step -/

/-- `some x` followed by a continuation is the continuation at `x`. Rules out a read that the bind drops. -/
theorem some_bind_eq {α β : Type} (x : α) (k : α → Option β) : (some x >>= k) = k x := rfl

/-- `pure x` is `some x` in `Option`. -/
theorem pure_some_eq {α : Type} (x : α) : (pure x : Option α) = some x := rfl

/-- A guard, then a continuation, is `some x` iff the guard holds and the continuation is `some x`. Rules out a
guard that is refused yet still yields a state: a refusal is `none` (`need` is `if b then some () else none`). -/
theorem need_bind_some_iff {β : Type} (b : Bool) (k : Option β) (x : β) :
    (need b >>= fun _ : Unit => k) = some x ↔ b = true ∧ k = some x := by
  cases b <;> simp [need]

/-! ## Field widths -/

/-- A natural below `2³²` is below `2⁶⁴`. -/
theorem lt64_of32 {x : Nat} (h : x < 2 ^ 32) : x < 2 ^ 64 := Nat.lt_trans h (by decide)

/-- A four-byte field is below `2³²`. Rules out a decoded word wider than its wire field. -/
theorem field4_lt' (b : List UInt8) (i : Nat) : OpenCDR.IR.field b i 4 < 2 ^ 32 :=
  lt_of_lt_of_eq (field_lt b i 4) (by decide)

/-- A two-byte field is below `2¹⁶`. -/
theorem field2_lt' (b : List UInt8) (i : Nat) : OpenCDR.IR.field b i 2 < 2 ^ 16 :=
  lt_of_lt_of_eq (field_lt b i 2) (by decide)

/-! ## Word literals (the one home of each) -/

theorem u64_zero_toNat : (0 : UInt64).toNat = 0 := rfl
theorem u64_one_toNat : (1 : UInt64).toNat = 1 := rfl
theorem u64_four_toNat : (4 : UInt64).toNat = 4 := rfl
theorem u64_fourteen_toNat : (14 : UInt64).toNat = 14 := rfl
theorem u64_maxLoop_toNat : maxLoop.toNat = MAX_LOOP := rfl

/-! ## Words against naturals -/

/-- A word of a natural below `2⁶⁴` equals a word iff the naturals agree. Rules out a comparison of a read word
with a parameter at a wrapped value. -/
theorem ofNat_eq_iff' (x : Nat) (y : UInt64) (hx : x < 2 ^ 64) : UInt64.ofNat x = y ↔ x = y.toNat := by
  constructor
  · rintro rfl
    rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt hx]
  · intro h
    apply UInt64.toNat_inj.mp
    rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt hx]
    exact h

/-- `leW` of a parameter on the left and a read word on the right, as the naturals' order. -/
theorem leW_ofNat_r (y : UInt64) (x : Nat) (hx : x < 2 ^ 64) : leW y (UInt64.ofNat x) = true ↔ y.toNat ≤ x := by
  rw [leW_iff, UInt64.toNat_ofNat', Nat.mod_eq_of_lt hx]

/-- `leW` of a read word on the left and a parameter on the right, as the naturals' order. -/
theorem leW_ofNat_l (x : Nat) (y : UInt64) (hx : x < 2 ^ 64) : leW (UInt64.ofNat x) y = true ↔ x ≤ y.toNat := by
  rw [leW_iff, UInt64.toNat_ofNat', Nat.mod_eq_of_lt hx]

/-- A word product below `2⁶⁴` is the product of the words (the verifier's `rowBytes`). -/
theorem ofNat_mul_word (a b : Nat) :
    UInt64.ofNat a * UInt64.ofNat b = UInt64.ofNat (a * b) := by
  apply UInt64.toNat_inj.mp
  simp only [UInt64.toNat_mul, UInt64.toNat_ofNat']
  exact (Nat.mul_mod a b _).symm


/-! ## Word tests as tests on the values -/

/-- Word equality is equality of values. Rules out an equality test (`decide (x = y)`, the verifier's only form) read
as anything but the values' equality. -/
theorem decide_eq_toNat (c w : UInt64) : decide (c = w) = (c.toNat == w.toNat) := by
  by_cases h : c = w
  · subst h; simp
  · have : c.toNat ≠ w.toNat := fun e => h (UInt64.toNat_inj.mp e)
    simp [h, this]

/-- `leW` is `≤` on the values, as a `Bool` (the `Bool` form of `leW_iff`). -/
theorem leW_eq (a b : UInt64) : leW a b = decide (a.toNat ≤ b.toNat) := by
  rw [Bool.eq_iff_iff, leW_iff, decide_eq_true_eq]

/-- `ltW` is `<` on the values, as a `Bool` (the `Bool` form of `ltW_iff`). -/
theorem ltW_eq (a b : UInt64) : ltW a b = decide (a.toNat < b.toNat) := by
  rw [Bool.eq_iff_iff, ltW_iff, decide_eq_true_eq]

/-- A length test on the word of a frame length (at most `4096`) is the test on the length. -/
theorem lenW (n : Nat) (w : UInt64) (hn : n ≤ 4096) : decide (UInt64.ofNat n = w) = (n == w.toNat) := by
  rw [decide_eq_toNat, toNat_ofNat_lt' n (by omega)]

/-- A field of at most four bytes, as a word, reads back as itself. -/
theorem ofNat_field (vb : List UInt8) (o w : Nat) (hw : w ≤ 4) :
    (UInt64.ofNat (OpenCDR.IR.field vb o w)).toNat = OpenCDR.IR.field vb o w :=
  toNat_ofNat_lt' _ (Nat.lt_of_lt_of_le (field_lt vb o w) (Nat.le_trans (Nat.pow_le_pow_right (by decide) hw)
    (by decide)))

/-- `need b` succeeds exactly when `b` holds (the guard alone; `need_bind_some_iff` is the guard and its
continuation). -/
theorem need_some_iff (b : Bool) : need b = some () ↔ b = true := by
  cases b <;> simp [need]

/-! ## Shifts and masks of words -/

/-- A left shift by `k < 64` that does not overflow is a product by `2ᵏ`. -/
theorem shl_toNat (b s : UInt64) (k : Nat) (hs : s.toNat = k) (hk : k < 64) (hb : b.toNat * 2 ^ k < 2 ^ 64) :
    (b <<< s).toNat = b.toNat * 2 ^ k := by
  rw [UInt64.toNat_shiftLeft, hs, Nat.mod_eq_of_lt hk, Nat.shiftLeft_eq, Nat.mod_eq_of_lt hb]

/-- A mask `2ᵏ − 1` keeps the low `k` bits, and a right shift by `k < 64` divides by `2ᵏ`. -/
theorem low_eq (x : UInt64) (k : Nat) (c : UInt64) (hc : c.toNat = 2 ^ k - 1) :
    (x &&& c).toNat = x.toNat % 2 ^ k := by
  rw [UInt64.toNat_and, hc, Nat.and_two_pow_sub_one_eq_mod]

theorem shr_toNat (x s : UInt64) (k : Nat) (hs : s.toNat = k) (hk : k < 64) : (x >>> s).toNat = x.toNat / 2 ^ k := by
  rw [UInt64.toNat_shiftRight, hs, Nat.mod_eq_of_lt hk, Nat.shiftRight_eq_div_pow]

end OpenCDR.IR.Proofs.Sim
