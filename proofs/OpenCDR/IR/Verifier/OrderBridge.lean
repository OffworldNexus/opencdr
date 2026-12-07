import OpenCDR.IR.Verifier.Lookups

/-!
# The order of the words, and the in-order lemma of `fill` (#245, #178)

Two facts every tree bridge uses, proved once:

1. `ltW` and `leW` are the order on `Nat` (a bit-level identity, proved from `Nat.testBit`);
2. the in-order sequence of a tree built by `fill` (or `build`) is the list of its rows, mapped through the
   projection, followed by the rows left over (none for `Tables.v1`, `TreeBridge.lean` proves it).

No `native_decide`, no `sorry`, no `Array`.
-/

namespace OpenCDR.IR.Verifier

/-! ## 1. `ltW` and `leW` are the order on `Nat` -/

theorem p63 : (2 : Nat) ^ 63 = 9223372036854775808 := by decide

theorem p64 : (2 : Nat) ^ 64 = 18446744073709551616 := by decide

/-- The `toNat` of a word of a natural below `2⁶⁴` is the natural. The one home of this bridge: the tree bridges and
the `Sim` modules of T1 and T2 use it. -/
theorem toNat_ofNat_lt' (x : Nat) (hx : x < 2 ^ 64) : (UInt64.ofNat x).toNat = x := by
  rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt hx]

theorem testBit63_iff (n : Nat) (h : n < 18446744073709551616) :
    n.testBit 63 = true ↔ 9223372036854775808 ≤ n := by
  rw [Nat.testBit_eq_decide_div_mod_eq, decide_eq_true_eq]
  omega

theorem testBit63_eq (n : Nat) (h : n < 18446744073709551616) :
    n.testBit 63 = decide (9223372036854775808 ≤ n) := by
  rw [Bool.eq_iff_iff, testBit63_iff n h, decide_eq_true_eq]

theorem top_key (n : Nat) (h : n < 18446744073709551616) :
    n / 9223372036854775808 = 1 ↔ n.testBit 63 = true := by
  rw [Nat.testBit_eq_decide_div_mod_eq, decide_eq_true_eq]
  omega

/-- The borrow of `x - y` at bit 63, as Nat arithmetic: the expression of `ltW` is `x < y`. -/
theorem nat_borrow (x y : Nat) (hx : x < 18446744073709551616) (hy : y < 18446744073709551616) :
    ((((x ^^^ 18446744073709551615) &&& y) ||| (((x ^^^ y) ^^^ 18446744073709551615) &&&
      ((18446744073709551616 - y + x) % 18446744073709551616))) / 9223372036854775808 = 1)
      ↔ x < y := by
  have hM63 : (18446744073709551615 : Nat).testBit 63 = true := by decide
  have hd : (18446744073709551616 - y + x) % 18446744073709551616 < 18446744073709551616 :=
    Nat.mod_lt _ (by decide)
  have hE : ((x ^^^ 18446744073709551615) &&& y) < 18446744073709551616 :=
    Nat.lt_of_le_of_lt Nat.and_le_right hy
  have hF : (((x ^^^ y) ^^^ 18446744073709551615) &&&
      ((18446744073709551616 - y + x) % 18446744073709551616)) < 18446744073709551616 :=
    Nat.lt_of_le_of_lt Nat.and_le_right hd
  have hT : (((x ^^^ 18446744073709551615) &&& y) ||| (((x ^^^ y) ^^^ 18446744073709551615) &&&
      ((18446744073709551616 - y + x) % 18446744073709551616))) < 18446744073709551616 := by
    have := Nat.or_lt_two_pow (n := 64) (by rw [p64]; exact hE) (by rw [p64]; exact hF)
    rw [p64] at this
    exact this
  rw [top_key _ hT, Nat.testBit_or, Nat.testBit_and, Nat.testBit_and, Nat.testBit_xor,
    Nat.testBit_xor, Nat.testBit_xor, hM63, testBit63_eq x hx, testBit63_eq y hy,
    testBit63_eq _ hd]
  by_cases h1 : 9223372036854775808 ≤ x <;> by_cases h2 : 9223372036854775808 ≤ y <;>
    by_cases h3 : 9223372036854775808 ≤ (18446744073709551616 - y + x) % 18446744073709551616 <;>
    simp [h1, h2, h3] <;> omega

