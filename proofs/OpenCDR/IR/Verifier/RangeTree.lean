import OpenCDR.IR.Verifier.Bytes

/-!
# The range tree: a balanced constructor tree for the sorted tables (#245)

The text predicate looks code points up in four sorted lists of inclusive ranges (`allowed`, `ccc`,
`joining`, `emojiVsBases`) and in the fixed hard-deny list. A linear scan compares every range before
the one that holds the code point. `RangeTree` holds the same ranges as a balanced binary search tree.
`RangeTree.find` recurses structurally on the tree, so a lookup costs one comparison pair per level.

Only constructors and `UInt64` words are used: no `Array`, no `Nat` index arithmetic, no well-founded
recursion, no `Init` list function (the link check refuses one). The builders live in `Lookups.lean`
and run once, as closed terms of the module. `TreeBridge.lean` proves, for each tree, that it answers
as the list function it replaces.
-/

namespace OpenCDR.IR.Verifier

/-- A balanced binary search tree of disjoint inclusive ranges `[lo, hi]`, each carrying a word `v`.
The in-order sequence of its nodes is sorted by `lo`. -/
inductive RangeTree where
  | leaf
  | node (lo hi v : UInt64) (left right : RangeTree)

/-- The word `v` of the range that holds `c`, or `0` when no range does. -/
def RangeTree.find : RangeTree → UInt64 → UInt64
  | .leaf, _ => 0
  | .node lo hi v l r, c =>
    if ltW c lo then l.find c
    else if leW c hi then v
    else r.find c

/-- The trees of the text predicate, built once from the tables (`Lookups.ofTables`). -/
structure Lookups where
  /-- Allowed code points: each range carries `1`. -/
  allowed : RangeTree
  /-- Non-zero canonical combining classes: each range carries its class. -/
  ccc : RangeTree
  /-- Joining types as codes (`Lookups.joinCode`): each range carries its code. -/
  joining : RangeTree
  /-- Emoji variation bases: each range carries `1`. -/
  emojiVsBases : RangeTree
  /-- The fixed hard-deny ranges (`Predicate.hardDenyRanges`): each range carries `1`. -/
  hardDeny : RangeTree

/-- The number of halvings the builder may make. Twelve cover 4,096 ranges; the largest table holds
810. A tree built within the budget is balanced; past it the builder falls back to a chain, which is
still correct. -/
inductive TreeDepth where
  | z
  | s (d : TreeDepth)

/-- The elements of `xs` reversed, onto `acc`. Structural; `List.reverse` is an `Init` function. -/
def revOnto : List α → List α → List α
  | [], acc => acc
  | x :: xs, acc => revOnto xs (x :: acc)

/-- Two pointers: `fast` moves two elements for each one that `rest` gives up to `acc`. When `fast` runs
out, `acc` holds the first `⌊n/2⌋` elements and `rest` the others. Structural on `fast`. -/
def halveAux : List α → List α → List α → List α × List α
  | [], acc, rest => (revOnto acc [], rest)
  | [_], acc, rest => (revOnto acc [], rest)
  | _ :: _ :: fs, acc, x :: rest => halveAux fs (x :: acc) rest
  | _ :: _ :: _, acc, [] => (revOnto acc [], [])

/-- Splits `xs` into its first `⌊n/2⌋` elements and the rest (whose head is the middle element). -/
def halve (xs : List α) : List α × List α :=
  halveAux xs [] xs

end OpenCDR.IR.Verifier
