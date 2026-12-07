import OpenCDR.IR.Text
import OpenCDR.IR.Verifier.TreeBridgeMaybe
import OpenCDR.IR.Proofs.Sim.Bridge

/-!
# The trees answer as the spec's table functions (#87, slice B, the text bridge, step 1)

`TreeBridge.lean` and `TreeBridgeMaybe.lean` prove that each tree of `Lookups.ofTables T` answers as a reference
list function (`inSorted`, `cccOf`, `joiningOf`, the `composing` key search). Those reference functions stop at the
first range above the key. The spec reads the tables with `inRanges`, `Tables.cccOf` and `Tables.joiningOf`, which
look at every row. This module closes that gap once, for every table that passes `Tables.WellFormed`:

* `scan_find`: on sorted rows, the stopping scan is `List.find?` (one lemma serves the pairs, the classes and the
  joining types);
* `LookupsAgree T L`: the eight per-code-point equalities the text predicate needs, stated against the spec's
  definitions only;
* `lookupsAgree_ofTables`: the trees built from a well-formed `T` satisfy them. `Tables.bounded` is what makes the
  words read back as the table's numbers (S1).

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier
open OpenCDR.IR.Text (Tables sortedRanges inRanges JoiningType pairKey)

/-- Rows sorted by `lo`, disjoint, each `lo ≤ hi`, every end a word: what a stopping scan may assume. -/
structure RowsSorted {α : Type} (xs : List α) (lo hi : α → Nat) : Prop where
  pairwise : xs.Pairwise (fun a b => hi a < lo b)
  wf : ∀ r ∈ xs, lo r ≤ hi r
  bound : ∀ r ∈ xs, hi r < 18446744073709551616

/-- `sortedRanges` of the rows' ranges, with their ends below `2⁶⁴`, gives `RowsSorted`. -/
theorem rowsSorted_of {α : Type} (xs : List α) (lo hi : α → Nat)
    (hs : sortedRanges (xs.map fun r => (lo r, hi r)) = true) (hb : ∀ r ∈ xs, hi r < 18446744073709551616) :
    RowsSorted xs lo hi := by
  obtain ⟨hp, hw⟩ := sortedRanges_pairwise _ hs
  rw [List.pairwise_map] at hp
  exact ⟨hp, fun r hr => hw _ (List.mem_map_of_mem hr), hb⟩

