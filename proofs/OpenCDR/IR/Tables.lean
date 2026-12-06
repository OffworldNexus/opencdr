set_option compiler.extract_closed false

/-!
# Unicode tables of the text predicate (data only)

Generated from the pinned UCD (ADR-0004); the generated instance is `Tables.v1`. This module holds the
shape and the well-formedness check only, so a verifier can import it without importing the spec.
-/

namespace OpenCDR.IR.Text

inductive JoiningType where
  | U | L | R | D | C | T
  deriving DecidableEq, Repr

/-- Unicode-derived sets, as inclusive ranges sorted by their lower bound.

The last three fields serve the `NFC_Quick_Check = Maybe` rule (`maybeOk` in `Text.lean`, ADR-0004
decision 9 as amended by #178). They have no defaults: a table without its composition data does not
compile, and `tools/gen_ucd_tables.py` emits all three for `Tables.v1`. -/
structure Tables where
  /-- Plain allowed code points: assigned, `NFC_Quick_Check = Yes`, General Category not in
  `Cc Cf Cs Co Cn Zl Zp`, not `Noncharacter_Code_Point`, not `Default_Ignorable_Code_Point`. -/
  allowed : List (Nat × Nat)
  /-- Non-zero canonical combining classes: `(lo, hi, ccc)`. Absent means `ccc = 0`. -/
  ccc : List (Nat × Nat × Nat)
  /-- `DerivedJoiningType.txt` rows of type `L`, `R`, `D`, `C`, `T`. Absent means `U`. -/
  joining : List (Nat × Nat × JoiningType)
  /-- Bases listed in `emoji-variation-sequences.txt` (each takes both U+FE0E and U+FE0F). -/
  emojiVsBases : List (Nat × Nat)
  /-- `NFC_Quick_Check = Maybe` code points that pass the other filters of `allowed` (assigned,
  General Category not in `Cc Cf Cs Co Cn Zl Zp`, not a noncharacter, not
  `Default_Ignorable_Code_Point`). Disjoint from `allowed`. Admitted only where `maybeOk` holds. -/
  maybe : List (Nat × Nat)
  /-- Starters (`ccc = 0`) with a canonical decomposition: a `UnicodeData.txt` decomposition without
  a `<tag>`, and the Hangul syllables U+AC00..U+D7A3 (decomposed by arithmetic). Only code points of
  `allowed` or `maybe` are listed: no other code point can be the last starter of an accepted field. -/
  decomposable : List (Nat × Nat)
  /-- Pairs that compose under NFC, as rows `(b, aLo, aHi)`: a code point `a` in `aLo..aHi` directly
  followed by `b`. A pair is listed when
  * `(a, b)` has a primary composite: a two-code-point canonical decomposition `a b` that is not
    `Full_Composition_Exclusion`; or
  * decomposition-led: `b` is a `maybe` code point whose canonical decomposition starts with `d` (fully
    decomposed), and `(a, d)` has a primary composite. For example U+16121 decomposes to U+1611E U+1611E,
    and U+1611E followed by U+1611E composes to U+16121, so `(U+1611E, U+16121)` is listed.

  Hangul is arithmetic (`hangulComposes`) and is not listed. A pair whose `b` is a mark (`ccc b > 0`)
  and whose `a` is in `decomposable` is left out: `maybeOk` refuses that `b` before it reads this
  table. Rows are sorted by `(b, aLo)` and their ranges are disjoint. -/
  composing : List (Nat × Nat × Nat)

/-- Sorted, non-overlapping inclusive ranges: what a binary-searching verifier may assume. -/
def sortedRanges : List (Nat × Nat) → Bool
  | [] => true
  | [r] => r.1 ≤ r.2
  | r :: s :: rest => r.1 ≤ r.2 && r.2 < s.1 && sortedRanges (s :: rest)

/-- The search key of a code-point pair: `b · 2²¹ + a`. Injective on code points (both below 2²¹),
and ordered by `(b, a)`. A `composing` row `(b, aLo, aHi)` is the key range
`pairKey b aLo .. pairKey b aHi`. -/
def pairKey (b a : Nat) : Nat := b * 0x200000 + a

def inRanges (rs : List (Nat × Nat)) (c : Nat) : Bool := rs.any fun r => r.1 ≤ c && c ≤ r.2

/-- No code point lies in both `xs` and `ys`. -/
def disjointRanges (xs ys : List (Nat × Nat)) : Bool :=
  xs.all fun x => ys.all fun y => x.2 < y.1 || y.2 < x.1

/-- The `Maybe` data is checked structurally, and a failed check makes `WellFormed` false (it fails
closed): `maybe` and `decomposable` are sorted and bounded, `composing` is sorted by `pairKey` and each
row's second code point is in `maybe`. `maybe` is disjoint from `allowed`, since `okAt` tries `allowed`
first and an overlap would bypass `maybeOk`. A non-empty `maybe` needs a non-empty `composing` and the
Hangul syllables in `decomposable`: a missing composition table would admit text, a missing `maybe`
only refuses it. This is the structure only. Whether the data is the UCD 18.0.0 data is not checked
here; fidelity rests on `make tables-check`. -/
def Tables.maybeWellFormed (T : Tables) : Bool :=
  sortedRanges T.maybe && sortedRanges T.decomposable
    && sortedRanges (T.composing.map fun r => (pairKey r.1 r.2.1, pairKey r.1 r.2.2))
    && T.composing.all (fun r => inRanges T.maybe r.1)
    && disjointRanges T.maybe T.allowed
    && (T.maybe.isEmpty || (!T.composing.isEmpty && inRanges T.decomposable 0xAC00
          && inRanges T.decomposable 0xD7A3))

/-- Every code point and class the tables hold is within the verifier's word limits: each range end and each
`composing` code point is below `0x110000`, and each canonical combining class below `256`. The verifier's trees store
them as 64-bit words, so a larger value wraps: `allowed = [(0x41, 2⁶⁴)]` would make T2 false, and a class of
`2⁶⁴ + 9`, read as `9`, would make T1 false (`S1`, ADR-0004 decision 3). Rules out such a table: T1 and T2 are stated
for the tables that pass this check, and `Tables.v1` passes it (kernel-checked). -/
def Tables.bounded (T : Tables) : Bool :=
  let cp := fun r : Nat × Nat => r.1 < 0x110000 && r.2 < 0x110000
  T.allowed.all cp && T.emojiVsBases.all cp && T.maybe.all cp && T.decomposable.all cp
    && T.joining.all (fun r => r.1 < 0x110000 && r.2.1 < 0x110000)
    && T.ccc.all (fun r => r.1 < 0x110000 && r.2.1 < 0x110000 && r.2.2 < 256)
    && T.composing.all (fun r => r.1 < 0x110000 && r.2.1 < 0x110000 && r.2.2 < 0x110000)

def Tables.WellFormed (T : Tables) : Bool :=
  sortedRanges T.allowed && sortedRanges (T.ccc.map fun r => (r.1, r.2.1))
    && sortedRanges (T.joining.map fun r => (r.1, r.2.1)) && sortedRanges T.emojiVsBases
    && T.maybeWellFormed && T.bounded

end OpenCDR.IR.Text
