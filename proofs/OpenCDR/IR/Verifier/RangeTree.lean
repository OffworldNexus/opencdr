import OpenCDR.IR.Verifier.Bytes

set_option compiler.extract_closed false

/-!
# The range tree: a balanced constructor tree for the sorted tables (#245, #178)

The text predicate looks code points up in sorted lists of inclusive ranges: `allowed`, `ccc`, `joining`,
`emojiVsBases`, the fixed hard-deny list, and (#178) `maybe`, `decomposable` and `composing`. A linear scan
compares every range before the one that holds the key. `RangeTree` holds the same ranges as a balanced
binary search tree. `RangeTree.find` recurses structurally on the tree, so a lookup costs one comparison pair
per level.

Only constructors and `UInt64` words are used: no `Array`, no `Nat` index arithmetic, no well-founded
recursion, no `Init` list function (the link check refuses one). One builder, `fill`, serves every tree through
a projection from the table's rows to `(lo, hi, value)`; it is `@[specialize]`, so the compiled module calls it
with the projection inlined and holds no closure. `OrderBridge.lean` and `TreeBridge.lean` prove that each tree
answers as the list function it replaces.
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

/-- Whether `c` is in the tree `t` (its ranges carry `1`). -/
def inTree (t : RangeTree) (c : UInt64) : Bool :=
  decide (t.find c = 1)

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
  /-- `NFC_Quick_Check = Maybe` code points: each range carries `1` (#178). -/
  maybe : RangeTree
  /-- Starters with a canonical decomposition, and Hangul syllables: each range carries `1` (#178). -/
  decomposable : RangeTree
  /-- Composing pairs as key ranges `pairKey b aLo .. pairKey b aHi`, each carrying `1` (#178). -/
  composing : RangeTree

/-- The number of halvings the builder may make. Twelve levels hold 4,095 ranges; the largest table holds 810.
With a smaller budget, the ranges that do not fit become a right chain (`build`), so a table stays whole. -/
inductive TreeDepth where
  | z
  | s (d : TreeDepth)

/-- Fills a tree in order, from a list of rows: the left subtree takes the first rows, the root the next row,
and the right subtree the rest. It returns the rows it did not place (none unless the budget runs out). The
projection `proj` gives each row's `(lo, hi, value)`; `@[specialize]` makes the compiled code call it inline. -/
@[specialize]
def fill {α : Type} (proj : α → UInt64 × UInt64 × UInt64) :
    TreeDepth → List α → RangeTree × List α
  | .z, xs => (.leaf, xs)
  | .s d, xs =>
    match fill proj d xs with
    | (left, []) => (left, [])
    | (left, x :: more) =>
      match fill proj d more with
      | (right, rest) =>
        match proj x with
        | (lo, hi, v) => (.node lo hi v left right, rest)

/-- The rows as a right chain: the fallback for rows the budget did not place (structural on the list). -/
@[specialize]
def chain {α : Type} (proj : α → UInt64 × UInt64 × UInt64) : List α → RangeTree
  | [] => .leaf
  | x :: xs =>
    match proj x with
    | (lo, hi, v) => .node lo hi v .leaf (chain proj xs)

/-- The tree of a table: `fill` within the budget; any rows left over become a right chain under a new root. -/
@[specialize]
def build {α : Type} (proj : α → UInt64 × UInt64 × UInt64) (d : TreeDepth) (xs : List α) :
    RangeTree :=
  match fill proj d xs with
  | (t, []) => t
  | (t, x :: more) =>
    match proj x with
    | (lo, hi, v) => .node lo hi v t (chain proj more)

end OpenCDR.IR.Verifier