/-- **On sorted rows, the stopping scan is `find?`.** The tree's reference scan stops at the first range that starts
above the key; the spec's `find?` looks at every row. Rules out a key that a later row would hold but the scan never
reaches: sorted rows have none. Relied on by every lookup of `LookupsAgree`. -/
theorem scan_find {α : Type} (xs : List α) (lo hi : α → Nat) (v : α → UInt64) (h : RowsSorted xs lo hi)
    (c : UInt64) :
    scanU (xs.map fun r => (UInt64.ofNat (lo r), UInt64.ofNat (hi r), v r)) c
      = ((xs.find? fun r => decide (lo r ≤ c.toNat) && decide (c.toNat ≤ hi r)).map v).getD 0 := by
  induction xs with
  | nil => rfl
  | cons r rs ih =>
    obtain ⟨hp, hw, hb⟩ := h
    have hp' := List.pairwise_cons.mp hp
    have ih' := ih ⟨hp'.2, fun x hx => hw x (List.mem_cons_of_mem _ hx),
      fun x hx => hb x (List.mem_cons_of_mem _ hx)⟩
    have hwr : lo r ≤ hi r := hw r (List.mem_cons_self ..)
    have hbr : hi r < 18446744073709551616 := hb r (List.mem_cons_self ..)
    have hlo : (UInt64.ofNat (lo r)).toNat = lo r := toNat_ofNat_lt' _ (by omega)
    have hhi : (UInt64.ofNat (hi r)).toNat = hi r := toNat_ofNat_lt' _ (by omega)
    simp only [List.map_cons, scanU, List.find?_cons]
    by_cases h1 : c.toNat < lo r
    · have hnone : (rs.find? fun x => decide (lo x ≤ c.toNat) && decide (c.toNat ≤ hi x)) = none := by
        rw [List.find?_eq_none]
        intro x hx
        have := hp'.1 x hx
        simp only [Bool.and_eq_true, decide_eq_true_eq, not_and]
        omega
      rw [ltW_of_lt (by rw [hlo]; exact h1)]
      simp [show ¬ lo r ≤ c.toNat by omega, hnone]
    · rw [ltW_of_le (by rw [hlo]; omega)]
      by_cases h2 : c.toNat ≤ hi r
      · rw [leW_of_le (by rw [hhi]; exact h2)]
        simp [show lo r ≤ c.toNat by omega, h2]
      · rw [leW_of_lt (by rw [hhi]; omega)]
        simp [h2, ih']

/-! ## The agreement the text predicate needs -/

/-- The eight lookups of the text predicate agree with the spec's table functions on the key's value. Stated against
`Text.lean`'s definitions only (`inRanges`, `Tables.cccOf`, `Tables.joiningOf`, the `composing` rows of
`Tables.composes`), so `TextBridge.lean` never reads a tree. Rules out a tree that answers differently from the table
it was built from. -/
structure LookupsAgree (T : Tables) (L : Lookups) : Prop where
  allowed : ∀ c, inTree L.allowed c = inRanges T.allowed c.toNat
  emoji : ∀ c, inTree L.emojiVsBases c = inRanges T.emojiVsBases c.toNat
  maybe : ∀ c, inTree L.maybe c = inRanges T.maybe c.toNat
  decomposable : ∀ c, inTree L.decomposable c = inRanges T.decomposable c.toNat
  hardDeny : ∀ c, inTree L.hardDeny c = inRanges Text.hardDenyRanges c.toNat
  ccc : ∀ c, (L.ccc.find c).toNat = T.cccOf c.toNat
  joining : ∀ c, L.joining.find c = joinCode (T.joiningOf c.toNat)
  composing : ∀ a b : UInt64, a.toNat < 0x110000 → b.toNat < 0x110000 →
    inTree L.composing (packKey b a)
      = T.composing.any fun r => r.1 == b.toNat && r.2.1 ≤ a.toNat && a.toNat ≤ r.2.2

/-- The parts of `Tables.WellFormed` the lookups use beyond `wellFormed_parts` (`TreeBridge.lean`, the four sorted
tables): the sorted `Maybe` tables and the bounds of `Tables.bounded`, as propositions. -/
structure WellFormedParts (T : Tables) : Prop where
  maybe : sortedRanges T.maybe = true
  decomposable : sortedRanges T.decomposable = true
  composing : sortedRanges (T.composing.map fun r => (pairKey r.1 r.2.1, pairKey r.1 r.2.2)) = true
  allowedB : ∀ r ∈ T.allowed, r.2 < 0x110000
  emojiB : ∀ r ∈ T.emojiVsBases, r.2 < 0x110000
  maybeB : ∀ r ∈ T.maybe, r.2 < 0x110000
  decomposableB : ∀ r ∈ T.decomposable, r.2 < 0x110000
  joiningB : ∀ r ∈ T.joining, r.2.1 < 0x110000
  cccB : ∀ r ∈ T.ccc, r.2.1 < 0x110000 ∧ r.2.2 < 256
  composingB : ∀ r ∈ T.composing, r.1 < 0x110000 ∧ r.2.1 < 0x110000 ∧ r.2.2 < 0x110000

theorem wellFormedParts (T : Tables) (hw : T.WellFormed = true) : WellFormedParts T := by
  simp only [Tables.WellFormed, Tables.maybeWellFormed, Tables.bounded, Bool.and_eq_true,
    List.all_eq_true, decide_eq_true_eq] at hw
  obtain ⟨⟨-, ⟨⟨⟨⟨⟨hM, hD⟩, hK⟩, -⟩, -⟩, -⟩⟩, ⟨⟨⟨⟨⟨⟨bA, bE⟩, bM⟩, bD⟩, bJ⟩, bC⟩, bK⟩⟩ := hw
  exact ⟨hM, hD, hK, fun r hr => (bA r hr).2, fun r hr => (bE r hr).2,
    fun r hr => (bM r hr).2, fun r hr => (bD r hr).2, fun r hr => (bJ r hr).2,
    fun r hr => ⟨(bC r hr).1.2, (bC r hr).2⟩, fun r hr => ⟨(bK r hr).1.1, (bK r hr).1.2, (bK r hr).2⟩⟩

