import OpenCDR.IR.VerifierCases

/-!
# The metadata field mask on the kernel (#181): bit `id − 1`, the mode agreement, the reserved bits

Split from `VerifierCases` to keep that file under 500 lines (the cases and helpers it uses are
there: `verdict`, `vf`, `raw`, `rawOf`, `full14`).

A field outside the mask is refused like a failing field, at the `Meta` frame, whoever wrote it. The
mask is an upper bound: an in-mask field may be absent, and whether it appears is the decoder's
choice. Each `verdict` case is paired with the spec's `safeIRb`; the `vf.step` examples are verifier
only (the spec has no step), and the mutants of `ir-proofs.md` §5 wait for #87.

The matrix is 28 cells, one `example` per bit: the field whose bit the mask holds is accepted, and the
next field (wrapping from 14 to 1) is refused. A cell is `matrixCell bit id`, which is `true` when the
verifier and the spec both give the verdict the id's bit predicts.
-/

namespace OpenCDR.Verifier.Cases

open OpenCDR.IR OpenCDR.IR.Cases OpenCDR.IR.Text

set_option maxRecDepth 10000

/-- A valid value of each closed field, by id (index `id − 1`): the spec accepts each one. -/
def validValues : List MetaValue :=
  [.text (utf8EncodeAll [0x43, 0x61, 0x6D]), .text (utf8EncodeAll [0x4D, 0x6F, 0x64]),
   .text (utf8EncodeAll [0x4C, 0x65, 0x6E, 0x73]), .text (utf8EncodeAll [0x41, 0x72]),
   .text (utf8EncodeAll [0x28, 0x43, 0x29, 0x20, 0x31]), .text (utf8EncodeAll [0x44, 0x65, 0x73]),
   .dateTime 2024 1 2 3 4 5, .utcOffset 60, .rational 1 250, .rational 14 5, .count 400,
   .rational 50 1, .gps 0 0, .altitude 100]

/-- A one-field stream: field `id` with its valid value, on a gray8 page. -/
def oneField (id : Nat) : List Frame :=
  serialise (withMeta [⟨id, validValues.getD (id - 1) (.count 1)⟩])

/-- The parameters under `keep` with the mask `mask`. -/
def keptMask (mask : Nat) : Params := { params 3 with metaMode := .keep, metaMask := mask }

/-- The `Begin` window, for the step-level refusals. -/
def beginWin : Window := window beginFrame

/-- One matrix cell: field `id` (1..14) under the single-bit mask `2^bit` (bit 0..13). `true` when the
verifier's verdict and the spec's `safeIRb` are both the one the id's bit predicts: accepted exactly
when `id = bit + 1`. -/
def matrixCell (bit id : Nat) : Bool :=
  let v := verdict (keptMask (2 ^ bit)) (oneField id)
  v.1 == decide (id = bit + 1) && v.2 == decide (id = bit + 1)

-- The 28-cell matrix, one example per bit: the matched field is accepted, the next one (wrapping from
-- 14 to 1) is refused, by the verifier and by the spec. A failure names its bit.
example : matrixCell 0 1 = true ∧ matrixCell 0 2 = true := by decide +kernel
example : matrixCell 1 2 = true ∧ matrixCell 1 3 = true := by decide +kernel
example : matrixCell 2 3 = true ∧ matrixCell 2 4 = true := by decide +kernel
example : matrixCell 3 4 = true ∧ matrixCell 3 5 = true := by decide +kernel
example : matrixCell 4 5 = true ∧ matrixCell 4 6 = true := by decide +kernel
example : matrixCell 5 6 = true ∧ matrixCell 5 7 = true := by decide +kernel
example : matrixCell 6 7 = true ∧ matrixCell 6 8 = true := by decide +kernel
example : matrixCell 7 8 = true ∧ matrixCell 7 9 = true := by decide +kernel
example : matrixCell 8 9 = true ∧ matrixCell 8 10 = true := by decide +kernel
example : matrixCell 9 10 = true ∧ matrixCell 9 11 = true := by decide +kernel
example : matrixCell 10 11 = true ∧ matrixCell 10 12 = true := by decide +kernel
example : matrixCell 11 12 = true ∧ matrixCell 11 13 = true := by decide +kernel
example : matrixCell 12 13 = true ∧ matrixCell 12 14 = true := by decide +kernel
example : matrixCell 13 14 = true ∧ matrixCell 13 1 = true := by decide +kernel