theorem ltW_iff (a b : UInt64) : ltW a b = true ↔ a.toNat < b.toNat := by
  have hx : a.toNat < 18446744073709551616 := a.toNat_lt_size
  have hy : b.toNat < 18446744073709551616 := b.toNat_lt_size
  have hM : (0xFFFFFFFFFFFFFFFF : UInt64).toNat = 18446744073709551615 := by decide
  have h63 : (63 : UInt64).toNat % 64 = 63 := by decide
  have h1 : (1 : UInt64).toNat = 1 := by decide
  unfold ltW
  simp only [decide_eq_true_eq]
  rw [← UInt64.toNat_inj, UInt64.toNat_shiftRight, h63, h1]
  simp only [UInt64.toNat_or, UInt64.toNat_and, UInt64.toNat_xor, UInt64.toNat_sub, hM, p64]
  rw [Nat.shiftRight_eq_div_pow, p63]
  exact nat_borrow a.toNat b.toNat hx hy

theorem leW_iff (a b : UInt64) : leW a b = true ↔ a.toNat ≤ b.toNat := by
  unfold leW
  by_cases hl : b.toNat < a.toNat
  · have h : ltW b a = true := (ltW_iff b a).mpr hl
    simp [h] <;> omega
  · have h : ltW b a = false := by
      cases hc : ltW b a
      · rfl
      · exact absurd ((ltW_iff b a).mp hc) hl
    simp [h] <;> omega

theorem ltW_of_lt {a b : UInt64} (h : a.toNat < b.toNat) : ltW a b = true :=
  (ltW_iff a b).mpr h

theorem ltW_of_le {a b : UInt64} (h : b.toNat ≤ a.toNat) : ltW a b = false := by
  cases hc : ltW a b
  · rfl
  · have := (ltW_iff a b).mp hc
    omega

theorem leW_of_le {a b : UInt64} (h : a.toNat ≤ b.toNat) : leW a b = true :=
  (leW_iff a b).mpr h

theorem leW_of_lt {a b : UInt64} (h : b.toNat < a.toNat) : leW a b = false := by
  cases hc : leW a b
  · rfl
  · have := (leW_iff a b).mp hc
    omega


/-! ## 2. The in-order sequence of a tree built by `fill` -/

/-- The in-order sequence of a tree: its ranges and their words, sorted by `lo`. -/
def RangeTree.entries : RangeTree → List (UInt64 × UInt64 × UInt64)
  | .leaf => []
  | .node lo hi v l r => l.entries ++ (lo, hi, v) :: r.entries

theorem chain_entries {α : Type} (proj : α → UInt64 × UInt64 × UInt64) :
    ∀ (xs : List α), (chain proj xs).entries = xs.map proj
  | [] => rfl
  | x :: xs => by
    have ih := chain_entries proj xs
    rcases hp : proj x with ⟨lo, hi, v⟩
    simp [chain, hp, RangeTree.entries, ih]

/-- `fill` keeps the order: the tree's rows, then the rows it did not place, are the rows of the list. -/
theorem fill_entries {α : Type} (proj : α → UInt64 × UInt64 × UInt64) :
    ∀ (d : TreeDepth) (xs : List α),
      (fill proj d xs).1.entries ++ ((fill proj d xs).2.map proj) = xs.map proj
  | .z, xs => by simp [fill, RangeTree.entries]
  | .s d, xs => by
    have hl := fill_entries proj d xs
    rcases hL : fill proj d xs with ⟨left, rest⟩
    rw [hL] at hl
    cases rest with
    | nil => simpa [fill, hL] using hl
    | cons x more =>
      have hr := fill_entries proj d more
      rcases hR : fill proj d more with ⟨right, leftover⟩
      rw [hR] at hr
      rcases hP : proj x with ⟨lo, hi, v⟩
      have hl' : left.entries ++ (lo, hi, v) :: more.map proj = xs.map proj := by
        simp only [List.map_cons, hP] at hl
        exact hl
      have hr' : right.entries ++ leftover.map proj = more.map proj := hr
      simp only [fill, hL, hR, hP, RangeTree.entries, List.append_assoc, List.cons_append]
      rw [hr']
      exact hl'

/-- `build` keeps the order: the tree's rows are the rows of the list, whatever the budget. -/
theorem build_entries {α : Type} (proj : α → UInt64 × UInt64 × UInt64) (d : TreeDepth)
    (xs : List α) : (build proj d xs).entries = xs.map proj := by
  have h := fill_entries proj d xs
  rcases hF : fill proj d xs with ⟨t, rest⟩
  rw [hF] at h
  cases rest with
  | nil => simpa [build, hF] using h
  | cons x more =>
    have hc := chain_entries proj more
    rcases hP : proj x with ⟨lo, hi, v⟩
    have h' : t.entries ++ (lo, hi, v) :: more.map proj = xs.map proj := by
      simp only [List.map_cons, hP] at h
      exact h
    simp only [build, hF, hP, RangeTree.entries, hc]
    exact h'

end OpenCDR.IR.Verifier
