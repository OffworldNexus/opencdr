import OpenCDR.IR.Verifier.Meta
import OpenCDR.IR.Proofs.Sim.Words
import OpenCDR.Audit

/-!
# The 64-step gcd of the verifier is complete for 32-bit rationals (#87, T1/T2 layer 1c)

`ratOk n d` (the reduced-rational test of a `Meta` value, `Verifier/Meta.lean`) runs Euclid's algorithm
for `fuel64` steps. The spec's condition is `1 ≤ n < 2³²`, `1 ≤ d < 2³²` and `gcd n d = 1`
(`Spec.lean`, `metaValueOk`). This module proves:

* `gcdFuel_spec`: with fuel `k`, the verifier's Euclid returns `gcd` when the Euclid call count fits in
  `k`, and `0` (a refusal) otherwise. Rules out a fuel that stops early and returns a wrong value.
* `lame`: Lamé's bound, `F(c+1) ≤ x` and `F(c) ≤ y` for the call count `c` of `(x, y)`, `x > y ≥ 1`.
  Rules out a pair that takes more calls than its size allows.
* `calls_bound`: for `1 ≤ x, y < 2³²` at most 47 calls are needed, so `fuel64` (64 steps) is enough.
* `ratOk_iff`: for `n, d < 2³²`, `ratOk n d` holds exactly when the spec's rational condition does.
  Rules out a reduced rational refused by the gcd (T2 completeness) and a non-reduced one accepted (T1).

The count `calls` and the Fibonacci pair `fp` are proof-side definitions. They never enter the
verifier's closure (`Audit`, `#assert_imports_exclude`).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-! ## Fibonacci numbers (a linear pair recursion, so the kernel evaluates `fib 48` quickly) -/

/-- `(F n, F (n+1))` with `F 0 = 0`, `F 1 = 1`. -/
def fp : Nat → Nat × Nat
  | 0 => (0, 1)
  | n + 1 => let p := fp n; (p.2, p.1 + p.2)

/-- Fibonacci: `fib 0 = 0`, `fib 1 = 1`, `fib (n+2) = fib n + fib (n+1)`. -/
def fib (n : Nat) : Nat := (fp n).1

theorem fib_add_two (n : Nat) : fib (n + 2) = fib n + fib (n + 1) := rfl

/-- `F n ≤ F (n+1)`: the sequence never decreases. `fib_mono` depends on it. -/
theorem fib_le_succ (n : Nat) : fib n ≤ fib (n + 1) := by
  cases n with
  | zero => decide +kernel
  | succ m =>
    show fib (m + 1) ≤ fib (m + 2)
    rw [fib_add_two m]; omega

/-- `fib` is monotone: `F m ≤ F n` for `m ≤ n`. Rules out a bound on `F(c+1)` that holds at one index
and not above it (`calls_small_of_fib` uses it at index 48). -/
theorem fib_mono {m n : Nat} (h : m ≤ n) : fib m ≤ fib n := by
  induction h with
  | refl => exact Nat.le_refl _
  | step _ ih => exact Nat.le_trans ih (fib_le_succ _)

/-- `F 48 > 2³²`: the Fibonacci number that first exceeds a 32-bit value. Kernel-evaluated. -/
theorem fib_48_gt : 2 ^ 32 < fib 48 := by decide +kernel

/-! ## The Euclid call count -/

/-- The number of calls `gcdFuel` makes on `(x, y)`, the call with a zero second argument included. -/
def calls (x y : Nat) : Nat := if h : y = 0 then 1 else 1 + calls y (x % y)
termination_by y
decreasing_by exact Nat.mod_lt x (Nat.pos_of_ne_zero h)

/-- `(x, 0)` takes one call: it returns `x`. Rules out a count that charges a zero second argument twice. -/
theorem calls_zero (x : Nat) : calls x 0 = 1 := by
  rw [calls]; simp

/-- Each nonzero second argument costs one call and recurses on `(y, x % y)`. -/
theorem calls_succ (x y : Nat) (h : y ≠ 0) : calls x y = 1 + calls y (x % y) := by
  rw [calls]; simp [h]

/-- Every pair takes at least one call. Rules out a count of zero, which would make a fuel of zero
look sufficient. -/
theorem calls_pos (x y : Nat) : 1 ≤ calls x y := by
  by_cases h : y = 0
  · simp [h, calls_zero]
  · rw [calls_succ x y h]; omega

