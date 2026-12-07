import OpenCDR.Verifier
import OpenCDR.IR.Cases

/-!
# The shipped verifier against the spec on the `Maybe` rule (ADR-0004 decision 9, amended by #178)

Every check here is a kernel evaluation (`decide +kernel`) that puts the shipped verifier's verdict next to the spec's
(`Text.textOk`), on the same bytes:

1. **The `nfcFixture` cases of `OpenCDR.IR.Cases`.** The block below is generated from `Cases.lean` by a `sed` over its
   `example : nfc [...] = b` lines (so the list cannot drift), plus the `hardDenyFirstFixture` case. Each pair states the
   verdict the case states, for the verifier and for the spec.
2. **Bounded equivalence.** Every list of one to three code points over a twelve-code-point alphabet (1,884 lists) gets
   the same verdict from both. Both verdicts occur (1,171 accepted, 713 refused), so the check is not vacuous.

The mutation check of the rule (ir-proofs.md section 3.1) is not a case in this file. Five mutants of the verifier's
source (M1-M5) were applied one at a time in a scratch copy, and `lake build OpenCDR.IR.VerifierMaybeCases` failed on
each, with the killing lines in part 1 above; the results are in the design doc. The mutants are not written here, so
nothing in this file re-transcribes the rule to pass a mistake.

The verifier side reads `Lookups.ofTables T`, the trees of `Verifier/Lookups.lean`; the bridges of `TreeBridge.lean` and
`TreeBridgeMaybe.lean` give the lookups, and this file checks the whole predicate on words. This is a finite check of
the verifier against the spec; the general statement is #87's (T1 and T2). The committed vectors (`scripts/verifier-smoke.py`,
group viii) add 3,000 streams with context code points, judged by the in-tree UCD reference.
-/

namespace OpenCDR.IR.VerifierMaybeCases

open OpenCDR.IR OpenCDR.IR.Cases OpenCDR.IR.Text

set_option maxRecDepth 20000

/-! ## The verifier and the spec on one input -/

/-- The lookups the shipped verifier reads for `nfcFixture` and for `hardDenyFirstFixture`, built once. -/
def nfcL : OpenCDR.IR.Verifier.Lookups := OpenCDR.IR.Verifier.Lookups.ofTables nfcFixture
def firstL : OpenCDR.IR.Verifier.Lookups := OpenCDR.IR.Verifier.Lookups.ofTables hardDenyFirstFixture

/-- The verifier's verdict and the spec's `nfc` on one code point list. -/
def verdictNfc (cps : List Nat) : Bool × Bool :=
  (OpenCDR.IR.Verifier.textOk nfcL (utf8EncodeAll cps), nfc cps)

/-! ## 1. The `nfcFixture` cases of `Cases.lean`, run through the verifier (generated block) -/

