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

/-- The `toNat` of a word of a natural below `2⁶⁴` is the natural. -/
theorem toNat_ofNat_lt' (x : Nat) (hx : x < 2 ^ 64) : (UInt64.ofNat x).toNat = x := by
  rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt hx]

/-- A word product below `2⁶⁴` is the product of the words (the verifier's `rowBytes`). -/
theorem ofNat_mul_word (a b : Nat) :
    UInt64.ofNat a * UInt64.ofNat b = UInt64.ofNat (a * b) := by
  apply UInt64.toNat_inj.mp
  simp only [UInt64.toNat_mul, UInt64.toNat_ofNat']
  exact (Nat.mul_mod a b _).symm

end OpenCDR.IR.Proofs.Sim
