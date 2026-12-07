import OpenCDR.IR.Tables

/-!
# The metadata text predicate (IR v1, ADR-0002 decision 5 as amended by ADR-0004)

Written from the Unicode Standard (Table 3-7, UAX #9 X1-X8, UAX #15) and RFC 5892 Appendix A,
never from a verifier. Nothing here imports the verifier.

* `utf8Decode` follows Table 3-7 (well-formed UTF-8 byte sequences) row by row.
* `cpsOk` states the code-point rules position by position (it looks back and ahead freely;
  it is not a streaming automaton). NFC is canonical ordering plus `NFC_Quick_Check`: `Yes` code
  points pass, and a `Maybe` code point passes only where it cannot compose (`maybeOk`).
* The Unicode-derived sets are **data** in `Tables` (generated from the pinned UCD, exhaustively
  cross-checked against an independent library). The security-critical denials that never change
  between Unicode versions (`hardDeny`) and the context set are fixed here, so the bidi theorem
  does not depend on the generated data.
* `Bidi.xRun` is a model of the explicit-embedding rules X1-X8 of UAX #9 only, used to state
  `text_bidi_contained` (`Theorems.lean`); strong characters at a field's edge still affect neutrals
  beside it (W, N, I rules), so a consumer isolates each field.
-/

namespace OpenCDR.IR.Text

/-! ## UTF-8 (Unicode Table 3-7) -/

/-- A Unicode scalar value: a code point that is not a surrogate. -/
def IsScalar (c : Nat) : Prop := c < 0x110000 ∧ ¬ (0xD800 ≤ c ∧ c ≤ 0xDFFF)

/-- The standard encoding of one scalar value (shortest form by construction). -/
def utf8Encode (c : Nat) : List UInt8 :=
  if c < 0x80 then [UInt8.ofNat c]
  else if c < 0x800 then [UInt8.ofNat (0xC0 + c / 64), UInt8.ofNat (0x80 + c % 64)]
  else if c < 0x10000 then
    [UInt8.ofNat (0xE0 + c / 4096), UInt8.ofNat (0x80 + c / 64 % 64), UInt8.ofNat (0x80 + c % 64)]
  else
    [UInt8.ofNat (0xF0 + c / 262144), UInt8.ofNat (0x80 + c / 4096 % 64),
     UInt8.ofNat (0x80 + c / 64 % 64), UInt8.ofNat (0x80 + c % 64)]

def utf8EncodeAll (cps : List Nat) : List UInt8 := (cps.map utf8Encode).flatten

/-- `lo ≤ b ≤ hi` on a byte. -/
def byteIn (b : UInt8) (lo hi : Nat) : Bool := lo ≤ b.toNat && b.toNat ≤ hi

/-- Decoder written from Table 3-7: one branch per row of well-formed sequences. Anything else
(overlong forms, surrogates, values above U+10FFFF, stray or missing continuation bytes) is `none`. -/
def utf8Decode : List UInt8 → Option (List Nat)
  | [] => some []
  | b0 :: rest =>
    let x := b0.toNat
    if x ≤ 0x7F then (utf8Decode rest).map (x :: ·)
    else if 0xC2 ≤ x ∧ x ≤ 0xDF then
      match rest with
      | b1 :: r =>
        if byteIn b1 0x80 0xBF then (utf8Decode r).map (((x - 0xC0) * 64 + (b1.toNat - 0x80)) :: ·)
        else none
      | [] => none
    else if 0xE0 ≤ x ∧ x ≤ 0xEF then
      match rest with
      | b1 :: b2 :: r =>
        let lo := if x = 0xE0 then 0xA0 else 0x80
        let hi := if x = 0xED then 0x9F else 0xBF
        if byteIn b1 lo hi && byteIn b2 0x80 0xBF then
          (utf8Decode r).map
            (((x - 0xE0) * 4096 + (b1.toNat - 0x80) * 64 + (b2.toNat - 0x80)) :: ·)
        else none
      | _ => none
    else if 0xF0 ≤ x ∧ x ≤ 0xF4 then
      match rest with
      | b1 :: b2 :: b3 :: r =>
        let lo := if x = 0xF0 then 0x90 else 0x80
        let hi := if x = 0xF4 then 0x8F else 0xBF
        if byteIn b1 lo hi && byteIn b2 0x80 0xBF && byteIn b3 0x80 0xBF then
          (utf8Decode r).map (((x - 0xF0) * 262144 + (b1.toNat - 0x80) * 4096
            + (b2.toNat - 0x80) * 64 + (b3.toNat - 0x80)) :: ·)
        else none
      | _ => none
    else none

/-! ## Tables (data, generated from the pinned UCD; see ADR-0004 "Unicode tables") -/

def Tables.cccOf (T : Tables) (c : Nat) : Nat :=
  match T.ccc.find? (fun r => r.1 ≤ c && c ≤ r.2.1) with
  | some r => r.2.2
  | none => 0

def Tables.joiningOf (T : Tables) (c : Nat) : JoiningType :=
  match T.joining.find? (fun r => r.1 ≤ c && c ≤ r.2.1) with
  | some r => r.2.2
  | none => .U

/-! ## Fixed sets (never generated) -/

def ZWNJ : Nat := 0x200C
def ZWJ : Nat := 0x200D
def LRM : Nat := 0x200E
def RLM : Nat := 0x200F
def ALM : Nat := 0x061C
def LRI : Nat := 0x2066
def RLI : Nat := 0x2067
def FSI : Nat := 0x2068
def PDI : Nat := 0x2069
def VS15 : Nat := 0xFE0E
def VS16 : Nat := 0xFE0F
/-- The canonical combining class of a virama. -/
def VIRAMA_CCC : Nat := 9
/-- Maximum isolate nesting inside one field (pinned, ADR-0002 decision 5). -/
def MAX_ISOLATE_DEPTH : Nat := 4

def isIsolateOpen (c : Nat) : Bool := c == LRI || c == RLI || c == FSI
def isBidiMark (c : Nat) : Bool := c == LRM || c == RLM || c == ALM

def isNoncharacter (c : Nat) : Bool := (0xFDD0 ≤ c && c ≤ 0xFDEF) || c % 0x10000 ≥ 0xFFFE

/-- Refused whatever the tables say (the context set above is dispatched before this is consulted):
every code point of General Category `Cc`, `Cf`, `Zl`, `Zp` and every `Default_Ignorable_Code_Point`,
as listed in UCD 18.0.0 (`DerivedGeneralCategory.txt`, `DerivedCoreProperties.txt`). This covers
the C0 and C1 controls and every Bidi_Class B or S separator, the embeddings and overrides
LRE RLE PDF LRO RLO, default-ignorable and format characters, every variation selector, the tag
block and the Hangul fillers. The generated `allowed` table excludes them too; listing them here keeps
T5 and "no default-ignorable or format character" independent of the generator (blank-looking
characters such as U+3000 or U+2800 are neither, and pass). -/
def hardDenyRanges : List (Nat × Nat) :=
  [(0x0000, 0x001F), (0x007F, 0x009F), (0x00AD, 0x00AD), (0x034F, 0x034F), (0x0600, 0x0605),
   (0x061C, 0x061C), (0x06DD, 0x06DD), (0x070F, 0x070F), (0x0890, 0x0891), (0x08E2, 0x08E2),
   (0x115F, 0x1160), (0x17B4, 0x17B5), (0x180B, 0x180F), (0x200B, 0x200F), (0x2028, 0x202E),
   (0x2060, 0x206F), (0x3164, 0x3164), (0xFE00, 0xFE0F), (0xFEFF, 0xFEFF), (0xFFA0, 0xFFA0),
   (0xFFF0, 0xFFFB), (0x110BD, 0x110BD), (0x110CD, 0x110CD), (0x13430, 0x1343F),
   (0x1BCA0, 0x1BCA3), (0x1D173, 0x1D17A), (0xE0000, 0xE0FFF)]

/-- `hardDenyRanges`, surrogates, noncharacters and anything above U+10FFFF. -/
def hardDeny (c : Nat) : Bool :=
  inRanges hardDenyRanges c || (0xD800 ≤ c && c ≤ 0xDFFF) || isNoncharacter c || c ≥ 0x110000

/-! ## The code-point rules, stated position by position -/

/-- RFC 5892 A.1 left context: skipping `T`, the nearest code point before is `L` or `D`. -/
def joinsLeft (T : Tables) (revBefore : List Nat) : Bool :=
  match (revBefore.dropWhile fun c => T.joiningOf c == .T).head? with
  | some c => T.joiningOf c == .L || T.joiningOf c == .D
  | none => false

/-- RFC 5892 A.1 right context: skipping `T`, the nearest code point after is `R` or `D`. -/
def joinsRight (T : Tables) (after : List Nat) : Bool :=
  match (after.dropWhile fun c => T.joiningOf c == .T).head? with
  | some c => T.joiningOf c == .R || T.joiningOf c == .D
  | none => false

def viramaBefore (T : Tables) (revBefore : List Nat) : Bool :=
  match revBefore.head? with
  | some p => T.cccOf p == VIRAMA_CCC
  | none => false

/-! ## `NFC_Quick_Check = Maybe` (UAX #15; ADR-0004 decision 9, amended by #178) -/

/-- Hangul syllable composition (Unicode §3.12), by arithmetic: a leading consonant and a vowel make
an LV syllable; an LV syllable and a trailing consonant make an LVT syllable. -/
def hangulComposes (a b : Nat) : Bool :=
  (0x1100 ≤ a && a ≤ 0x1112 && 0x1161 ≤ b && b ≤ 0x1175)
    || (0xAC00 ≤ a && a ≤ 0xD7A3 && (a - 0xAC00) % 28 == 0 && 0x11A8 ≤ b && b ≤ 0x11C2)

/-- `a` directly followed by `b` composes under NFC: Hangul arithmetic, or a row of `T.composing`
(which leaves out a mark `b` after a decomposable `a`; `maybeOk` never asks for that pair). -/
def Tables.composes (T : Tables) (a b : Nat) : Bool :=
  hangulComposes a b || T.composing.any fun r => r.1 == b && r.2.1 ≤ a && a ≤ r.2.2

/-- The last starter before a position (`revBefore` is reversed): the nearest code point of
combining class 0, if there is one. -/
def lastStarter (T : Tables) (revBefore : List Nat) : Option Nat :=
  (revBefore.dropWhile fun p => T.cccOf p != 0).head?

/-- The marks between the last starter and the position (all of `revBefore` without a starter). -/
def marksSince (T : Tables) (revBefore : List Nat) : List Nat :=
  revBefore.takeWhile fun p => T.cccOf p != 0

/-- May the `Maybe` code point `c` follow `revBefore` (reversed)? Only where NFC cannot compose it:
* `ccc c = 0`: the previous code point and `c` do not compose (a mark before `c` never composes
  with it, and blocks it).
* `ccc c > 0`: there is no starter before `c`; or the last starter has no canonical decomposition
  and either does not compose with `c`, or a mark between them has the class of `c` and so blocks
  it. A decomposable last starter refuses `c`: its own marks would reorder around `c` under NFD.
  That is the one doubtful case, refused rather than decided (`é` U+0301 is NFC and is refused).

With canonical ordering (`canonicallyOrdered`), every code point accepted here is unchanged by NFC;
`tools/tests/tables_exhaustive.py` checks the composing pairs against an independent normaliser. No test runs the
triples of this rule; the committed vectors judge streams of up to five tokens (`scripts/verifier-smoke.py`). -/
def maybeOk (T : Tables) (revBefore : List Nat) (c : Nat) : Bool :=
  if T.cccOf c == 0 then
    match revBefore.head? with
    | some p => !T.composes p c
    | none => true
  else
    match lastStarter T revBefore with
    | some s => !inRanges T.decomposable s
        && (!T.composes s c || (marksSince T revBefore).any fun m => T.cccOf m == T.cccOf c)
    | none => true

/-- Whether code point `c` may stand between `revBefore` (reversed) and `after`. -/
def okAt (T : Tables) (revBefore : List Nat) (c : Nat) (after : List Nat) : Bool :=
  if c == ZWJ then viramaBefore T revBefore
  else if c == ZWNJ then viramaBefore T revBefore || (joinsLeft T revBefore && joinsRight T after)
  else if c == VS15 || c == VS16 then
    match revBefore.head? with
    | some p => inRanges T.emojiVsBases p
    | none => false
  else if isBidiMark c || isIsolateOpen c || c == PDI then true
  else !hardDeny c && (inRanges T.allowed c || (inRanges T.maybe c && maybeOk T revBefore c))

def allOkAt (T : Tables) : List Nat → List Nat → Bool
  | _, [] => true
  | revBefore, c :: after => okAt T revBefore c after && allOkAt T (c :: revBefore) after

/-- Canonical ordering: a non-starter never follows a code point of higher combining class. -/
def canonicallyOrdered (T : Tables) : Nat → List Nat → Bool
  | _, [] => true
  | prev, c :: rest => (T.cccOf c == 0 || prev ≤ T.cccOf c) && canonicallyOrdered T (T.cccOf c) rest

/-- Isolate structure: every LRI/RLI/FSI is closed by a PDI later in the same string, every PDI
closes one, and nesting never exceeds `MAX_ISOLATE_DEPTH`. -/
def isolatesBalanced : Nat → List Nat → Bool
  | depth, [] => depth == 0
  | depth, c :: rest =>
    if isIsolateOpen c then depth + 1 ≤ MAX_ISOLATE_DEPTH && isolatesBalanced (depth + 1) rest
    else if c == PDI then depth > 0 && isolatesBalanced (depth - 1) rest
    else isolatesBalanced depth rest

def cpsOk (T : Tables) (cps : List Nat) : Bool :=
  allOkAt T [] cps && canonicallyOrdered T 0 cps && isolatesBalanced 0 cps

/-- The text predicate on bytes: well-formed UTF-8 whose code points satisfy `cpsOk`. -/
def textOk (T : Tables) (bytes : List UInt8) : Bool :=
  match utf8Decode bytes with
  | some cps => cpsOk T cps
  | none => false

/-! ## UAX #9 explicit embedding model (X1-X8), for stating containment only -/

namespace Bidi

/-- UAX #9 `max_depth`. -/
def MAX_DEPTH : Nat := 125

structure Entry where
  level : Nat
  /-- `none` neutral, `some true` RTL override, `some false` LTR override. -/
  override : Option Bool
  isolate : Bool
  deriving DecidableEq, Repr

/-- The directional status stack and the three counters of X1. -/
structure XState where
  stack : List Entry
  overflowIsolate : Nat
  overflowEmbedding : Nat
  validIsolate : Nat
  deriving DecidableEq, Repr

def XState.init (paragraphLevel : Nat) : XState := ⟨[⟨paragraphLevel, none, false⟩], 0, 0, 0⟩

def XState.level (s : XState) : Nat := (s.stack.head?.map (·.level)).getD 0

def leastOdd (l : Nat) : Nat := if l % 2 = 0 then l + 1 else l + 2
def leastEven (l : Nat) : Nat := if l % 2 = 0 then l + 2 else l + 1

/-- The level an embedding or isolate initiator would open. -/
def nextLevel (s : XState) (rtl : Bool) : Nat := if rtl then leastOdd s.level else leastEven s.level

/-- X2-X5: RLE, LRE, RLO, LRO. -/
def pushEmbedding (s : XState) (rtl : Bool) (override : Option Bool) : XState :=
  if nextLevel s rtl ≤ MAX_DEPTH && s.overflowIsolate == 0 && s.overflowEmbedding == 0 then
    { s with stack := ⟨nextLevel s rtl, override, false⟩ :: s.stack }
  else if s.overflowIsolate == 0 then { s with overflowEmbedding := s.overflowEmbedding + 1 }
  else s

/-- X5a-X5c: RLI, LRI, and FSI once its direction is resolved. -/
def pushIsolate (s : XState) (rtl : Bool) : XState :=
  if nextLevel s rtl ≤ MAX_DEPTH && s.overflowIsolate == 0 && s.overflowEmbedding == 0 then
    { s with stack := ⟨nextLevel s rtl, none, true⟩ :: s.stack, validIsolate := s.validIsolate + 1 }
  else { s with overflowIsolate := s.overflowIsolate + 1 }

def popThroughIsolate : List Entry → List Entry
  | [] => []
  | e :: rest => if e.isolate then rest else popThroughIsolate rest

/-- X6a: PDI. -/
def popIsolate (s : XState) : XState :=
  if s.overflowIsolate > 0 then { s with overflowIsolate := s.overflowIsolate - 1 }
  else if s.validIsolate == 0 then s
  else { s with stack := popThroughIsolate s.stack, overflowEmbedding := 0,
                validIsolate := s.validIsolate - 1 }

/-- X7: PDF. -/
def popEmbedding (s : XState) : XState :=
  if s.overflowIsolate > 0 then s
  else if s.overflowEmbedding > 0 then { s with overflowEmbedding := s.overflowEmbedding - 1 }
  else match s.stack with
    | e :: rest@(_ :: _) => if e.isolate then s else { s with stack := rest }
    | _ => s

/-- Bidi_Class B: X8 ends every embedding and isolate. -/
def isParagraphSeparator (c : Nat) : Bool :=
  c == 0x0A || c == 0x0D || (0x1C ≤ c && c ≤ 0x1E) || c == 0x85 || c == 0x2029

/-- One code point through X2-X8. `fsiRtl rest` resolves an FSI from the text after it (P2-P3). -/
def xStep (fsiRtl : List Nat → Bool) (s : XState) (c : Nat) (rest : List Nat) : XState :=
  if c == 0x202B then pushEmbedding s true none
  else if c == 0x202A then pushEmbedding s false none
  else if c == 0x202E then pushEmbedding s true (some true)
  else if c == 0x202D then pushEmbedding s false (some false)
  else if c == RLI then pushIsolate s true
  else if c == LRI then pushIsolate s false
  else if c == FSI then pushIsolate s (fsiRtl rest)
  else if c == PDI then popIsolate s
  else if c == 0x202C then popEmbedding s
  else if isParagraphSeparator c then ⟨s.stack.getLast?.toList, 0, 0, 0⟩
  else s

def xRun (fsiRtl : List Nat → Bool) : XState → List Nat → XState
  | s, [] => s
  | s, c :: rest => xRun fsiRtl (xStep fsiRtl s c rest) rest

end Bidi

end OpenCDR.IR.Text
