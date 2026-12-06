import OpenCDR.IR.Verifier.OrderBridge

/-!
# The bridge: the range trees answer as the list functions do (#245, #178)

The reference list functions live here, not in the verifier: the wasm module never links them. Each tree of
`Lookups.ofTables T` answers as the list function it replaces, for every sorted, disjoint table
(`Tables.WellFormed`, and `hardDenyRanges` for the hard-deny tree):

* `inTree L.allowed c = inSorted T.allowed c`, and `inTree L.emojiVsBases c = inSorted T.emojiVsBases c`;
* `L.ccc.find c = cccOf T.ccc c`;
* `L.joining.find c = joiningOf T.joining c`;
* `inTree L.hardDeny c = inAny hardDenyRanges c`.

`TreeBridgeMaybe.lean` states the same for the three #178 trees (`maybe`, `decomposable`, `composing`).

These are lookup-level statements about the code point. They do not equate `textOk` over the trees with a list
predicate: no theorem here does that. The predicate rests on the kernel cases of `VerifierCases` and
`VerifierMaybeCases`, and T1 and T2 (#87) must close the gap. The instances at `Tables.v1` and the depth facts
are in `AuditCases.lean`, which may import the tables.

The proof has four steps, each for any `TreeDepth` (the shape of the tree does not matter): the in-order
sequence of a built tree is its rows (`OrderBridge.lean`); a tree answers as the scan of its in-order sequence
(induction on the tree, under sortedness); the list functions are that scan (induction on the list); and the
sorted tables give sorted trees. No `native_decide`, no `sorry`, no `Array`, and no import of the tables.
-/

namespace OpenCDR.IR.Verifier

open OpenCDR.IR.Text (JoiningType sortedRanges)

/-- The depth of a tree (proof and check only). -/
def RangeTree.depth : RangeTree → Nat
  | .leaf => 0
  | .node _ _ _ l r => max l.depth r.depth + 1

/-! ## 0. The reference list functions (the spec side of each tree) -/

/-- Reference: sorted, non-overlapping ranges, stopping at the first range that starts above `c`. -/
def inSorted : List (Nat × Nat) → UInt64 → Bool
  | [], _ => false
  | r :: rs, c =>
    if ltW c (UInt64.ofNat r.1) then false
    else if leW c (UInt64.ofNat r.2) then true
    else inSorted rs c

/-- Reference: any range of an unsorted list (the fixed hard-deny list). -/
def inAny : List (Nat × Nat) → UInt64 → Bool
  | [], _ => false
  | r :: rs, c =>
    (leW (UInt64.ofNat r.1) c && leW c (UInt64.ofNat r.2)) || inAny rs c

/-- Reference: canonical combining class of `c` (`0` when no range holds it). -/
def cccOf : List (Nat × Nat × Nat) → UInt64 → UInt64
  | [], _ => 0
  | r :: rs, c =>
    if ltW c (UInt64.ofNat r.1) then 0
    else if leW c (UInt64.ofNat r.2.1) then UInt64.ofNat r.2.2
    else cccOf rs c

/-- Reference: joining type of `c` as a code (`0`, U, when no row holds it). -/
def joiningOf : List (Nat × Nat × JoiningType) → UInt64 → UInt64
  | [], _ => 0
  | r :: rs, c =>
    if ltW c (UInt64.ofNat r.1) then 0
    else if leW c (UInt64.ofNat r.2.1) then joinCode r.2.2
    else joiningOf rs c

/-- The lookup of a sequence of ranges, first match or stop, exactly as `RangeTree.find`. -/
def scanU : List (UInt64 × UInt64 × UInt64) → UInt64 → UInt64
  | [], _ => 0
  | (lo, hi, v) :: rs, c => if ltW c lo then 0 else if leW c hi then v else scanU rs c

/-- The rows of each table as the trees hold them: the same projections `Lookups.ofTables` builds with. -/
def entriesPairs (xs : List (Nat × Nat)) : List (UInt64 × UInt64 × UInt64) :=
  xs.map projPair

def entriesCcc (xs : List (Nat × Nat × Nat)) : List (UInt64 × UInt64 × UInt64) :=
  xs.map projCcc

def entriesJoin (xs : List (Nat × Nat × JoiningType)) : List (UInt64 × UInt64 × UInt64) :=
  xs.map projJoin

def entriesComposing (xs : List (Nat × Nat × Nat)) : List (UInt64 × UInt64 × UInt64) :=
  xs.map projComposing

/-- Sorted and disjoint: the `Nat` shape of `sortedRanges` (`Tables.lean`), read on the words. -/
def SortedT (L : List (UInt64 × UInt64 × UInt64)) : Prop :=
  L.Pairwise (fun a b => a.2.1.toNat < b.1.toNat) ∧ ∀ r ∈ L, r.1.toNat ≤ r.2.1.toNat

/-! ## 4. A tree answers as the scan of its in-order sequence -/

/-- Scanning `A ++ R` when every range of `A` ends below `c`: `A` falls through to `R`. -/
theorem scan_fall (A R : List (UInt64 × UInt64 × UInt64)) (c : UInt64)
    (hA : ∀ a ∈ A, a.2.1.toNat < c.toNat) (hwf : ∀ a ∈ A, a.1.toNat ≤ a.2.1.toNat) :
    scanU (A ++ R) c = scanU R c := by
  induction A with
  | nil => simp
  | cons a A ih =>
    obtain ⟨lo, hi, v⟩ := a
    have hhi : hi.toNat < c.toNat := hA _ (List.mem_cons_self ..)
    have hlo : lo.toNat ≤ hi.toNat := hwf _ (List.mem_cons_self ..)
    simp [scanU, ltW_of_le (show lo.toNat ≤ c.toNat by omega), leW_of_lt hhi]
    exact ih (fun a ha => hA a (List.mem_cons_of_mem _ ha))
      (fun a ha => hwf a (List.mem_cons_of_mem _ ha))

/-- Scanning `A ++ R` when some range of `A` does not end below `c`: the scan stops within `A`. -/
theorem scan_stop (A R : List (UInt64 × UInt64 × UInt64)) (c : UInt64)
    (h : ¬ ∀ a ∈ A, a.2.1.toNat < c.toNat) : scanU (A ++ R) c = scanU A c := by
  induction A with
  | nil => simp at h
  | cons a A ih =>
    obtain ⟨lo, hi, v⟩ := a
    by_cases h1 : c.toNat < lo.toNat
    · simp [scanU, ltW_of_lt h1]
    · by_cases h2 : c.toNat ≤ hi.toNat
      · simp [scanU, ltW_of_le (show lo.toNat ≤ c.toNat by omega), leW_of_le h2]
      · have hA : ¬ ∀ a ∈ A, a.2.1.toNat < c.toNat := fun hall =>
          h fun a ha => by
            rcases List.mem_cons.mp ha with rfl | ha
            · show hi.toNat < c.toNat
              omega
            · exact hall a ha
        simp [scanU, ltW_of_le (show lo.toNat ≤ c.toNat by omega),
          leW_of_lt (show hi.toNat < c.toNat by omega)]
        exact ih hA

/-- A range `[lo, hi]` with `c` below it: the scan of `L ++ [lo, hi] ++ R` is the scan of `L`. -/
theorem scan_before (L R : List (UInt64 × UInt64 × UInt64)) (lo hi v c : UInt64)
    (hwf : ∀ a ∈ L, a.1.toNat ≤ a.2.1.toNat) (hc : c.toNat < lo.toNat) :
    scanU (L ++ (lo, hi, v) :: R) c = scanU L c := by
  by_cases hA : ∀ a ∈ L, a.2.1.toNat < c.toNat
  · have h0 : scanU L c = 0 := by simpa [scanU] using scan_fall L [] c hA hwf
    rw [scan_fall L _ c hA hwf, h0]
    simp [scanU, ltW_of_lt hc]
  · exact scan_stop L _ c hA

/-- Every range of `L` ends below `lo ≤ c ≤ hi`: the scan answers `v`. -/
theorem scan_at (L R : List (UInt64 × UInt64 × UInt64)) (lo hi v c : UInt64)
    (hL : ∀ a ∈ L, a.2.1.toNat < c.toNat) (hlo : lo.toNat ≤ c.toNat) (hhi : c.toNat ≤ hi.toNat)
    (hwf : ∀ a ∈ L, a.1.toNat ≤ a.2.1.toNat) :
    scanU (L ++ (lo, hi, v) :: R) c = v := by
  rw [scan_fall L _ c hL hwf]
  simp [scanU, ltW_of_le hlo, leW_of_le hhi]

/-- Every range of `L` and `[lo, hi]` ends below `c`: the scan continues into `R`. -/
theorem scan_after (L R : List (UInt64 × UInt64 × UInt64)) (lo hi v c : UInt64)
    (hL : ∀ a ∈ L, a.2.1.toNat < c.toNat) (hhi : hi.toNat < c.toNat)
    (hwf : ∀ a ∈ L, a.1.toNat ≤ a.2.1.toNat) (hlohi : lo.toNat ≤ hi.toNat) :
    scanU (L ++ (lo, hi, v) :: R) c = scanU R c := by
  rw [scan_fall L _ c hL hwf]
  simp [scanU, ltW_of_le (show lo.toNat ≤ c.toNat by omega), leW_of_lt hhi]

/-- The lookup of a sorted tree is the scan of its in-order sequence. -/
theorem find_eq : ∀ (t : RangeTree), SortedT t.entries → ∀ c : UInt64,
    t.find c = scanU t.entries c
  | .leaf, _, _ => rfl
  | .node lo hi v l r, hs, c => by
    obtain ⟨hp, hall⟩ := hs
    simp only [RangeTree.entries] at hp hall
    rw [List.pairwise_append, List.pairwise_cons] at hp
    obtain ⟨hpL, ⟨hMR, hpR⟩, hcross⟩ := hp
    have hLlo : ∀ a ∈ l.entries, a.2.1.toNat < lo.toNat := fun a ha =>
      hcross a ha _ (List.mem_cons_self ..)
    have hwfL : ∀ a ∈ l.entries, a.1.toNat ≤ a.2.1.toNat := fun a ha =>
      hall a (List.mem_append_left _ ha)
    have hlohi : lo.toNat ≤ hi.toNat := hall (lo, hi, v) (by simp)
    have hSL : SortedT l.entries := ⟨hpL, hwfL⟩
    have hSR : SortedT r.entries := ⟨hpR, fun a ha =>
      hall a (List.mem_append_right _ (List.mem_cons_of_mem _ ha))⟩
    simp only [RangeTree.entries, RangeTree.find]
    by_cases h1 : c.toNat < lo.toNat
    · simp [ltW_of_lt h1, find_eq l hSL c, scan_before _ _ lo hi v c hwfL h1]
    · have hLc : ∀ a ∈ l.entries, a.2.1.toNat < c.toNat := fun a ha =>
        Nat.lt_of_lt_of_le (hLlo a ha) (by omega)
      by_cases h2 : c.toNat ≤ hi.toNat
      · simp [ltW_of_le (show lo.toNat ≤ c.toNat by omega), leW_of_le h2,
          scan_at _ _ lo hi v c hLc (by omega) h2 hwfL]
      · simp [ltW_of_le (show lo.toNat ≤ c.toNat by omega),
          leW_of_lt (show hi.toNat < c.toNat by omega), find_eq r hSR c,
          scan_after _ _ lo hi v c hLc (show hi.toNat < c.toNat by omega) hwfL hlohi]

/-! ## 5. The list functions are the scans, and the sorted tables give sorted trees -/

theorem inSorted_eq_scan : ∀ (xs : List (Nat × Nat)) (c : UInt64),
    inSorted xs c = (scanU (entriesPairs xs) c == 1)
  | [], _ => rfl
  | r :: rs, c => by
    have ih := inSorted_eq_scan rs c
    have hm : entriesPairs (r :: rs) = (UInt64.ofNat r.1, UInt64.ofNat r.2, 1) :: entriesPairs rs :=
      rfl
    simp only [inSorted, scanU, hm]
    by_cases h1 : ltW c (UInt64.ofNat r.1) = true <;>
      by_cases h2 : leW c (UInt64.ofNat r.2) = true <;> simp [h1, h2, ih]

theorem cccOf_eq_scan : ∀ (xs : List (Nat × Nat × Nat)) (c : UInt64),
    cccOf xs c = scanU (entriesCcc xs) c
  | [], _ => rfl
  | r :: rs, c => by
    have ih := cccOf_eq_scan rs c
    have hm : entriesCcc (r :: rs) =
        (UInt64.ofNat r.1, UInt64.ofNat r.2.1, UInt64.ofNat r.2.2) :: entriesCcc rs := rfl
    simp only [cccOf, scanU, hm]
    by_cases h1 : ltW c (UInt64.ofNat r.1) = true <;>
      by_cases h2 : leW c (UInt64.ofNat r.2.1) = true <;> simp [h1, h2, ih]

theorem joiningOf_eq_scan : ∀ (xs : List (Nat × Nat × JoiningType)) (c : UInt64),
    joiningOf xs c = scanU (entriesJoin xs) c
  | [], _ => rfl
  | r :: rs, c => by
    have ih := joiningOf_eq_scan rs c
    have hm : entriesJoin (r :: rs) =
        (UInt64.ofNat r.1, UInt64.ofNat r.2.1, joinCode r.2.2) :: entriesJoin rs := rfl
    simp only [joiningOf, scanU, hm]
    by_cases h1 : ltW c (UInt64.ofNat r.1) = true <;>
      by_cases h2 : leW c (UInt64.ofNat r.2.1) = true <;> simp [h1, h2, ih]

theorem ofNat_toNat (n : Nat) (h : n < 18446744073709551616) : (UInt64.ofNat n).toNat = n := by
  rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt (by rw [p64]; exact h)]

