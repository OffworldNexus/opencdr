import OpenCDR.IR.Tables
import OpenCDR.IR.Verifier.Predicate

/-!
# The builders of the range trees (#245)

`Lookups.ofTables T` turns each sorted table of `T` into a balanced `RangeTree`. Each builder halves
its list with `halve` (structural, two pointers) and makes the middle range the root; the words are
converted from `Nat` at node creation, so no converted copy of a table is ever built. The module is
evaluated once: `OpenCDRWasm` takes `Lookups.ofTables Tables.v1` as a closed term, so the trees are
built at module initialisation and live in the persistent region of the arena.

If the depth budget runs out, the rest of a list becomes a right chain. That keeps every table whole
(`TreeBridge.lean` proves the in-order sequence is the list) whatever the budget is.
-/

namespace OpenCDR.IR.Verifier

open OpenCDR.IR.Text (Tables JoiningType)

/-- Joining type of a table row, as a code: 0 U, 1 L, 2 R, 3 D, 4 C, 5 T. -/
def joinCode : JoiningType → UInt64
  | .U => 0
  | .L => 1
  | .R => 2
  | .D => 3
  | .C => 4
  | .T => 5

def chainPairs : List (Nat × Nat) → RangeTree
  | [] => .leaf
  | r :: rs => .node (UInt64.ofNat r.1) (UInt64.ofNat r.2) 1 .leaf (chainPairs rs)

def buildPairs : TreeDepth → List (Nat × Nat) → RangeTree
  | .z, xs => chainPairs xs
  | .s d, xs =>
    match halve xs with
    | (l, r :: rest) =>
      .node (UInt64.ofNat r.1) (UInt64.ofNat r.2) 1 (buildPairs d l) (buildPairs d rest)
    | (l, []) => chainPairs l

def chainCcc : List (Nat × Nat × Nat) → RangeTree
  | [] => .leaf
  | r :: rs => .node (UInt64.ofNat r.1) (UInt64.ofNat r.2.1) (UInt64.ofNat r.2.2) .leaf (chainCcc rs)

def buildCcc : TreeDepth → List (Nat × Nat × Nat) → RangeTree
  | .z, xs => chainCcc xs
  | .s d, xs =>
    match halve xs with
    | (l, r :: rest) =>
      .node (UInt64.ofNat r.1) (UInt64.ofNat r.2.1) (UInt64.ofNat r.2.2) (buildCcc d l)
        (buildCcc d rest)
    | (l, []) => chainCcc l

def chainJoin : List (Nat × Nat × JoiningType) → RangeTree
  | [] => .leaf
  | r :: rs => .node (UInt64.ofNat r.1) (UInt64.ofNat r.2.1) (joinCode r.2.2) .leaf (chainJoin rs)

def buildJoin : TreeDepth → List (Nat × Nat × JoiningType) → RangeTree
  | .z, xs => chainJoin xs
  | .s d, xs =>
    match halve xs with
    | (l, r :: rest) =>
      .node (UInt64.ofNat r.1) (UInt64.ofNat r.2.1) (joinCode r.2.2) (buildJoin d l)
        (buildJoin d rest)
    | (l, []) => chainJoin l

/-- Twelve halvings: 4,096 ranges, against 810 in the largest table. -/
def treeBudget : TreeDepth :=
  .s (.s (.s (.s (.s (.s (.s (.s (.s (.s (.s (.s .z)))))))))))

/-- The trees of the text predicate for the tables `T`, and of the fixed hard-deny ranges. -/
def Lookups.ofTables (T : Tables) : Lookups :=
  { allowed := buildPairs treeBudget T.allowed
    ccc := buildCcc treeBudget T.ccc
    joining := buildJoin treeBudget T.joining
    emojiVsBases := buildPairs treeBudget T.emojiVsBases
    hardDeny := buildPairs treeBudget hardDenyRanges }

end OpenCDR.IR.Verifier