example : verdictNfc [0x0995, 0x09BE] = (true, true) := by decide +kernel
example : verdictNfc [0x0B95, 0x0BBE] = (true, true) := by decide +kernel
example : verdictNfc [0x0D15, 0x0D3E] = (true, true) := by decide +kernel
example : verdictNfc [0x0B15, 0x0B3E] = (true, true) := by decide +kernel
example : verdictNfc [0x0C95, 0x0CC2] = (true, true) := by decide +kernel
example : verdictNfc [0x0C15, 0x0C56] = (true, true) := by decide +kernel
example : verdictNfc [0x0D9A, 0x0DCA] = (true, true) := by decide +kernel
example : verdictNfc [0x0D9A, 0x0DCA, ZWJ, 0x0DBB] = (true, true) := by decide +kernel
example : verdictNfc [0x0915, 0x093C] = (true, true) := by decide +kernel
example : verdictNfc [0x71, 0x0301] = (true, true) := by decide +kernel
example : verdictNfc [0x71, 0x0301, 0x0301] = (true, true) := by decide +kernel
example : verdictNfc [0x0301, 0x61] = (true, true) := by decide +kernel
example : verdictNfc [0x65, 0x0316, 0x0323] = (true, true) := by decide +kernel
example : verdictNfc [0xAC01, 0x11A8] = (true, true) := by decide +kernel
example : verdictNfc [0x16100, 0x16121] = (true, true) := by decide +kernel
example : verdictNfc [0x09C7, 0x0316, 0x09BE] = (true, true) := by decide +kernel
example : verdictNfc [0xE9, LRM, 0x0301] = (true, true) := by decide +kernel
example : verdictNfc [0x0316, 0x0301] = (true, true) := by decide +kernel
example : verdictNfc [0x65, 0x0301] = (false, false) := by decide +kernel
example : verdictNfc [0x0928, 0x093C] = (false, false) := by decide +kernel
example : verdictNfc [0x09C7, 0x09BE] = (false, false) := by decide +kernel
example : verdictNfc [0x0B47, 0x0B3E] = (false, false) := by decide +kernel
example : verdictNfc [0x0BC7, 0x0BBE] = (false, false) := by decide +kernel
example : verdictNfc [0x0C46, 0x0C56] = (false, false) := by decide +kernel
example : verdictNfc [0x0CC6, 0x0CC2] = (false, false) := by decide +kernel
example : verdictNfc [0x0DD9, 0x0DCA] = (false, false) := by decide +kernel
example : verdictNfc [0x1100, 0x1161] = (false, false) := by decide +kernel
example : verdictNfc [0xAC00, 0x11A8] = (false, false) := by decide +kernel
example : verdictNfc [0x1611E, 0x16121] = (false, false) := by decide +kernel
example : verdictNfc [0xE9, 0x0323] = (false, false) := by decide +kernel
example : verdictNfc [0xE9, 0x0301] = (false, false) := by decide +kernel
example : verdictNfc [0xE9, 0x0316, 0x0323] = (false, false) := by decide +kernel
example : verdictNfc [0x65, 0x0316, 0x0301] = (false, false) := by decide +kernel
example : verdictNfc [0xAC00, 0x0301] = (false, false) := by decide +kernel
example : verdictNfc [0x71, 0x0301, 0x0323] = (false, false) := by decide +kernel

example : OpenCDR.IR.Verifier.textOk firstL (utf8EncodeAll [0x202E]) = false := by decide +kernel
example : (OpenCDR.IR.Verifier.textOk firstL (utf8EncodeAll [0x202E]),
    OpenCDR.IR.Text.textOk hardDenyFirstFixture (utf8EncodeAll [0x202E])) = (false, false) := by
  decide +kernel

/-! ## 2. Bounded equivalence: every list of one to three code points over twelve code points -/

/-- The alphabet: space, `a`, `e`, é, a Hangul LV syllable, and the marks and context code points the rule
reads (U+0316, U+09BE, U+0301, U+0323, U+093C), ZWJ and LRM. -/
def alphabet : List Nat :=
  [0x20, 0x61, 0x65, 0xE9, 0xAC00, 0x0316, 0x09BE, 0x0301, 0x0323, 0x093C, 0x200D, 0x200E]

/-- The lists of length one to three over `alphabet`: 12 + 144 + 1,728 = 1,884. -/
def boundedLists : List (List Nat) :=
  alphabet.map (fun a => [a])
    ++ alphabet.flatMap (fun a => alphabet.map fun b => [a, b])
    ++ alphabet.flatMap (fun a => alphabet.flatMap fun b => alphabet.map fun c => [a, b, c])

example : boundedLists.length = 1884 := by decide +kernel

example : boundedLists.all (fun cps => let v := verdictNfc cps; v.1 == v.2) = true := by
  decide +kernel

-- Non-vacuity: the bounded lists include accepted and refused ones, in the counts pinned here (1,171 + 713).
example : (boundedLists.filter (fun cps => nfc cps)).length = 1171 := by decide +kernel
example : (boundedLists.filter (fun cps => !nfc cps)).length = 713 := by decide +kernel

end OpenCDR.IR.VerifierMaybeCases