/-- No range of `xs` holds `c` when every range starts above it. -/
theorem inAny_of_below : ∀ (xs : List (Nat × Nat)) (c : UInt64),
    (∀ r ∈ xs, c.toNat < (UInt64.ofNat r.1).toNat) → inAny xs c = false
  | [], _, _ => rfl
  | r :: rs, c, h => by
    have h0 := h r (List.mem_cons_self ..)
    have hn : leW (UInt64.ofNat r.1) c = false := leW_of_lt h0
    have hrest := inAny_of_below rs c (fun b hb => h b (List.mem_cons_of_mem _ hb))
    simp [inAny, hn, hrest]

/-- `inAny` over sorted, disjoint, bounded ranges is the scan of their triples (`1` on a hit). -/
theorem inAny_eq_scan : ∀ (xs : List (Nat × Nat)), xs.Pairwise (fun a b => a.2 < b.1) →
    (∀ r ∈ xs, r.1 ≤ r.2) → (∀ r ∈ xs, r.2 < 18446744073709551616) → ∀ c : UInt64,
    inAny xs c = (scanU (entriesPairs xs) c == 1)
  | [], _, _, _, _ => rfl
  | r :: rs, hp, hw, hb, c => by
    have hpr : ∀ b ∈ rs, r.2 < b.1 := (List.pairwise_cons.mp hp).1
    have hprs : rs.Pairwise (fun a b => a.2 < b.1) := (List.pairwise_cons.mp hp).2
    have hwr : r.1 ≤ r.2 := hw r (List.mem_cons_self ..)
    have hwrs : ∀ b ∈ rs, b.1 ≤ b.2 := fun b hb => hw b (List.mem_cons_of_mem _ hb)
    have hbrs : ∀ b ∈ rs, b.2 < 18446744073709551616 := fun b hbm =>
      hb b (List.mem_cons_of_mem _ hbm)
    have hr2 : r.2 < 18446744073709551616 := hb r (List.mem_cons_self ..)
    have ih := inAny_eq_scan rs hprs hwrs hbrs c
    have hlo : (UInt64.ofNat r.1).toNat = r.1 := ofNat_toNat _ (Nat.lt_of_le_of_lt hwr hr2)
    have hhi : (UInt64.ofNat r.2).toNat = r.2 := ofNat_toNat _ hr2
    have hm : entriesPairs (r :: rs) = (UInt64.ofNat r.1, UInt64.ofNat r.2, 1) :: entriesPairs rs :=
      rfl
    simp only [hm, scanU]
    by_cases h1 : c.toNat < r.1
    · have hltW : ltW c (UInt64.ofNat r.1) = true := ltW_of_lt (by rw [hlo]; exact h1)
      have hleW0 : leW (UInt64.ofNat r.1) c = false := leW_of_lt (by rw [hlo]; exact h1)
      have hall : inAny rs c = false := inAny_of_below rs c (fun b hb => by
        have := hpr b hb
        have hbb := hbrs b hb
        rw [ofNat_toNat _ (Nat.lt_of_le_of_lt (hwrs b hb) hbb)]
        omega)
      simp [inAny, hltW, hleW0, hall]
    · by_cases h2 : c.toNat ≤ r.2
      · have hA : ltW c (UInt64.ofNat r.1) = false := ltW_of_le (by rw [hlo]; omega)
        have hB : leW (UInt64.ofNat r.1) c = true := leW_of_le (by rw [hlo]; omega)
        have hC : leW c (UInt64.ofNat r.2) = true := leW_of_le (by rw [hhi]; exact h2)
        simp [inAny, hA, hB, hC]
      · have hC : leW c (UInt64.ofNat r.2) = false := leW_of_lt (by rw [hhi]; omega)
        have hA : ltW c (UInt64.ofNat r.1) = false := ltW_of_le (by rw [hlo]; omega)
        simp [inAny, hA, hC, ih]