/-! ## The reference list functions of the trees, as the spec's functions -/

/-- **`inSorted` is `inRanges`** on sorted rows below `0x110000`. Rules out a code point that a later row holds but
the stopping scan never reaches. Relied on by the five pair lookups of `lookupsAgree_ofTables`. -/
theorem inSorted_eq (xs : List (Nat × Nat)) (hs : sortedRanges xs = true) (hb : ∀ r ∈ xs, r.2 < 0x110000)
    (c : UInt64) : inSorted xs c = inRanges xs c.toNat := by
  have hrs : RowsSorted xs (·.1) (·.2) :=
    rowsSorted_of xs (·.1) (·.2) (by simpa using hs) (fun r hr => by have := hb r hr; omega)
  have hent : entriesPairs xs = xs.map fun r => (UInt64.ofNat r.1, UInt64.ofNat r.2, (1 : UInt64)) := rfl
  rw [inSorted_eq_scan, hent, scan_find xs (·.1) (·.2) (fun _ => 1) hrs c]
  unfold inRanges
  cases hf : xs.find? (fun r => decide (r.1 ≤ c.toNat) && decide (c.toNat ≤ r.2)) with
  | none =>
    rw [List.find?_eq_none] at hf
    simp only [Option.map_none, Option.getD_none]
    rw [show ((0 : UInt64) == 1) = false by decide]
    symm
    rw [List.any_eq_false]
    intro x hx
    exact hf x hx
  | some r =>
    have hp := List.find?_some hf
    simp only [Option.map_some, Option.getD_some]
    rw [show ((1 : UInt64) == 1) = true by decide]
    symm
    rw [List.any_eq_true]
    exact ⟨r, List.mem_of_find?_eq_some hf, hp⟩

/-- **The class reference function is `Tables.cccOf`** on a well-formed table. Rules out a class read from a row the
scan stops before, or wrapped above 255 (S1). Relied on by `lookupsAgree_ofTables`. -/
theorem cccOf_eq (T : Tables) (hw : T.WellFormed = true) (P : WellFormedParts T) (c : UInt64) :
    (cccOf T.ccc c).toNat = T.cccOf c.toNat := by
  have hrs : RowsSorted T.ccc (·.1) (·.2.1) := rowsSorted_of T.ccc (·.1) (·.2.1) (wellFormed_parts T hw).2.1
    (fun r hr => by have := (P.cccB r hr).1; omega)
  have hent : entriesCcc T.ccc
      = T.ccc.map fun r => (UInt64.ofNat r.1, UInt64.ofNat r.2.1, UInt64.ofNat r.2.2) := rfl
  rw [cccOf_eq_scan, hent, scan_find T.ccc (·.1) (·.2.1) (fun r => UInt64.ofNat r.2.2) hrs c]
  unfold Tables.cccOf
  cases hf : T.ccc.find? (fun r => decide (r.1 ≤ c.toNat) && decide (c.toNat ≤ r.2.1)) with
  | none => simp
  | some r =>
    have := (P.cccB r (List.mem_of_find?_eq_some hf)).2
    simp only [Option.map_some, Option.getD_some]
    exact toNat_ofNat_lt' _ (by omega)

/-- **The joining reference function is `Tables.joiningOf`** (as its code) on a well-formed table. Rules out a
joining type read from a row the scan stops before (RFC 5892 A.1 reads it). Relied on by `lookupsAgree_ofTables`. -/
theorem joiningOf_eq (T : Tables) (hw : T.WellFormed = true) (P : WellFormedParts T) (c : UInt64) :
    joiningOf T.joining c = joinCode (T.joiningOf c.toNat) := by
  have hrs : RowsSorted T.joining (·.1) (·.2.1) := rowsSorted_of T.joining (·.1) (·.2.1)
    (wellFormed_parts T hw).2.2.1 (fun r hr => by have := P.joiningB r hr; omega)
  have hent : entriesJoin T.joining
      = T.joining.map fun r => (UInt64.ofNat r.1, UInt64.ofNat r.2.1, joinCode r.2.2) := rfl
  rw [joiningOf_eq_scan, hent, scan_find T.joining (·.1) (·.2.1) (fun r => joinCode r.2.2) hrs c]
  unfold Tables.joiningOf
  cases T.joining.find? (fun r => decide (r.1 ≤ c.toNat) && decide (c.toNat ≤ r.2.1)) <;> rfl