-- In-mask accepted (`keep` and `external`, mask 0b11): field 1 (camera make), field 2 (model).
example : verdict (keptMask 3) (oneField 1) = (true, true) := by decide +kernel
example : verdict (keptMask 3) (oneField 2) = (true, true) := by decide +kernel
example : verdict { keptMask 3 with metaMode := .external } (oneField 2) = (true, true) := by decide +kernel
-- Out-of-mask refused: field 13 (GPS) and field 3 (lens) under 0b11.
example : verdict (keptMask 3) (oneField 13) = (false, false) := by decide +kernel
example : verdict (keptMask 3) (oneField 3) = (false, false) := by decide +kernel
-- The bit `id − 1` boundary: bit 13 alone admits field 14 and refuses field 13.
example : verdict (keptMask (2 ^ 13)) (oneField 14) = (true, true) := by decide +kernel
example : verdict (keptMask (2 ^ 13)) (oneField 13) = (false, false) := by decide +kernel
-- Full mask: every field, ascending, accepted (the mask of `pk`).
example : verdict { pk with metaMask := 0x3FFF } (serialise (withMeta full14)) = (true, true) := by
  decide +kernel
-- Field 0 and hostile ids (not in the closed table) refused under the full mask.
example : verdict pk (serialise (withMeta [⟨0, .text (utf8EncodeAll [0x41])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨15, .count 1⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨65535, .count 1⟩])) = (false, false) := by decide +kernel
-- In-mask then out-of-mask (both modes): field 1 accepted, field 13 refused, so the stream is refused.
example : verdict (keptMask 3) (serialise (withMeta [make, ⟨13, .gps 0 0⟩])) = (false, false) := by
  decide +kernel
example : verdict { keptMask 3 with metaMode := .external } (serialise (withMeta [make, ⟨13, .gps 0 0⟩])) =
    (false, false) := by decide +kernel
example : verdict (keptMask 3) (serialise (withMeta [make, ⟨2, .text (utf8EncodeAll [0x4D, 0x6F, 0x64])⟩])) =
    (true, true) := by decide +kernel
-- Mode and mask must agree: `none` with a mask, and `keep`/`external` with a zero mask (no metadata).
example : verdict { params 3 with metaMask := 1 } (serialise gray8) = (false, false) := by decide +kernel
example : verdict { params 3 with metaMode := .keep } (serialise gray8) = (false, false) := by decide +kernel
example : verdict { params 3 with metaMode := .external } (serialise gray8) = (false, false) := by
  decide +kernel
example : (vf.step (raw { params 3 with metaMask := 1 }) State.zero (UInt64.ofNat beginFrame.length) beginWin).isSome
    = false := by decide +kernel
-- Reserved bits: a mask with any bit at 14 or above is refused whatever the mode (step and finish).
example : [2 ^ 14, 2 ^ 15, 2 ^ 16, 2 ^ 40, 2 ^ 63, 2 ^ 64 - 1].all (fun mf =>
    [3 * 256, 3 * 256 + 2].all (fun fl =>
      !(vf.step (rawOf 1 1 16 16 1 fl 256 mf) State.zero (UInt64.ofNat beginFrame.length) beginWin).isSome
        && !vf.finish (rawOf 1 1 16 16 1 fl 256 mf) State.zero)) = true := by decide +kernel
-- A valid full mask is accepted at Begin (step on the Begin window, from the zero state).
example : (vf.step (rawOf 1 1 16 16 1 (3 * 256 + 2) 256 0x3FFF) State.zero
    (UInt64.ofNat beginFrame.length) beginWin).isSome = true := by decide +kernel

end OpenCDR.Verifier.Cases