theorem sortedRanges_pairwise : ∀ (xs : List (Nat × Nat)), sortedRanges xs = true →
    List.Pairwise (fun a b => a.2 < b.1) xs ∧ ∀ r ∈ xs, r.1 ≤ r.2
  | [], _ => ⟨.nil, by simp⟩
  | [r], h => by
    simp only [sortedRanges, decide_eq_true_eq] at h
    exact ⟨.cons (by simp) .nil, by simpa using h⟩
  | r :: s :: rest, h => by
    simp only [sortedRanges, Bool.and_eq_true, decide_eq_true_eq] at h
    obtain ⟨⟨hrs, hrs'⟩, hrest⟩ := h
    obtain ⟨hp, hwf⟩ := sortedRanges_pairwise (s :: rest) hrest
    refine ⟨?_, ?_⟩
    · rw [List.pairwise_cons]
      refine ⟨fun b hb => ?_, hp⟩
      rcases List.mem_cons.mp hb with rfl | hb
      · exact hrs'
      · have := (List.pairwise_cons.mp hp).1 b hb
        have hsr : s.1 ≤ s.2 := hwf s (List.mem_cons_self ..)
        omega
    · intro x hx
      rcases List.mem_cons.mp hx with rfl | hx
      · exact hrs
      · exact hwf x hx

