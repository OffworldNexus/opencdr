import OpenCDR.IR.Verifier.Utf8
import OpenCDR.IR.Verifier.Maybe

set_option compiler.extract_closed false

/-!
# The metadata text predicate over the generated tables (ADR-0002 decision 5, ADR-0004 decision 9, #178)

This mirrors `Text.lean`'s position rules one-to-one (okAt, the canonical-order check, isolatesBalanced,
joinsLeft and joinsRight, the hard-deny list, and the `Maybe` rule of `Maybe.lean`); it is a second
implementation, not an independent derivation.

Every table lookup is `RangeTree.find` on the balanced trees of `Lookups` (#245), not a linear scan, and
the canonical-order check shares the one combining-class lookup of each code point (#178). The bridges in
`OrderBridge.lean`, `TreeBridge.lean` and `TreeBridgeMaybe.lean` prove that each tree answers as the list
function it replaces. `textOk_eq` (`Proofs/Sim/TextBridge.lean`, #87) closes the predicate: `textOk` over the trees
of `Lookups.ofTables T` equals `Text.textOk T` for every well-formed table and every byte list, and T1 and T2 rest on
it. The kernel cases of `VerifierCases` and `VerifierMaybeCases` check the verdicts of both readings on fixtures.
-/

namespace OpenCDR.IR.Verifier

/-- The fixed hard-deny ranges: `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of UCD 18.0.0
(fixed here, so the rule holds whatever the generated tables say). Sorted and disjoint. The context set
is dispatched before this list. -/
def hardDenyRanges : List (Nat × Nat) :=
  [(0x0000, 0x001F), (0x007F, 0x009F), (0x00AD, 0x00AD), (0x034F, 0x034F), (0x0600, 0x0605),
   (0x061C, 0x061C), (0x06DD, 0x06DD), (0x070F, 0x070F), (0x0890, 0x0891), (0x08E2, 0x08E2),
   (0x115F, 0x1160), (0x17B4, 0x17B5), (0x180B, 0x180F), (0x200B, 0x200F), (0x2028, 0x202E),
   (0x2060, 0x206F), (0x3164, 0x3164), (0xFE00, 0xFE0F), (0xFEFF, 0xFEFF), (0xFFA0, 0xFFA0),
   (0xFFF0, 0xFFFB), (0x110BD, 0x110BD), (0x110CD, 0x110CD), (0x13430, 0x1343F),
   (0x1BCA0, 0x1BCA3), (0x1D173, 0x1D17A), (0xE0000, 0xE0FFF)]

def zwj : UInt64 := 0x200D
def zwnj : UInt64 := 0x200C
def lrm : UInt64 := 0x200E
def rlm : UInt64 := 0x200F
def alm : UInt64 := 0x061C
def lri : UInt64 := 0x2066
def rli : UInt64 := 0x2067
def fsi : UInt64 := 0x2068
def pdi : UInt64 := 0x2069
def vs15 : UInt64 := 0xFE0E
def vs16 : UInt64 := 0xFE0F
/-- Canonical combining class of a virama. -/
def viramaCcc : UInt64 := 9
/-- Maximum isolate nesting inside one field (ADR-0002 decision 5). -/
def maxIsolateDepth : UInt64 := 4
/-- The joining code of a transparent code point (`T`). -/
def transparent : UInt64 := 5

def isIsolateOpen (c : UInt64) : Bool :=
  decide (c = lri) || decide (c = rli) || decide (c = fsi)

def isBidiMark (c : UInt64) : Bool :=
  decide (c = lrm) || decide (c = rlm) || decide (c = alm)

def isNoncharacter (c : UInt64) : Bool :=
  (leW 0xFDD0 c && leW c 0xFDEF) || leW 0xFFFE (c % 0x10000)

/-- Refused whatever the tables say: the hard-deny tree, the surrogates, the noncharacters and anything above
U+10FFFF. -/
def hardDeny (L : Lookups) (c : UInt64) : Bool :=
  inTree L.hardDeny c || (leW 0xD800 c && leW c 0xDFFF) || isNoncharacter c
    || leW 0x110000 c

/-- The previous code point (`rev` is reversed) is a virama. -/
def viramaBefore (L : Lookups) (rev : List UInt64) : Bool :=
  match rev with
  | p :: _ => decide (L.ccc.find p = viramaCcc)
  | [] => false

/-- The joining code of the first code point of `cs` that is not transparent, if there is one. -/
def nearestNonT (tbl : RangeTree) : List UInt64 → Option UInt64
  | [] => none
  | c :: rest =>
    if decide (tbl.find c = transparent) then nearestNonT tbl rest
    else some (tbl.find c)

/-- RFC 5892 A.1, left: skipping transparent code points, the nearest one is `L` or `D`. -/
def joinsLeft (L : Lookups) (rev : List UInt64) : Bool :=
  match nearestNonT L.joining rev with
  | some j => decide (j = 1) || decide (j = 3)
  | none => false

/-- RFC 5892 A.1, right: skipping transparent code points, the nearest one is `R` or `D`. -/
def joinsRight (L : Lookups) (after : List UInt64) : Bool :=
  match nearestNonT L.joining after with
  | some j => decide (j = 2) || decide (j = 3)
  | none => false

/-- May `c` follow `rev` (reversed) with `after` still to come? `s` is the carried state (the last starter and the
class of the previous code point), and `k` is the class of `c` (one lookup, shared with the order check). -/
def okAt (L : Lookups) (rev : List UInt64) (s : Carry) (k c : UInt64) (after : List UInt64) : Bool :=
  if decide (c = zwj) then viramaBefore L rev
  else if decide (c = zwnj) then viramaBefore L rev || (joinsLeft L rev && joinsRight L after)
  else if decide (c = vs15) || decide (c = vs16) then
    match rev with
    | p :: _ => inTree L.emojiVsBases p
    | [] => false
  else if isBidiMark c || isIsolateOpen c || decide (c = pdi) then true
  else !hardDeny L c && (inTree L.allowed c || (inTree L.maybe c && maybeOk L rev s k c))

/-- The code points one by one, with the carried state: each code point passes `okAt`, and its class is not
below the previous class unless it is 0 (canonical order, `canonicallyOrdered` of `Text.lean`). The starter and
the class are updated on every code point, the context set included. -/
def cpsOkFrom (L : Lookups) : List UInt64 → Carry → List UInt64 → Bool
  | _, _, [] => true
  | rev, s, c :: after =>
    let k := L.ccc.find c
    okAt L rev s k c after && (decide (k = 0) || leW s.pk k)
      && cpsOkFrom L (c :: rev) ⟨if decide (k = 0) then c else s.ls, k⟩ after

/-- Isolates open and close in pairs, nest at most `maxIsolateDepth` deep, and end closed. -/
def isolatesBalanced : UInt64 → List UInt64 → Bool
  | depth, [] => decide (depth = 0)
  | depth, c :: rest =>
    if isIsolateOpen c then ltW depth maxIsolateDepth && isolatesBalanced (depth + 1) rest
    else if decide (c = pdi) then ltW 0 depth && isolatesBalanced (depth - 1) rest
    else isolatesBalanced depth rest

/-- The code-point rules over a whole field: the carried-state pass, then the isolates. -/
def cpsOk (L : Lookups) (cps : List UInt64) : Bool :=
  cpsOkFrom L [] ⟨0x110000, 0⟩ cps && isolatesBalanced 0 cps

/-- The text predicate on bytes: well-formed UTF-8 whose code points pass `cpsOk`. -/
def textOk (L : Lookups) (bytes : List UInt8) : Bool :=
  match decodeUtf8 bytes with
  | some cps => cpsOk L cps
  | none => false

end OpenCDR.IR.Verifier
