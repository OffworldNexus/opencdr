import OpenCDR.IR.Tables
import OpenCDR.IR.Verifier.Utf8

/-!
# The metadata text predicate over the generated tables (ADR-0002 decision 5, ADR-0004 decision 9)

This mirrors `Text.lean`'s position rules one-to-one (okAt, allOkAt, canonicallyOrdered,
isolatesBalanced, joinsLeft and joinsRight, and the hard-deny list); it is a second implementation,
not an independent derivation. Equality is not assumed: the verifier's constants and the `hardDeny`
verdict over every code point are checked against `Text.lean` in `VerifierCases`, and the verdicts
of the two readings are compared on each case. Table lookups stop at the first range that starts
above the code point: sound because `Tables.WellFormed` makes every table sorted and non-overlapping
(the `hardDeny` list is scanned in full: it is a fixed constant and need not be sorted).
-/

namespace OpenCDR.IR.Verifier

open OpenCDR.IR.Text (Tables JoiningType)

/-- Sorted, non-overlapping ranges: stop at the first range that starts above `c`. -/
def inSorted : List (Nat × Nat) → UInt64 → Bool
  | [], _ => false
  | r :: rs, c =>
    if ltW c (UInt64.ofNat r.1) then false
    else if leW c (UInt64.ofNat r.2) then true
    else inSorted rs c

/-- Any range of an unsorted list (the fixed hard-deny list). -/
def inAny : List (Nat × Nat) → UInt64 → Bool
  | [], _ => false
  | r :: rs, c =>
    (leW (UInt64.ofNat r.1) c && leW c (UInt64.ofNat r.2)) || inAny rs c

/-- Canonical combining class of `c` (`0` when no range holds it). -/
def cccOf : List (Nat × Nat × Nat) → UInt64 → UInt64
  | [], _ => 0
  | r :: rs, c =>
    if ltW c (UInt64.ofNat r.1) then 0
    else if leW c (UInt64.ofNat r.2.1) then UInt64.ofNat r.2.2
    else cccOf rs c

/-- Joining type of a table row, as a code: 0 U, 1 L, 2 R, 3 D, 4 C, 5 T. -/
def joinCode : JoiningType → UInt64
  | .U => 0
  | .L => 1
  | .R => 2
  | .D => 3
  | .C => 4
  | .T => 5

/-- Joining type of `c` as a code (`0`, U, when no row holds it). -/
def joiningOf : List (Nat × Nat × JoiningType) → UInt64 → UInt64
  | [], _ => 0
  | r :: rs, c =>
    if ltW c (UInt64.ofNat r.1) then 0
    else if leW c (UInt64.ofNat r.2.1) then joinCode r.2.2
    else joiningOf rs c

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

/-- Every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of UCD 18.0.0 (fixed here, so the
rule holds whatever the generated tables say). The context set is dispatched before this list. -/
def hardDenyRanges : List (Nat × Nat) :=
  [(0x0000, 0x001F), (0x007F, 0x009F), (0x00AD, 0x00AD), (0x034F, 0x034F), (0x0600, 0x0605),
   (0x061C, 0x061C), (0x06DD, 0x06DD), (0x070F, 0x070F), (0x0890, 0x0891), (0x08E2, 0x08E2),
   (0x115F, 0x1160), (0x17B4, 0x17B5), (0x180B, 0x180F), (0x200B, 0x200F), (0x2028, 0x202E),
   (0x2060, 0x206F), (0x3164, 0x3164), (0xFE00, 0xFE0F), (0xFEFF, 0xFEFF), (0xFFA0, 0xFFA0),
   (0xFFF0, 0xFFFB), (0x110BD, 0x110BD), (0x110CD, 0x110CD), (0x13430, 0x1343F),
   (0x1BCA0, 0x1BCA3), (0x1D173, 0x1D17A), (0xE0000, 0xE0FFF)]

def isNoncharacter (c : UInt64) : Bool :=
  (leW 0xFDD0 c && leW c 0xFDEF) || leW 0xFFFE (c % 0x10000)

def hardDeny (c : UInt64) : Bool :=
  inAny hardDenyRanges c || (leW 0xD800 c && leW c 0xDFFF) || isNoncharacter c
    || leW 0x110000 c

/-- The previous code point (`rev` is reversed) is a virama. -/
def viramaBefore (T : Tables) (rev : List UInt64) : Bool :=
  match rev with
  | p :: _ => decide (cccOf T.ccc p = viramaCcc)
  | [] => false

/-- The joining code of the first code point of `cs` that is not transparent, if there is one. A
local `dropWhile` and `head?` (see `Bytes.firstByte`). -/
def nearestNonT (tbl : List (Nat × Nat × JoiningType)) : List UInt64 → Option UInt64
  | [] => none
  | c :: rest =>
    if decide (joiningOf tbl c = transparent) then nearestNonT tbl rest
    else some (joiningOf tbl c)

/-- RFC 5892 A.1, left: skipping transparent code points, the nearest one is `L` or `D`. -/
def joinsLeft (T : Tables) (rev : List UInt64) : Bool :=
  match nearestNonT T.joining rev with
  | some j => decide (j = 1) || decide (j = 3)
  | none => false

/-- RFC 5892 A.1, right: skipping transparent code points, the nearest one is `R` or `D`. -/
def joinsRight (T : Tables) (after : List UInt64) : Bool :=
  match nearestNonT T.joining after with
  | some j => decide (j = 2) || decide (j = 3)
  | none => false

/-- May `c` follow `rev` (reversed) with `after` still to come? -/
def okAt (T : Tables) (rev : List UInt64) (c : UInt64) (after : List UInt64) : Bool :=
  if decide (c = zwj) then viramaBefore T rev
  else if decide (c = zwnj) then viramaBefore T rev || (joinsLeft T rev && joinsRight T after)
  else if decide (c = vs15) || decide (c = vs16) then
    match rev with
    | p :: _ => inSorted T.emojiVsBases p
    | [] => false
  else if isBidiMark c || isIsolateOpen c || decide (c = pdi) then true
  else !hardDeny c && inSorted T.allowed c

def allOkAt (T : Tables) : List UInt64 → List UInt64 → Bool
  | _, [] => true
  | rev, c :: after => okAt T rev c after && allOkAt T (c :: rev) after

/-- Canonical ordering: a mark never follows a mark of a higher combining class. -/
def canonicallyOrdered (T : Tables) : UInt64 → List UInt64 → Bool
  | _, [] => true
  | prev, c :: rest =>
    let k := cccOf T.ccc c
    (decide (k = 0) || leW prev k) && canonicallyOrdered T k rest

/-- Isolates open and close in pairs, nest at most `maxIsolateDepth` deep, and end closed. -/
def isolatesBalanced : UInt64 → List UInt64 → Bool
  | depth, [] => decide (depth = 0)
  | depth, c :: rest =>
    if isIsolateOpen c then ltW depth maxIsolateDepth && isolatesBalanced (depth + 1) rest
    else if decide (c = pdi) then ltW 0 depth && isolatesBalanced (depth - 1) rest
    else isolatesBalanced depth rest

def cpsOk (T : Tables) (cps : List UInt64) : Bool :=
  allOkAt T [] cps && canonicallyOrdered T 0 cps && isolatesBalanced 0 cps

/-- The text predicate on bytes: well-formed UTF-8 whose code points pass `cpsOk`. -/
def textOk (T : Tables) (bytes : List UInt8) : Bool :=
  match decodeUtf8 bytes with
  | some cps => cpsOk T cps
  | none => false

end OpenCDR.IR.Verifier
