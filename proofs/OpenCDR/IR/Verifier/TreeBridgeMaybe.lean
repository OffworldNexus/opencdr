import OpenCDR.IR.Verifier.TreeBridge

/-!
# The bridges of the #178 trees: `maybe`, `decomposable` and `composing` (ir-proofs.md §3.1)

Each tree of `Lookups.ofTables T` answers as the list it was built from, for every sorted, disjoint table:

* `inTree L.maybe c = inSorted T.maybe c` and `inTree L.decomposable c = inSorted T.decomposable c`
  (the pair bridge of `TreeBridge.lean`);
* `inTree L.composing (packKey b a) = T.composing.any (the row of b holds a)`: the `composing` rows are key
  ranges `packKey b aLo .. packKey b aHi`, and the key of the pair `(a, b)` lies in a row exactly when the
  row's second code point is `b` and its `aLo ≤ a ≤ aHi`. The key packs `b · 2²¹ + a` in words; the pairs of
  the spec's `Tables.pairKey` are below 2²¹, so the packing is injective on them.

The Hangul composition and the `maybeOk` rule are not bridged here: `Maybe.lean` evaluates them on words, and
`VerifierMaybeCases.lean` checks the verdicts on the fixture and on every short list. The general statement is
#87's.

No `native_decide`, no `sorry`, no `Array`; the statements are about any sorted table.
-/

namespace OpenCDR.IR.Verifier

open OpenCDR.IR.Text (Tables sortedRanges pairKey)

/-- The `Nat` value of a packed key: `b · 2²¹ + a`, for `b` and `a` below 2²¹. -/
theorem packKey_toNat (b a : UInt64) (hb : b.toNat < 2097152) (ha : a.toNat < 2097152) :
    (packKey b a).toNat = b.toNat * 2097152 + a.toNat := by
  unfold packKey
  have hp : (2 : Nat) ^ 64 = 18446744073709551616 := rfl
  have h0 : (0x200000 : UInt64).toNat = 2097152 := rfl
  rw [UInt64.toNat_add, UInt64.toNat_mul, hp, h0]
  rw [Nat.mod_eq_of_lt (show b.toNat * 2097152 < 18446744073709551616 by omega)]
  rw [Nat.mod_eq_of_lt (show b.toNat * 2097152 + a.toNat < 18446744073709551616 by omega)]

/-- `scanU` over sorted rows of value `1` is `1` exactly when a row holds the key. -/
theorem scanU_eq_one_iff : ∀ (L : List (UInt64 × UInt64 × UInt64)), SortedT L →
    (∀ r ∈ L, r.2.2 = 1) → ∀ c : UInt64,
    (scanU L c = 1 ↔ ∃ r ∈ L, r.1.toNat ≤ c.toNat ∧ c.toNat ≤ r.2.1.toNat)
  | [], _, _, c => by simp [scanU]
  | (lo, hi, v) :: rest, hs, hv, c => by
    obtain ⟨hp, hall⟩ := hs
    have hv0 : v = 1 := hv _ (List.mem_cons_self ..)
    rw [List.pairwise_cons] at hp
    have hwf : lo.toNat ≤ hi.toNat := hall _ (List.mem_cons_self ..)
    have hrest : SortedT rest := ⟨hp.2, fun r hr => hall r (List.mem_cons_of_mem _ hr)⟩
    have ih := scanU_eq_one_iff rest hrest (fun r hr => hv r (List.mem_cons_of_mem _ hr)) c
    have above : ∀ r ∈ rest, hi.toNat < r.1.toNat := fun r hr => hp.1 r hr
    subst hv0
    by_cases h1 : c.toNat < lo.toNat
    · have hz : scanU ((lo, hi, 1) :: rest) c = 0 := by
        simp [scanU, ltW_of_lt h1]
      rw [hz]
      constructor
      · intro h
        simp at h
      · rintro ⟨r, hr, h2, h3⟩
        rcases List.mem_cons.mp hr with rfl | hr
        · simp only at h2 h3
          omega
        · have := above r hr
          omega
    · by_cases h2 : c.toNat ≤ hi.toNat
      · have hz : scanU ((lo, hi, 1) :: rest) c = 1 := by
          simp [scanU, ltW_of_le (show lo.toNat ≤ c.toNat by omega), leW_of_le h2]
        rw [hz]
        constructor
        · intro _
          exact ⟨(lo, hi, 1), List.mem_cons_self .., by show lo.toNat ≤ c.toNat; omega, h2⟩
        · intro _
          rfl
      · have hz : scanU ((lo, hi, 1) :: rest) c = scanU rest c := by
          simp [scanU, ltW_of_le (show lo.toNat ≤ c.toNat by omega),
            leW_of_lt (show hi.toNat < c.toNat by omega)]
        rw [hz, ih]
        constructor
        · rintro ⟨r, hr, h3, h4⟩
          exact ⟨r, List.mem_cons_of_mem _ hr, h3, h4⟩
        · rintro ⟨r, hr, h3, h4⟩
          rcases List.mem_cons.mp hr with rfl | hr
          · simp only at h3 h4
            omega
          · exact ⟨r, hr, h3, h4⟩

