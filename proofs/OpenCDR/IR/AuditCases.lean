import OpenCDR.IR.Abi
import OpenCDR.Audit

import OpenCDR.Verifier
import OpenCDR.IR.Text
import OpenCDR.IR.Tables.V1

/-!
# The audits refuse what they must (non-vacuity of T3 and of the independence boundary)

Imports the ABI and the shipped verifier (the verifier itself imports neither the spec nor `Text`).
Each failing command is pinned with `#guard_msgs`.
-/

namespace OpenCDR.IR.AuditCases

open OpenCDR.IR

-- The ABI model does not reach the spec: a verifier importing it cannot reuse a spec definition.
#assert_imports_exclude OpenCDR.IR.Abi [OpenCDR.IR.Spec, OpenCDR.IR.Text]

/-! ## The shipped verifier (ADR-0004 decisions 2-4) -/

-- It imports neither the spec nor the spec's text module: the independence is checked, not claimed.
-- The verifier reaches neither the spec nor the generated tables: `build` takes the table as a parameter.
#assert_imports_exclude OpenCDR.Verifier [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]

/-! The primitives its compiled code may call, each a `lean.h` operation on words or on the window's
array representation. None turns a word into a `Nat` (the `forbidden` list refuses those roads):
`ByteArray.data` and `Array.toList` (the window as a list); `UInt8.ofNat` and `UInt8.decEq` (the
`Begin` frame's byte literals and comparison); `UInt8.toUInt64` (widening a byte); `UInt64.ofNat`
(word literals and table constants); `UInt64.decEq` (equality, written `decide (a = b)`);
`add sub mul div mod land lor xor shiftLeft shiftRight` (word arithmetic and the borrow of `ltW`). -/
-- One entry point covers the whole verifier: `build` is `⟨step T, finish⟩`, so the walk reaches
-- `step` and `finish` through it.
#assert_verifier_subset OpenCDR.Verifier.build allowing [ByteArray.data, Array.toList, UInt8.ofNat,
  UInt8.decEq, UInt8.toUInt64, UInt64.ofNat, UInt64.decEq, UInt64.add, UInt64.sub, UInt64.mul,
  UInt64.div, UInt64.mod, UInt64.land, UInt64.lor, UInt64.xor, UInt64.shiftLeft, UInt64.shiftRight]

def acceptAll : VerifierAbi := ⟨fun _ s _ _ => some s, fun _ _ => true⟩
#assert_verifier_subset acceptAll

/-- Work grows with `frame_len`: a loop over `len.toNat`. -/
def countTo : Nat → State → State
  | 0, s => s
  | n + 1, s => countTo n { s with w0 := s.w0 + 1 }
def slow : VerifierAbi := ⟨fun _ s len _ => some (countTo len.toNat s), fun _ _ => true⟩

/-- error: OpenCDR.IR.AuditCases.slow leaves the verifier subset: reaches UInt64.toNat -/
#guard_msgs in
#assert_verifier_subset slow

/-- The same loop, reaching the `Nat` through the `toBitVec` field instead of `toNat`. -/
def slow2 : VerifierAbi := ⟨fun _ s len _ => some (countTo len.toBitVec.toNat s), fun _ _ => true⟩

/-- error: OpenCDR.IR.AuditCases.slow2 leaves the verifier subset: reaches UInt64.toBitVec -/
#guard_msgs in
#assert_verifier_subset slow2

/-- Well-founded (not structural) recursion, here on the window size. -/
def halve (n : Nat) : Nat := if n ≤ 1 then 0 else 1 + halve (n / 2)
termination_by n
decreasing_by omega
def wf : VerifierAbi :=
  ⟨fun _ s _ w => some { s with w0 := UInt64.ofNat (halve w.bytes.size) }, fun _ _ => true⟩

/-- error: OpenCDR.IR.AuditCases.wf leaves the verifier subset: uses well-founded recursion (WellFounded.Nat.fix) -/
#guard_msgs in
#assert_verifier_subset wf