/-- A table of words whose `Nat` ranges are sorted gives a sorted tree sequence, for any value. -/
theorem sortedT_map_pairs {α : Type} (xs : List α) (p : α → Nat × Nat) (w : α → UInt64)
    (hs : sortedRanges (xs.map p) = true) (hbd : ∀ r ∈ xs, (p r).2 < 18446744073709551616) :
    SortedT (xs.map fun r => (UInt64.ofNat (p r).1, UInt64.ofNat (p r).2, w r)) := by
  obtain ⟨hp, hwf⟩ := sortedRanges_pairwise (xs.map p) hs
  rw [List.pairwise_map] at hp
  have hlo : ∀ r ∈ xs, (p r).1 < 18446744073709551616 := fun r hr =>
    Nat.lt_of_le_of_lt (hwf (p r) (List.mem_map_of_mem hr)) (hbd r hr)
  unfold SortedT
  refine ⟨?_, ?_⟩
  · rw [List.pairwise_map]
    refine hp.imp_of_mem fun {a b} ha hb' hab => ?_
    simp only
    rw [ofNat_toNat _ (hbd a ha), ofNat_toNat _ (hlo b hb')]
    exact hab
  · intro x hx
    obtain ⟨r, hr, rfl⟩ := List.mem_map.mp hx
    simp only
    rw [ofNat_toNat _ (hlo r hr), ofNat_toNat _ (hbd r hr)]
    exact hwf (p r) (List.mem_map_of_mem hr)


/-! ## 6. The bridge for each tree -/

theorem build_pairs_entries (d : TreeDepth) (xs : List (Nat × Nat)) :
    (build projPair d xs).entries = entriesPairs xs :=
  build_entries projPair d xs

theorem build_ccc_entries (d : TreeDepth) (xs : List (Nat × Nat × Nat)) :
    (build projCcc d xs).entries = entriesCcc xs :=
  build_entries projCcc d xs

theorem build_join_entries (d : TreeDepth) (xs : List (Nat × Nat × JoiningType)) :
    (build projJoin d xs).entries = entriesJoin xs :=
  build_entries projJoin d xs

theorem allowed_bridge (xs : List (Nat × Nat)) (d : TreeDepth) (hs : sortedRanges xs = true)
    (hbd : ∀ r ∈ xs, r.2 < 18446744073709551616) (c : UInt64) :
    (build projPair d xs).find c = 1 ↔ inSorted xs c = true := by
  have hsort : SortedT (build projPair d xs).entries := by
    rw [build_pairs_entries]
    exact sortedT_map_pairs xs (fun r => r) (fun _ => 1) (by simpa using hs) hbd
  rw [find_eq _ hsort c, build_pairs_entries, inSorted_eq_scan]
  simp

/-- The hard-deny tree answers as `inAny` over its sorted ranges. -/
theorem hardDeny_bridge (xs : List (Nat × Nat)) (d : TreeDepth) (hs : sortedRanges xs = true)
    (hbd : ∀ r ∈ xs, r.2 < 18446744073709551616) (c : UInt64) :
    (build projPair d xs).find c = 1 ↔ inAny xs c = true := by
  obtain ⟨hp, hw⟩ := sortedRanges_pairwise xs hs
  have hsort : SortedT (build projPair d xs).entries := by
    rw [build_pairs_entries]
    exact sortedT_map_pairs xs (fun r => r) (fun _ => 1) (by simpa using hs) hbd
  rw [find_eq _ hsort c, build_pairs_entries, inAny_eq_scan xs hp hw hbd c]
  simp

theorem ccc_bridge (xs : List (Nat × Nat × Nat)) (d : TreeDepth)
    (hs : sortedRanges (xs.map fun r => (r.1, r.2.1)) = true)
    (hbd : ∀ r ∈ xs, r.2.1 < 18446744073709551616) (c : UInt64) :
    (build projCcc d xs).find c = cccOf xs c := by
  have hsort : SortedT (build projCcc d xs).entries := by
    rw [build_ccc_entries]
    exact sortedT_map_pairs xs (fun r => (r.1, r.2.1)) (fun r => UInt64.ofNat r.2.2) hs hbd
  rw [find_eq _ hsort c, build_ccc_entries, cccOf_eq_scan]

theorem joining_bridge (xs : List (Nat × Nat × JoiningType)) (d : TreeDepth)
    (hs : sortedRanges (xs.map fun r => (r.1, r.2.1)) = true)
    (hbd : ∀ r ∈ xs, r.2.1 < 18446744073709551616) (c : UInt64) :
    (build projJoin d xs).find c = joiningOf xs c := by
  have hsort : SortedT (build projJoin d xs).entries := by
    rw [build_join_entries]
    exact sortedT_map_pairs xs (fun r => (r.1, r.2.1)) (fun r => joinCode r.2.2) hs hbd
  rw [find_eq _ hsort c, build_join_entries, joiningOf_eq_scan]

/-- The `Tables.WellFormed` parts, as the builders need them. -/
theorem wellFormed_parts (T : OpenCDR.IR.Text.Tables) (hw : T.WellFormed = true) :
    sortedRanges T.allowed = true ∧ sortedRanges (T.ccc.map fun r => (r.1, r.2.1)) = true ∧
      sortedRanges (T.joining.map fun r => (r.1, r.2.1)) = true ∧
        sortedRanges T.emojiVsBases = true := by
  simp only [OpenCDR.IR.Text.Tables.WellFormed, Bool.and_eq_true] at hw
  exact ⟨hw.1.1.1.1.1, hw.1.1.1.1.2, hw.1.1.1.2, hw.1.1.2⟩

/-- The verifier's lookups over `Lookups.ofTables T` answer as the list functions over `T`. -/
theorem lookups_allowed (T : OpenCDR.IR.Text.Tables) (hw : T.WellFormed = true)
    (hbd : ∀ r ∈ T.allowed, r.2 < 18446744073709551616) (c : UInt64) :
    inTree (Lookups.ofTables T).allowed c = inSorted T.allowed c := by
  unfold inTree
  rw [Bool.eq_iff_iff, decide_eq_true_eq]
  exact allowed_bridge T.allowed treeBudget (wellFormed_parts T hw).1 hbd c

theorem lookups_emoji (T : OpenCDR.IR.Text.Tables) (hw : T.WellFormed = true)
    (hbd : ∀ r ∈ T.emojiVsBases, r.2 < 18446744073709551616) (c : UInt64) :
    inTree (Lookups.ofTables T).emojiVsBases c = inSorted T.emojiVsBases c := by
  unfold inTree
  rw [Bool.eq_iff_iff, decide_eq_true_eq]
  exact allowed_bridge T.emojiVsBases treeBudget (wellFormed_parts T hw).2.2.2 hbd c

theorem lookups_ccc (T : OpenCDR.IR.Text.Tables) (hw : T.WellFormed = true)
    (hbd : ∀ r ∈ T.ccc, r.2.1 < 18446744073709551616) (c : UInt64) :
    (Lookups.ofTables T).ccc.find c = cccOf T.ccc c :=
  ccc_bridge T.ccc treeBudget (wellFormed_parts T hw).2.1 hbd c

theorem lookups_joining (T : OpenCDR.IR.Text.Tables) (hw : T.WellFormed = true)
    (hbd : ∀ r ∈ T.joining, r.2.1 < 18446744073709551616) (c : UInt64) :
    (Lookups.ofTables T).joining.find c = joiningOf T.joining c :=
  joining_bridge T.joining treeBudget (wellFormed_parts T hw).2.2.1 hbd c

/-- The hard-deny tree of `Lookups.ofTables T` (it does not depend on `T`). -/
theorem lookups_hardDeny (T : OpenCDR.IR.Text.Tables) (hs : sortedRanges hardDenyRanges = true)
    (hbd : ∀ r ∈ hardDenyRanges, r.2 < 18446744073709551616) (c : UInt64) :
    inTree (Lookups.ofTables T).hardDeny c = inAny hardDenyRanges c := by
  unfold inTree
  rw [Bool.eq_iff_iff, decide_eq_true_eq]
  exact hardDeny_bridge hardDenyRanges treeBudget hs hbd c

end OpenCDR.IR.Verifier
