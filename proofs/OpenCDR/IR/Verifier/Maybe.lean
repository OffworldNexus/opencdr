import OpenCDR.IR.Verifier.RangeTree

set_option compiler.extract_closed false

/-!
# The `NFC_Quick_Check = Maybe` rule, as the verifier evaluates it (ADR-0004 decision 9, #178)

This mirrors `maybeOk`, `Tables.composes` and `hangulComposes` of `Text.lean` on words. Two differences, both
justified inside the text predicate (`Predicate.lean`):

* **The last starter and the previous class are carried, not searched for.** `Carry` holds `ls`, the last code
  point of class 0 (`0x110000` for none), and `pk`, the class of the previous code point. Both are updated on every
  code point, the context set included, so the spec's `lastStarter` and `marksSince` are read off them. Searching
  back would cost O(k²) lookups on a run of k marks.
* **The blocking test is `pk = k`.** The spec asks whether a mark between the last starter and `C` has the class of
  `C`. The predicate checks canonical order at every code point (`pk = 0 ∨ pk ≤ k`), so the marks between the
  starter and `C` are non-decreasing, and the last of them has class `pk`: some mark between has class `k` exactly
  when `pk = k`. `marks_any_iff_head` (`Proofs/Sim/TextRules.lean`, #87) proves it from the order check, and
  `textOk_eq` carries it into T1 and T2; the verdicts are also checked on the kernel (`VerifierMaybeCases`) and on the
  committed vectors (`scripts/verifier-smoke.py`, group viii). A field that breaks the order is refused by the order
  check, whatever this test says.

The `ccc(C) = 0` branch keeps the spec's test on the previous code point, `composes p C`; it is not replaced by "a
mark before `C` is admitted", so the verdict does not depend on a table fact.
-/

namespace OpenCDR.IR.Verifier

/-- The packed key of a pair `(b, a)`: `b · 2²¹ + a`, the word form of `Tables.pairKey`. -/
def packKey (b a : UInt64) : UInt64 := b * 0x200000 + a

/-- Hangul composition (Unicode §3.12) by word arithmetic: a leading consonant and a vowel make an LV syllable;
an LV syllable and a trailing consonant make an LVT syllable. The subtraction is reached only when `0xAC00 ≤ a`. -/
def hangulComposes (a b : UInt64) : Bool :=
  (leW 0x1100 a && leW a 0x1112 && leW 0x1161 b && leW b 0x1175)
    || (leW 0xAC00 a && leW a 0xD7A3 && decide ((a - 0xAC00) % 28 = 0)
          && leW 0x11A8 b && leW b 0x11C2)

/-- `a` directly followed by `b` composes under NFC: Hangul arithmetic, or a row of `composing` at `packKey b a`. -/
def composesW (L : Lookups) (a b : UInt64) : Bool :=
  hangulComposes a b || inTree L.composing (packKey b a)

/-- The state carried from one code point to the next: `ls` is the last code point of class 0 (`0x110000` for
none), and `pk` is the class of the previous code point. -/
structure Carry where
  ls : UInt64
  pk : UInt64

/-- May the `Maybe` code point `c` stand here? `rev` is the reversed prefix, `s` the carried state, and `k` the
class of `c`. As `maybeOk` of `Text.lean`: with `k = 0`, the previous code point must not compose with `c`; with
`k > 0`, the last starter must not be decomposable, and must not compose with `c` unless a mark between them has
the class of `c` (see the header for why `pk = k` stands for that). -/
def maybeOk (L : Lookups) (rev : List UInt64) (s : Carry) (k c : UInt64) : Bool :=
  if decide (k = 0) then
    match rev with
    | p :: _ => !composesW L p c
    | [] => true
  else if decide (s.ls = 0x110000) then true
  else !inTree L.decomposable s.ls && (!composesW L s.ls c || decide (s.pk = k))

end OpenCDR.IR.Verifier