/-- **Lamé's bound (by induction on a bound on `y`).** For `0 < y < x`, the call count `c` of `(x, y)`
satisfies `F(c+1) ≤ x` and `F(c) ≤ y`. Rules out a pair of small values that takes many calls. -/
theorem lame_aux (n : Nat) : ∀ y, y ≤ n → ∀ x, 0 < y → y < x →
    fib (calls x y + 1) ≤ x ∧ fib (calls x y) ≤ y := by
  induction n with
  | zero => intro y hy x h0 _; exfalso; omega
  | succ n ih =>
    intro y hy x h0 hxy
    have hy0 : y ≠ 0 := by omega
    have hrlt : x % y < y := Nat.mod_lt x h0
    rw [calls_succ x y hy0]
    by_cases hr0 : x % y = 0
    · rw [hr0, calls_zero]
      have f2 : fib 2 = 1 := by decide +kernel
      have f3 : fib 3 = 2 := by decide +kernel
      show fib 3 ≤ x ∧ fib 2 ≤ y
      exact ⟨by rw [f3]; omega, by rw [f2]; omega⟩
    · obtain ⟨h1, _⟩ := ih (x % y) (by omega) y (Nat.pos_of_ne_zero hr0) hrlt
      have hq : 1 ≤ x / y := Nat.div_pos (Nat.le_of_lt hxy) h0
      have hdm := Nat.div_add_mod x y
      have hmul : y * 1 ≤ y * (x / y) := Nat.mul_le_mul_left y hq
      have hr2 := (ih (x % y) (by omega) y (Nat.pos_of_ne_zero hr0) hrlt).2
      constructor
      · rw [show 1 + calls y (x % y) + 1 = calls y (x % y) + 2 by omega, fib_add_two]
        omega
      · rw [show 1 + calls y (x % y) = calls y (x % y) + 1 by omega]
        exact h1

/-- Lamé's bound for every pair with `0 < y < x`. -/
theorem lame (y x : Nat) (hy : 0 < y) (hxy : y < x) :
    fib (calls x y + 1) ≤ x ∧ fib (calls x y) ≤ y :=
  lame_aux y y (Nat.le_refl y) x hy hxy

/-- A call count `c` is at most 46 when its bound `F(c+1)` is below `2³²`. Rules out a count of 47 or
more for a 32-bit pair: `F(48) > 2³²` and `fib_mono`. -/
theorem calls_small_of_fib {c x : Nat} (h : fib (c + 1) ≤ x) (hx : x < 2 ^ 32) : c ≤ 46 := by
  by_cases hc : c ≤ 46
  · exact hc
  · have h48 : fib 48 ≤ fib (c + 1) := fib_mono (by omega)
    have := fib_48_gt
    omega

/-- **The 64-step fuel suffices.** For `1 ≤ x, y < 2³²`, Euclid's count is at most 47. Rules out a
verifier gcd that runs out of fuel on an honest 32-bit rational (a false refusal). -/
theorem calls_bound (x y : Nat) (hx : 0 < x) (hy : 0 < y) (hx32 : x < 2 ^ 32) (hy32 : y < 2 ^ 32) :
    calls x y ≤ 47 := by
  rcases Nat.lt_trichotomy x y with hxy | hxy | hxy
  · have hmod : x % y = x := Nat.mod_eq_of_lt hxy
    have hy0 : y ≠ 0 := by omega
    rw [calls_succ x y hy0, hmod]
    have h := lame x y hx hxy
    have hc := calls_small_of_fib (c := calls y x) (x := y) h.1 hy32
    omega
  · subst hxy
    have h2 : calls x x = 2 := by
      rw [calls_succ x x (by omega), Nat.mod_self, calls_zero]
    omega
  · have h := lame y x hy hxy
    have hc := calls_small_of_fib (c := calls x y) (x := x) h.1 hx32
    omega

/-! ## The verifier's Euclid and its fuel -/

/-- The number of calls a `Fuel` value allows. -/
def fuelNat : Fuel → Nat
  | .z => 0
  | .s f => fuelNat f + 1

