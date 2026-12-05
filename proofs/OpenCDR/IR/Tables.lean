/-!
# Unicode tables of the text predicate (data only)

Generated from the pinned UCD (ADR-0004); the generated instance is `Tables.v1`. This module holds the
shape and the well-formedness check only, so a verifier can import it without importing the spec.
-/

namespace OpenCDR.IR.Text

inductive JoiningType where
  | U | L | R | D | C | T
  deriving DecidableEq, Repr

/-- Unicode-derived sets, as inclusive ranges sorted by their lower bound. -/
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

/-- Sorted, non-overlapping inclusive ranges: what a binary-searching verifier may assume. -/
def sortedRanges : List (Nat × Nat) → Bool
  | [] => true
  | [r] => r.1 ≤ r.2
  | r :: s :: rest => r.1 ≤ r.2 && r.2 < s.1 && sortedRanges (s :: rest)

def Tables.WellFormed (T : Tables) : Bool :=
  sortedRanges T.allowed && sortedRanges (T.ccc.map fun r => (r.1, r.2.1))
    && sortedRanges (T.joining.map fun r => (r.1, r.2.1)) && sortedRanges T.emojiVsBases

end OpenCDR.IR.Text