/-- The key rows of `composing`, sorted by `pairKey` as `Tables.maybeWellFormed` checks them, are sorted as the
trees hold them (the words of the keys agree with the `Nat` keys below 2²¹). -/
theorem sortedT_composing (xs : List (Nat × Nat × Nat))
    (hs : sortedRanges (xs.map fun r => (pairKey r.1 r.2.1, pairKey r.1 r.2.2)) = true)
    (hbd : ∀ r ∈ xs, r.1 < 2097152 ∧ r.2.1 < 2097152 ∧ r.2.2 < 2097152) :
    SortedT (xs.map projComposing) := by
  obtain ⟨hp, hwf⟩ := sortedRanges_pairwise _ hs
  rw [List.pairwise_map] at hp
  have hword : ∀ n : Nat, n < 2097152 → (UInt64.ofNat n).toNat = n :=
    fun n hn => toNat_ofNat_lt' n (by omega)
  have wordOf : ∀ r ∈ xs, (packKey (UInt64.ofNat r.1) (UInt64.ofNat r.2.1)).toNat
      = pairKey r.1 r.2.1 ∧ (packKey (UInt64.ofNat r.1) (UInt64.ofNat r.2.2)).toNat
      = pairKey r.1 r.2.2 := by
    intro r hr
    obtain ⟨h1, h2, h3⟩ := hbd r hr
    constructor
    · rw [packKey_toNat _ _ (by rw [hword _ h1]; omega) (by rw [hword _ h2]; omega),
        hword _ h1, hword _ h2]
      rfl
    · rw [packKey_toNat _ _ (by rw [hword _ h1]; omega) (by rw [hword _ h3]; omega),
        hword _ h1, hword _ h3]
      rfl
  refine ⟨?_, ?_⟩
  · rw [List.pairwise_map]
    refine hp.imp_of_mem fun {a b} ha hb hab => ?_
    simp only [projComposing]
    rw [(wordOf a ha).2, (wordOf b hb).1]
    exact hab
  · intro x hx
    obtain ⟨r, hr, rfl⟩ := List.mem_map.mp hx
    simp only [projComposing]
    rw [(wordOf r hr).1, (wordOf r hr).2]
    exact hwf _ (List.mem_map_of_mem hr)

theorem build_composing_entries (d : TreeDepth) (xs : List (Nat × Nat × Nat)) :
    (build projComposing d xs).entries = entriesComposing xs :=
  build_entries projComposing d xs