/-- **The `composing` tree answers the key of `(a, b)` as the rows of `Tables.composes` do** (`composing_bridge` at
code points below `0x110000`). Rules out two pairs packed to one key. Relied on by `lookupsAgree_ofTables`. -/
theorem composing_agree (T : Tables) (P : WellFormedParts T) (a b : UInt64) (ha : a.toNat < 0x110000)
    (hb : b.toNat < 0x110000) :
    inTree (Lookups.ofTables T).composing (packKey b a)
      = T.composing.any fun r => r.1 == b.toNat && r.2.1 ≤ a.toNat && a.toNat ≤ r.2.2 := by
  have h := composing_bridge T.composing treeBudget P.composing
    (fun r hr => by have := P.composingB r hr; omega) b.toNat a.toNat (by omega) (by omega)
  rw [UInt64.ofNat_toNat, UInt64.ofNat_toNat] at h
  exact h

/-- **The trees of a well-formed `T` agree with the spec's table functions.** For every `T` with
`Tables.WellFormed` (sorted, disjoint and `Tables.bounded`), the eight lookups of `Lookups.ofTables T` answer as
`Text.lean` reads `T`: each tree is its reference list function (`TreeBridge.lean`, `TreeBridgeMaybe.lean`), and each
list function is the spec's (`inSorted_eq`, `cccOf_eq`, `joiningOf_eq`, `composing_agree`). Rules out a tree that
differs from its table: a wrapped bound (S1), a range the stopping scan misses, or a `composing` key that packs two
pairs together. Relied on by `textOk_eq`. -/
theorem lookupsAgree_ofTables (T : Tables) (hw : T.WellFormed = true) : LookupsAgree T (Lookups.ofTables T) := by
  have P := wellFormedParts T hw
  have W := wellFormed_parts T hw
  have big : ∀ (xs : List (Nat × Nat)), (∀ r ∈ xs, r.2 < 0x110000) → ∀ r ∈ xs, r.2 < 18446744073709551616 :=
    fun xs h r hr => by have := h r hr; omega
  have hdS : sortedRanges Verifier.hardDenyRanges = true := by decide
  have hdB : ∀ r ∈ Verifier.hardDenyRanges, r.2 < 0x110000 := by decide
  have hdE : Verifier.hardDenyRanges = Text.hardDenyRanges := rfl
  have hdA : ∀ c, inAny Verifier.hardDenyRanges c = inSorted Verifier.hardDenyRanges c := fun c => by
    obtain ⟨hp, hwf⟩ := sortedRanges_pairwise _ hdS
    rw [inAny_eq_scan _ hp hwf (big _ hdB) c, inSorted_eq_scan]
  refine ⟨fun c => ?_, fun c => ?_, fun c => ?_, fun c => ?_, fun c => ?_, fun c => ?_, fun c => ?_,
    fun a b ha hb => composing_agree T P a b ha hb⟩
  · rw [lookups_allowed T hw (big _ P.allowedB), inSorted_eq _ W.1 P.allowedB]
  · rw [lookups_emoji T hw (big _ P.emojiB), inSorted_eq _ W.2.2.2 P.emojiB]
  · rw [maybe_bridge T P.maybe (big _ P.maybeB), inSorted_eq _ P.maybe P.maybeB]
  · rw [decomposable_bridge T P.decomposable (big _ P.decomposableB), inSorted_eq _ P.decomposable P.decomposableB]
  · rw [lookups_hardDeny T hdS (big _ hdB), hdA, inSorted_eq _ hdS hdB, hdE]
  · rw [lookups_ccc T hw (fun r hr => by have := (P.cccB r hr).1; omega), cccOf_eq T hw P]
  · rw [lookups_joining T hw (fun r hr => by have := P.joiningB r hr; omega), joiningOf_eq T hw P]

end OpenCDR.IR.Proofs.Sim
