import OpenCDR.IR.Tables
import OpenCDR.IR.Verifier.Predicate

set_option compiler.extract_closed false

/-!
# The builders of the range trees (#245, #178)

`Lookups.ofTables T` turns each table of `T` (and the fixed hard-deny list) into a balanced `RangeTree`, with
one builder, `build` (`RangeTree.lean`), and one projection per row shape. The projections give the words the
tree stores: a pair `(lo, hi)` carries `1`; a class row carries its class; a joining row carries its code;
a `composing` row `(b, aLo, aHi)` becomes the key range `packKey b aLo .. packKey b aHi`, carrying `1`.

The runtime does not build these trees from the lists: `OpenCDRWasm` reads `Lookups.v1`, the literal constructor
terms of `Tables/V1Trees.lean`, which `AuditCases` proves equal to `Lookups.ofTables Tables.v1`. The terms are built at
module initialisation (closed terms are not extracted as static data; see the header of `Tables/V1Trees.lean`). If a table ever exceeded the depth budget, its excess rows would become a
right chain, so the table stays whole; `TreeBridge.lean` and `AuditCases.lean` prove that no table of `Tables.v1`
does.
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

/-- The word a present range carries: `1`. Named and not inlined, so the row is not a literal (see `Abi.zeroWord`). -/
@[noinline] def present : UInt64 := 1

/-- A pair row `(lo, hi)`: the range carries `1`. -/
def projPair (r : Nat × Nat) : UInt64 × UInt64 × UInt64 :=
  (UInt64.ofNat r.1, UInt64.ofNat r.2, present)

/-- A combining-class row `(lo, hi, ccc)`. -/
def projCcc (r : Nat × Nat × Nat) : UInt64 × UInt64 × UInt64 :=
  (UInt64.ofNat r.1, UInt64.ofNat r.2.1, UInt64.ofNat r.2.2)

/-- A joining row `(lo, hi, type)`: the range carries the type's code. -/
def projJoin (r : Nat × Nat × JoiningType) : UInt64 × UInt64 × UInt64 :=
  (UInt64.ofNat r.1, UInt64.ofNat r.2.1, joinCode r.2.2)

/-- A `composing` row `(b, aLo, aHi)`: the key range of the pairs `(a, b)`, carrying `1`. -/
def projComposing (r : Nat × Nat × Nat) : UInt64 × UInt64 × UInt64 :=
  (packKey (UInt64.ofNat r.1) (UInt64.ofNat r.2.1), packKey (UInt64.ofNat r.1) (UInt64.ofNat r.2.2), present)

/-- Twelve levels: the budget for the depth of every tree (4,095 ranges). The largest table, `allowed` with 810
ranges, needs ten levels, so the budget holds every table with room to spare. -/
def treeBudget : TreeDepth :=
  .s (.s (.s (.s (.s (.s (.s (.s (.s (.s (.s (.s .z)))))))))))

/-- The trees of the text predicate for the tables `T` (and the fixed hard-deny list). -/
def Lookups.ofTables (T : Tables) : Lookups :=
  { allowed := build projPair treeBudget T.allowed
    ccc := build projCcc treeBudget T.ccc
    joining := build projJoin treeBudget T.joining
    emojiVsBases := build projPair treeBudget T.emojiVsBases
    hardDeny := build projPair treeBudget hardDenyRanges
    maybe := build projPair treeBudget T.maybe
    decomposable := build projPair treeBudget T.decomposable
    composing := build projComposing treeBudget T.composing }

end OpenCDR.IR.Verifier