/-- `gcdFuel` with fuel `k` returns `gcd` when the Euclid count fits in `k` and `0` (a refusal) otherwise.
Rules out a fuel that returns a wrong value: a result is either the gcd or the refusal. -/
theorem gcdFuel_spec : ∀ (f : Fuel) (x y : UInt64),
    (gcdFuel f x y).toNat =
      if calls x.toNat y.toNat ≤ fuelNat f then Nat.gcd x.toNat y.toNat else 0
  | .z, x, y => by
    have h1 := calls_pos x.toNat y.toNat
    have hn : ¬ calls x.toNat y.toNat ≤ 0 := by omega
    simp only [gcdFuel, fuelNat, hn, ↓reduceIte]
    rfl
  | .s f, x, y => by
    by_cases hy : y = 0
    · subst hy
      have h0 : (0 : UInt64).toNat = 0 := rfl
      simp [gcdFuel, fuelNat, calls_zero, h0]
    · have hy' : y.toNat ≠ 0 := fun h => hy (UInt64.toNat_inj.mp (by simpa using h))
      have key := gcdFuel_spec f y (x % y)
      rw [UInt64.toNat_mod] at key
      have hgcd : Nat.gcd x.toNat y.toNat = Nat.gcd y.toNat (x.toNat % y.toNat) := by
        rw [Nat.gcd_comm, Nat.gcd_rec, Nat.gcd_comm]
      rw [show gcdFuel (.s f) x y = gcdFuel f y (x % y) from by simp [gcdFuel, hy], key,
        calls_succ x.toNat y.toNat hy', hgcd]
      by_cases hc : calls y.toNat (x.toNat % y.toNat) ≤ fuelNat f
      · have h2 : 1 + calls y.toNat (x.toNat % y.toNat) ≤ fuelNat (.s f) := by
          simp only [fuelNat]; omega
        simp only [hc, h2, ↓reduceIte]
      · have h2 : ¬ (1 + calls y.toNat (x.toNat % y.toNat) ≤ fuelNat (.s f)) := by
          simp only [fuelNat]; omega
        simp only [hc, h2, ↓reduceIte]

/-- `fuel64` is 64 steps. -/
theorem fuelNat_fuel64 : fuelNat fuel64 = 64 := by decide +kernel

/-- **`gcdFuel` with `fuel64` is the gcd for 32-bit inputs.** Rules out a 32-bit pair whose gcd the
verifier cannot compute (T2 completeness of the rational check). -/
theorem gcdFuel_fuel64 (x y : UInt64) (hx : 0 < x.toNat) (hy : 0 < y.toNat)
    (hx32 : x.toNat < 2 ^ 32) (hy32 : y.toNat < 2 ^ 32) :
    (gcdFuel fuel64 x y).toNat = Nat.gcd x.toNat y.toNat := by
  have hc := calls_bound x.toNat y.toNat hx hy hx32 hy32
  rw [gcdFuel_spec, fuelNat_fuel64]
  simp only [show calls x.toNat y.toNat ≤ 64 by omega, ↓reduceIte]

/-- **The reduced-rational test is the spec's condition.** For `n, d < 2³²`, `ratOk n d` holds exactly
when `1 ≤ n`, `1 ≤ d` and `gcd n d = 1`: the spec's rational condition (`metaValueOk`, the `rational`
kind). Rules out a non-reduced rational accepted, and a reduced one refused. -/
theorem ratOk_iff (n d : UInt64) (hn : n.toNat < 2 ^ 32) (hd : d.toNat < 2 ^ 32) :
    ratOk n d = true ↔ (1 ≤ n.toNat ∧ 1 ≤ d.toNat ∧ Nat.gcd n.toNat d.toNat = 1) := by
  have one : (1 : UInt64).toNat = 1 := rfl
  unfold ratOk
  simp only [Bool.and_eq_true, decide_eq_true_eq, leW_iff, one]
  constructor
  · rintro ⟨⟨h1, h2⟩, h3⟩
    have hp1 : 0 < n.toNat := by omega
    have hp2 : 0 < d.toNat := by omega
    have hg := gcdFuel_fuel64 n d hp1 hp2 hn hd
    have h3' : (gcdFuel fuel64 n d).toNat = 1 := by
      rw [h3]; rfl
    rw [hg] at h3'
    exact ⟨h1, h2, h3'⟩
  · rintro ⟨h1, h2, h3⟩
    have hp1 : 0 < n.toNat := by omega
    have hp2 : 0 < d.toNat := by omega
    refine ⟨⟨h1, h2⟩, ?_⟩
    apply UInt64.toNat_inj.mp
    rw [gcdFuel_fuel64 n d hp1 hp2 hn hd, h3]
    rfl

end OpenCDR.IR.Proofs.Sim