/-- A `partial` loop. -/
partial def forever (s : State) : State := forever { s with w0 := s.w0 + 1 }
def part : VerifierAbi := ⟨fun _ s _ _ => some (forever s), fun _ _ => true⟩

/-- error: OpenCDR.IR.AuditCases.part leaves the verifier subset: OpenCDR.IR.AuditCases.forever is opaque or partial -/
#guard_msgs in
#assert_verifier_subset part

/-- A primitive used without being listed. -/
def usesAdd : VerifierAbi := ⟨fun _ s _ _ => some { s with w0 := s.w0 + 1 }, fun _ _ => true⟩

/-- error: OpenCDR.IR.AuditCases.usesAdd leaves the verifier subset: UInt64.add is a primitive (extern or implemented_by) not in the allow list -/
#guard_msgs in
#assert_verifier_subset usesAdd allowing [UInt64.ofNat]
#assert_verifier_subset usesAdd allowing [UInt64.add, UInt64.ofNat]

-- An allow list cannot launder one of our own definitions.
/-- error: OpenCDR.IR.AuditCases.forever cannot be allowed: only Init, Std and Lean primitives can -/
#guard_msgs in
#assert_verifier_subset part allowing [forever]

/-- A loop over a 16-bit value is refused too: loops are bounded by the window or a literal table. -/
def slow16 : VerifierAbi :=
  ⟨fun _ s len _ => some (countTo len.toUInt16.toNat s), fun _ _ => true⟩

/-- error: OpenCDR.IR.AuditCases.slow16 leaves the verifier subset: reaches UInt16.toNat -/
#guard_msgs in
#assert_verifier_subset slow16

/-- Reading a field with the host model's `Nat` reader. -/
def readsParams : VerifierAbi :=
  ⟨fun _ s _ w => some { s with w0 := UInt64.ofNat (field w.bytes.toList 0 8) }, fun _ _ => true⟩

/-- error: OpenCDR.IR.AuditCases.readsParams leaves the verifier subset: reaches OpenCDR.IR.field -/
#guard_msgs in
#assert_verifier_subset readsParams

/-- error: native_decide is refused in proofs/ (ADR-0004) -/
#guard_msgs in
example : (10 : Nat) < 20 := by native_decide

/-! ## The hard-deny list and the context set cover exactly the generated invisible set (IMG-4)

`hardDenyRanges` is the spec's fixed list; `invisibleRanges` is the UCD set of Cc, Cf, Zl, Zp and
Default_Ignorable_Code_Point (generated, checked exhaustively by `make tables-check`). Every set here is
piecewise constant, changing only at a range start or just after a range end, so agreement at each
breakpoint is agreement at every code point. -/

/-- The context set of `okAt` (`Text.lean`): ZWNJ, ZWJ, LRM, RLM, ALM, LRI, RLI, FSI, PDI, VS15, VS16. -/
def contextCps : List Nat :=
  [0x200C, 0x200D, 0x200E, 0x200F, 0x061C, 0x2066, 0x2067, 0x2068, 0x2069, 0xFE0E, 0xFE0F]

def hardOrContext (c : Nat) : Bool :=
  OpenCDR.IR.Text.inRanges OpenCDR.IR.Text.hardDenyRanges c || contextCps.contains c

def coverBreakpoints : List Nat :=
  0 :: ((OpenCDR.IR.Text.hardDenyRanges ++ OpenCDR.IR.Text.invisibleRanges).flatMap
    fun r => [r.1, r.2 + 1]) ++ contextCps.flatMap fun c => [c, c + 1]

example : coverBreakpoints.all (fun c =>
    hardOrContext c == OpenCDR.IR.Text.inRanges OpenCDR.IR.Text.invisibleRanges c) = true := by
  decide +kernel

end OpenCDR.IR.AuditCases