/-- The `composing` tree answers the key `packKey b a` as the rows of `T.composing` do: some row holds the key
exactly when its second code point is `b` and `aLo ≤ a ≤ aHi`. -/
theorem composing_bridge (xs : List (Nat × Nat × Nat)) (d : TreeDepth)
    (hs : sortedRanges (xs.map fun r => (pairKey r.1 r.2.1, pairKey r.1 r.2.2)) = true)
    (hbd : ∀ r ∈ xs, r.1 < 2097152 ∧ r.2.1 < 2097152 ∧ r.2.2 < 2097152)
    (b a : Nat) (hb : b < 2097152) (ha : a < 2097152) :
    inTree (build projComposing d xs) (packKey (UInt64.ofNat b) (UInt64.ofNat a))
      = xs.any (fun r => r.1 == b && decide (r.2.1 ≤ a) && decide (a ≤ r.2.2)) := by
  have hsort : SortedT (build projComposing d xs).entries := by
    rw [build_composing_entries]
    exact sortedT_composing xs hs hbd
  have hone : ∀ r ∈ (build projComposing d xs).entries, r.2.2 = 1 := by
    rw [build_composing_entries]
    intro r hr
    obtain ⟨x, _, rfl⟩ := List.mem_map.mp hr
    rfl
  have hword : ∀ n : Nat, n < 2097152 → (UInt64.ofNat n).toNat = n :=
    fun n hn => toNat_ofNat_lt' n (by omega)
  have keyNat : ∀ x : Nat, x < 2097152 → ∀ y : Nat, y < 2097152 →
      (packKey (UInt64.ofNat x) (UInt64.ofNat y)).toNat = x * 2097152 + y := by
    intro x hx y hy
    rw [packKey_toNat _ _ (by rw [hword _ hx]; omega) (by rw [hword _ hy]; omega),
      hword _ hx, hword _ hy]
  have hwf := (sortedRanges_pairwise _ hs).2
  unfold inTree
  rw [Bool.eq_iff_iff, decide_eq_true_eq, find_eq _ hsort, scanU_eq_one_iff _ hsort hone,
    build_composing_entries, List.any_eq_true]
  constructor
  · rintro ⟨r, hr, h1, h2⟩
    obtain ⟨x, hx, rfl⟩ := List.mem_map.mp hr
    simp only [projComposing] at h1 h2
    obtain ⟨hx1, hx2, hx3⟩ := hbd x hx
    rw [keyNat _ hx1 _ hx2, keyNat b hb a ha] at h1
    rw [keyNat _ hx1 _ hx3, keyNat b hb a ha] at h2
    have hxb : x.1 = b := by omega
    have hle : x.2.1 ≤ a := by omega
    have hge : a ≤ x.2.2 := by omega
    exact ⟨x, hx, by simp [hxb, hle, hge]⟩
  · rintro ⟨x, hx, hp⟩
    simp only [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq] at hp
    obtain ⟨⟨hxb, hle⟩, hge⟩ := hp
    obtain ⟨hx1, hx2, hx3⟩ := hbd x hx
    refine ⟨projComposing x, List.mem_map_of_mem hx, ?_, ?_⟩
    · simp only [projComposing]
      rw [keyNat _ hx1 _ hx2, keyNat b hb a ha]
      subst hxb
      omega
    · simp only [projComposing]
      rw [keyNat _ hx1 _ hx3, keyNat b hb a ha]
      subst hxb
      omega

/-- The `maybe` tree answers as the sorted list it was built from. -/
theorem maybe_bridge (T : Tables) (hs : sortedRanges T.maybe = true)
    (hbd : ∀ r ∈ T.maybe, r.2 < 18446744073709551616) (c : UInt64) :
    inTree (Lookups.ofTables T).maybe c = inSorted T.maybe c := by
  unfold inTree
  rw [Bool.eq_iff_iff, decide_eq_true_eq]
  exact allowed_bridge T.maybe treeBudget hs hbd c

/-- The `decomposable` tree answers as the sorted list it was built from. -/
theorem decomposable_bridge (T : Tables) (hs : sortedRanges T.decomposable = true)
    (hbd : ∀ r ∈ T.decomposable, r.2 < 18446744073709551616) (c : UInt64) :
    inTree (Lookups.ofTables T).decomposable c = inSorted T.decomposable c := by
  unfold inTree
  rw [Bool.eq_iff_iff, decide_eq_true_eq]
  exact allowed_bridge T.decomposable treeBudget hs hbd c

end OpenCDR.IR.Verifier
