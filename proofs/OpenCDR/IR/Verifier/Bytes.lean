set_option compiler.extract_closed false

/-!
# Byte reads and word arithmetic for the verifier

Offsets, counts and code points are `UInt64` words, and every walk over the window is structural on
the list, so no 16-, 32- or 64-bit value becomes a `Nat` (ADR-0004 decision 4; `AuditCases` pins
the refusal).

Two forms are not used in the verifier, for the audit's sake. `x == y` on a word resolves to a
package `BEq` instance that reads `toBitVec`, so equality is `decide (x = y)`, which reaches the
primitive `lean_uint64_dec_eq`. `x < y` and `x ≤ y` unfold to `Prop` definitions over `toBitVec`
(the audit walks every constant a term mentions, types included), so order is `ltW` and `leW`
below, built from the primitives `xor`, `and`, `or`, `sub` and `shift`.
-/

namespace OpenCDR.IR.Verifier

/-- `some ()` when `b` holds, `none` (a refusal) otherwise. -/
def need (b : Bool) : Option Unit := if b then some () else none

/-- `a < b` on words: the borrow out of the top bit of `a - b`, which is `1` exactly when `a < b`
(`¬a ∧ b`, or `¬(a ⊕ b) ∧ (a - b)`, at bit 63). Checked against `Nat` order in `Cases`. -/
def ltW (a b : UInt64) : Bool :=
  let borrow := (((a ^^^ 0xFFFFFFFFFFFFFFFF) &&& b)
    ||| (((a ^^^ b) ^^^ 0xFFFFFFFFFFFFFFFF) &&& (a - b))) >>> 63
  decide (borrow = 1)

/-- `a ≤ b` on words. -/
def leW (a b : UInt64) : Bool := !ltW b a

/-- The list without its first `n` elements (structural on the list). -/
def dropW : List UInt8 → UInt64 → List UInt8
  | [], _ => []
  | b :: bs, n => if decide (n = 0) then b :: bs else dropW bs (n - 1)

/-- Exactly the first `n` bytes, or `none` when the list is shorter. -/
def takeExact : List UInt8 → UInt64 → Option (List UInt8)
  | [], n => if decide (n = 0) then some [] else none
  | b :: bs, n => if decide (n = 0) then some [] else (takeExact bs (n - 1)).map (b :: ·)

/-- The first element of a list, if any. A local `List.head?`: the compiled verifier links no `Init`
list function (ADR-0004 decision 6), so the verifier defines the few list operations it needs. -/
def firstByte : List UInt8 → Option UInt8
  | [] => none
  | b :: _ => some b

/-- Byte equality of two lists, structural and word-by-word (no `instDecidableEq` of lists or bytes:
both are `Init` declarations the link check refuses). -/
def sameBytes : List UInt8 → List UInt8 → Bool
  | [], [] => true
  | [], _ :: _ => false
  | _ :: _, [] => false
  | a :: as, b :: bs => decide (a.toUInt64 = b.toUInt64) && sameBytes as bs

/-- The byte at offset `i`, if the list has one. -/
def byteAt (bs : List UInt8) (i : UInt64) : Option UInt64 :=
  match firstByte (dropW bs i) with
  | some b => some b.toUInt64
  | none => none

/-- Little-endian `u16` at byte offset `i`. -/
def u16At (bs : List UInt8) (i : UInt64) : Option UInt64 := do
  let lo ← byteAt bs i
  let hi ← byteAt bs (i + 1)
  pure (lo ||| (hi <<< 8))

/-- Little-endian `u32` at byte offset `i`. -/
def u32At (bs : List UInt8) (i : UInt64) : Option UInt64 := do
  let lo ← u16At bs i
  let hi ← u16At bs (i + 2)
  pure (lo ||| (hi <<< 16))

end OpenCDR.IR.Verifier
