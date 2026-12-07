import OpenCDR.IR.Abi
import OpenCDR.Audit

import OpenCDR.Verifier
import OpenCDR.IR.Text
import OpenCDR.IR.Tables.V1
import OpenCDR.IR.Verifier.TreeBridge
import OpenCDR.IR.Verifier.TreeBridgeMaybe
import OpenCDR.IR.Tables.V1Trees
import OpenCDR.IR.Verifier.HelperBridge
import OpenCDR.IR.Proofs.Sim.Words
import OpenCDR.IR.Proofs.Sim.Gcd
import OpenCDR.IR.Proofs.Sim.Params
import OpenCDR.IR.Proofs.Sim.StepFrames
import OpenCDR.IR.Proofs.Sim.ParamsBytes
import OpenCDR.IR.Proofs.Sim.StepHeaderMachine
import OpenCDR.IR.Proofs.Sim.TextUtf8
import OpenCDR.IR.Proofs.Sim.StepMeta
import OpenCDRWasm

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

/-! The forms that trust the compiler through `Lean.ofReduceBool` without a `native_decide` token (S5): an `example`
leaves no constant, so the refusal is the only guard. `decide +kernel` stays allowed (the kernel checks it). -/

/-- error: decide with native is refused in proofs/ (ADR-0004): it trusts the compiler through Lean.ofReduceBool -/
#guard_msgs in
example : (10 : Nat) < 20 := by decide +native

/-- error: decide with native is refused in proofs/ (ADR-0004): it trusts the compiler through Lean.ofReduceBool -/
#guard_msgs in
example : (10 : Nat) < 20 := by decide (config := { native := true })

/-- error: bv_decide is refused in proofs/ (ADR-0004): it trusts its proof through Lean.ofReduceBool -/
#guard_msgs in
example : (3 : BitVec 4) + 1 = 4 := by bv_decide

#guard_msgs in
example : (10 : Nat) < 20 := by decide +kernel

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

/-! ## The range trees answer as the list functions (#245, TreeBridge.lean)

The bridge is lookup-level and lives in `TreeBridge.lean`, which imports no table. The instances at
the shipped tables and the depth facts are here, where `Tables.v1` may be imported. They relate, for
each tree of `Lookups.ofTables Tables.v1`: `allowed` to `inSorted`, `emojiVsBases` to `inSorted`,
`ccc` to `cccOf`, `joining` to `joiningOf`, and `hardDeny` to `inAny hardDenyRanges`. -/

open OpenCDR.IR.Verifier

theorem v1_allowed_fits : ∀ r ∈ OpenCDR.IR.Text.Tables.v1.allowed,
    r.2 < 18446744073709551616 := by decide +kernel

theorem v1_emoji_fits : ∀ r ∈ OpenCDR.IR.Text.Tables.v1.emojiVsBases,
    r.2 < 18446744073709551616 := by decide +kernel

theorem v1_ccc_fits : ∀ r ∈ OpenCDR.IR.Text.Tables.v1.ccc,
    r.2.1 < 18446744073709551616 := by decide +kernel

theorem v1_joining_fits : ∀ r ∈ OpenCDR.IR.Text.Tables.v1.joining,
    r.2.1 < 18446744073709551616 := by decide +kernel

theorem hardDeny_sorted : OpenCDR.IR.Text.sortedRanges hardDenyRanges = true := by decide +kernel

theorem hardDeny_fits : ∀ r ∈ hardDenyRanges, r.2 < 18446744073709551616 := by decide +kernel

theorem v1_allowed_bridge (c : UInt64) :
    inTree (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).allowed c =
      inSorted OpenCDR.IR.Text.Tables.v1.allowed c :=
  lookups_allowed _ OpenCDR.IR.Text.Tables.v1_wellFormed v1_allowed_fits c

theorem v1_emoji_bridge (c : UInt64) :
    inTree (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).emojiVsBases c =
      inSorted OpenCDR.IR.Text.Tables.v1.emojiVsBases c :=
  lookups_emoji _ OpenCDR.IR.Text.Tables.v1_wellFormed v1_emoji_fits c

theorem v1_ccc_bridge (c : UInt64) :
    (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).ccc.find c =
      cccOf OpenCDR.IR.Text.Tables.v1.ccc c :=
  lookups_ccc _ OpenCDR.IR.Text.Tables.v1_wellFormed v1_ccc_fits c

theorem v1_joining_bridge (c : UInt64) :
    (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).joining.find c =
      joiningOf OpenCDR.IR.Text.Tables.v1.joining c :=
  lookups_joining _ OpenCDR.IR.Text.Tables.v1_wellFormed v1_joining_fits c

theorem v1_hardDeny_bridge (c : UInt64) :
    inTree (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).hardDeny c =
      inAny hardDenyRanges c :=
  lookups_hardDeny _ hardDeny_sorted hardDeny_fits c

/-- The shipped trees are shallow (measured depth 10, 9, 10 and 8 at #245). -/
theorem v1_allowed_depth : (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).allowed.depth ≤ 12 := by
  decide +kernel

theorem v1_ccc_depth : (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).ccc.depth ≤ 12 := by
  decide +kernel

theorem v1_joining_depth : (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).joining.depth ≤ 12 := by
  decide +kernel

theorem v1_emoji_depth :
    (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).emojiVsBases.depth ≤ 12 := by
  decide +kernel

/-! ### The #178 trees under `Tables.v1` (TreeBridgeMaybe.lean)

Every row of each table fits the budget (no leftover, so no chain: `fill` places all rows), the three new trees
answer as their lists, and their depths are named. -/

theorem v1_maybe_sorted : OpenCDR.IR.Text.sortedRanges OpenCDR.IR.Text.Tables.v1.maybe = true := by
  decide +kernel

theorem v1_decomposable_sorted :
    OpenCDR.IR.Text.sortedRanges OpenCDR.IR.Text.Tables.v1.decomposable = true := by
  decide +kernel

theorem v1_composing_sorted : OpenCDR.IR.Text.sortedRanges
    (OpenCDR.IR.Text.Tables.v1.composing.map fun r =>
      (OpenCDR.IR.Text.pairKey r.1 r.2.1, OpenCDR.IR.Text.pairKey r.1 r.2.2)) = true := by
  decide +kernel

theorem v1_maybe_fits : ∀ r ∈ OpenCDR.IR.Text.Tables.v1.maybe, r.2 < 18446744073709551616 := by
  decide +kernel

theorem v1_decomposable_fits :
    ∀ r ∈ OpenCDR.IR.Text.Tables.v1.decomposable, r.2 < 18446744073709551616 := by
  decide +kernel

theorem v1_composing_fits : ∀ r ∈ OpenCDR.IR.Text.Tables.v1.composing,
    r.1 < 2097152 ∧ r.2.1 < 2097152 ∧ r.2.2 < 2097152 := by
  decide +kernel

theorem v1_maybe_bridge (c : UInt64) :
    inTree (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).maybe c =
      inSorted OpenCDR.IR.Text.Tables.v1.maybe c :=
  maybe_bridge _ v1_maybe_sorted v1_maybe_fits c

theorem v1_decomposable_bridge (c : UInt64) :
    inTree (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).decomposable c =
      inSorted OpenCDR.IR.Text.Tables.v1.decomposable c :=
  decomposable_bridge _ v1_decomposable_sorted v1_decomposable_fits c

theorem v1_composing_bridge (b a : Nat) (hb : b < 2097152) (ha : a < 2097152) :
    inTree (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).composing
        (packKey (UInt64.ofNat b) (UInt64.ofNat a)) =
      OpenCDR.IR.Text.Tables.v1.composing.any
        (fun r => r.1 == b && decide (r.2.1 ≤ a) && decide (a ≤ r.2.2)) :=
  composing_bridge _ treeBudget v1_composing_sorted v1_composing_fits b a hb ha

/-- No table of `Tables.v1` overflows the budget: `fill` places every row, so `build` makes no chain. -/
theorem v1_allowed_places_all :
    (fill projPair treeBudget OpenCDR.IR.Text.Tables.v1.allowed).2 = [] := by decide +kernel
theorem v1_ccc_places_all :
    (fill projCcc treeBudget OpenCDR.IR.Text.Tables.v1.ccc).2 = [] := by decide +kernel
theorem v1_joining_places_all :
    (fill projJoin treeBudget OpenCDR.IR.Text.Tables.v1.joining).2 = [] := by decide +kernel
theorem v1_emoji_places_all :
    (fill projPair treeBudget OpenCDR.IR.Text.Tables.v1.emojiVsBases).2 = [] := by decide +kernel
theorem v1_maybe_places_all :
    (fill projPair treeBudget OpenCDR.IR.Text.Tables.v1.maybe).2 = [] := by decide +kernel
theorem v1_decomposable_places_all :
    (fill projPair treeBudget OpenCDR.IR.Text.Tables.v1.decomposable).2 = [] := by decide +kernel
theorem v1_composing_places_all :
    (fill projComposing treeBudget OpenCDR.IR.Text.Tables.v1.composing).2 = [] := by decide +kernel

/-- The depths of the trees of `Tables.v1`, each within the budget of twelve levels. The eight are the
measured depths at #178; a growing table would move them, and this check would fail rather than chain. -/
theorem v1_maybe_depth : (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).maybe.depth ≤ 12 := by
  decide +kernel
theorem v1_decomposable_depth : (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).decomposable.depth ≤ 12 := by
  decide +kernel
theorem v1_composing_depth : (Lookups.ofTables OpenCDR.IR.Text.Tables.v1).composing.depth ≤ 12 := by
  decide +kernel

#assert_standard_axioms OpenCDR.IR.Text.Tables.v1_wellFormed
#assert_standard_axioms v1_maybe_bridge
#assert_standard_axioms v1_decomposable_bridge
#assert_standard_axioms v1_composing_bridge
#assert_standard_axioms v1_allowed_bridge
#assert_standard_axioms v1_emoji_bridge
#assert_standard_axioms v1_ccc_bridge
#assert_standard_axioms v1_joining_bridge
#assert_standard_axioms v1_hardDeny_bridge

/-! ## The `Maybe` tables of #178 under `Tables.v1` (generated by `tools/gen_ucd_tables.py`)

The three fields are generated, so they are non-empty; `Tables.v1` stays well formed; and the spec's
predicate (`textOk`, `Text.lean`) gives the verdicts the rule is written for: a Bengali vowel sign after a
consonant and a nukta after a consonant are accepted, a Maybe mark after the decomposable `é` is refused.
These are kernel checks here, not in `V1.lean`, which is generated. -/

example : OpenCDR.IR.Text.Tables.v1.maybe.isEmpty = false := by decide +kernel
example : OpenCDR.IR.Text.Tables.v1.decomposable.isEmpty = false := by decide +kernel
example : OpenCDR.IR.Text.Tables.v1.composing.isEmpty = false := by decide +kernel
example : OpenCDR.IR.Text.Tables.v1.WellFormed = true := OpenCDR.IR.Text.Tables.v1_wellFormed
example : OpenCDR.IR.Text.textOk OpenCDR.IR.Text.Tables.v1
    (OpenCDR.IR.Text.utf8EncodeAll [0x0995, 0x09BE]) = true := by decide +kernel
example : OpenCDR.IR.Text.textOk OpenCDR.IR.Text.Tables.v1
    (OpenCDR.IR.Text.utf8EncodeAll [0x0915, 0x093C]) = true := by decide +kernel
example : OpenCDR.IR.Text.textOk OpenCDR.IR.Text.Tables.v1
    (OpenCDR.IR.Text.utf8EncodeAll [0x00E9, 0x0323]) = false := by decide +kernel

/-! ## The verifier modules do not reach the spec or the shipped tables (ADR-0004 decision 2)

Every module of the verifier folder and the verifier itself is checked: none imports the spec
(`Spec`), the spec's text (`Text`) or the generated tables (`Tables.V1`). -/

#assert_imports_exclude OpenCDR.IR.Verifier.Bytes [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.Layout [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.Utf8 [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.RangeTree [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.Predicate [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.Lookups [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.Meta [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.Machine [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.Maybe [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.OrderBridge [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.TreeBridge [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Verifier.TreeBridgeMaybe [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.IR.Tables.V1Trees [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]

/-! ### The literal trees of `Tables/V1Trees.lean` are the trees of the lists (task C)

The runtime reads `Lookups.v1`, the static literals. Each literal must equal the tree that `build` makes from its
list in `Tables/V1.lean`, so the lists stay the reference: a literal that drifts from its table fails here, and
`make tables-check` fails when the generated file is stale. Kernel evaluation only, standard axioms only. -/

deriving instance DecidableEq for OpenCDR.IR.Verifier.RangeTree
deriving instance DecidableEq for OpenCDR.IR.Verifier.Lookups

theorem v1_allowed_literal : OpenCDR.IR.Verifier.allowedTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projPair OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Text.Tables.v1.allowed := by decide +kernel
theorem v1_ccc_literal : OpenCDR.IR.Verifier.cccTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projCcc OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Text.Tables.v1.ccc := by decide +kernel
theorem v1_joining_literal : OpenCDR.IR.Verifier.joiningTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projJoin OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Text.Tables.v1.joining := by decide +kernel
theorem v1_emoji_literal : OpenCDR.IR.Verifier.emojiVsBasesTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projPair OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Text.Tables.v1.emojiVsBases := by decide +kernel
theorem v1_hardDeny_literal : OpenCDR.IR.Verifier.hardDenyTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projPair OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Verifier.hardDenyRanges := by decide +kernel
theorem v1_maybe_literal : OpenCDR.IR.Verifier.maybeTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projPair OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Text.Tables.v1.maybe := by decide +kernel
theorem v1_decomposable_literal : OpenCDR.IR.Verifier.decomposableTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projPair OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Text.Tables.v1.decomposable := by decide +kernel
theorem v1_composing_literal : OpenCDR.IR.Verifier.composingTree =
    OpenCDR.IR.Verifier.build OpenCDR.IR.Verifier.projComposing OpenCDR.IR.Verifier.treeBudget
      OpenCDR.IR.Text.Tables.v1.composing := by decide +kernel
theorem v1_lookups_literal :
    OpenCDR.IR.Verifier.Lookups.v1 = OpenCDR.IR.Verifier.Lookups.ofTables OpenCDR.IR.Text.Tables.v1 := by
  decide +kernel

#assert_standard_axioms v1_allowed_literal
#assert_standard_axioms v1_ccc_literal
#assert_standard_axioms v1_joining_literal
#assert_standard_axioms v1_emoji_literal
#assert_standard_axioms v1_hardDeny_literal
#assert_standard_axioms v1_maybe_literal
#assert_standard_axioms v1_decomposable_literal
#assert_standard_axioms v1_composing_literal
#assert_standard_axioms v1_lookups_literal
#assert_imports_exclude OpenCDR.Verifier [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]

/-! ### The helper bridges (#185)

`HelperBridge.lean` states that the verifier's Init-free helpers equal their stdlib meanings. It is proof-only: the
verifier's closure must not import it, and it must not reach the spec. -/

#assert_imports_exclude OpenCDR.IR.Verifier.HelperBridge [OpenCDR.IR.Spec, OpenCDR.IR.Text, OpenCDR.IR.Tables.V1]
#assert_imports_exclude OpenCDR.Verifier [OpenCDR.IR.Verifier.HelperBridge]
#assert_standard_axioms OpenCDR.IR.Verifier.sameBytes_iff
#assert_standard_axioms OpenCDR.IR.Verifier.dropW_eq
#assert_standard_axioms OpenCDR.IR.Verifier.byteAt_eq
#assert_standard_axioms OpenCDR.IR.Verifier.nearestNonT_eq

/-! ## Slice A of the T1/T2 proof (#272): bytes, parameters, the gcd and the single-frame steps

The `Sim` modules are proof-only: the verifier's closure must not reach them, and each main lemma depends only on
the standard axioms. -/

-- The proof-only modules: none of them may be in the verifier's closure or the shipped module's.
#assert_imports_exclude OpenCDR.Verifier [OpenCDR.IR.Proofs.Sim.Words, OpenCDR.IR.Proofs.Sim.Gcd,
  OpenCDR.IR.Proofs.Sim.Params, OpenCDR.IR.Proofs.Sim.ParamsBytes, OpenCDR.IR.Proofs.Sim.Bridge,
  OpenCDR.IR.Proofs.Sim.Context, OpenCDR.IR.Proofs.Sim.HeaderSpec, OpenCDR.IR.Proofs.Sim.StepFrames,
  OpenCDR.IR.Proofs.Sim.StepHeader, OpenCDR.IR.Proofs.Sim.StepHeaderMachine, OpenCDR.IR.Proofs.Sim.TextUtf8,
  OpenCDR.IR.Proofs.Sim.TextLookups, OpenCDR.IR.Proofs.Sim.TextRules, OpenCDR.IR.Proofs.Sim.TextBridge,
  OpenCDR.IR.Proofs.Sim.MetaValues, OpenCDR.IR.Proofs.Sim.MetaChecks, OpenCDR.IR.Proofs.Sim.MetaKinds,
  OpenCDR.IR.Proofs.Sim.StepMeta]
-- The shipped module root (`proofs/runtime/OpenCDRWasm.lean`, the closure the wasm module is built from) imports no
-- proof-only module either: the same list, checked at the root the build compiles.
#assert_imports_exclude OpenCDRWasm [OpenCDR.IR.Proofs.Sim.Words, OpenCDR.IR.Proofs.Sim.Gcd,
  OpenCDR.IR.Proofs.Sim.Params, OpenCDR.IR.Proofs.Sim.ParamsBytes, OpenCDR.IR.Proofs.Sim.Bridge,
  OpenCDR.IR.Proofs.Sim.Context, OpenCDR.IR.Proofs.Sim.HeaderSpec, OpenCDR.IR.Proofs.Sim.StepFrames,
  OpenCDR.IR.Proofs.Sim.StepHeader, OpenCDR.IR.Proofs.Sim.StepHeaderMachine, OpenCDR.IR.Proofs.Sim.TextUtf8,
  OpenCDR.IR.Proofs.Sim.TextLookups, OpenCDR.IR.Proofs.Sim.TextRules, OpenCDR.IR.Proofs.Sim.TextBridge,
  OpenCDR.IR.Proofs.Sim.MetaValues, OpenCDR.IR.Proofs.Sim.MetaChecks, OpenCDR.IR.Proofs.Sim.MetaKinds,
  OpenCDR.IR.Proofs.Sim.StepMeta]
/-- error: OpenCDR.IR.Proofs.Sim.StepFrames imports OpenCDR.IR.Proofs.Sim.Words -/
#guard_msgs in
#assert_imports_exclude OpenCDR.IR.Proofs.Sim.StepFrames [OpenCDR.IR.Proofs.Sim.Words]
#assert_standard_axioms OpenCDR.IR.Verifier.ltW_iff
#assert_standard_axioms OpenCDR.IR.Verifier.leW_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.u16At_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.u32At_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.takeExact_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.field_split
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.window_bytes
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.lame
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.calls_bound
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.gcdFuel_spec
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.gcdFuel_fuel64
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.ratOk_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.fib_48_gt
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.decodeParams_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.decCond_iff_words
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.decCond_iff_bytes
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.ok_paramsOf
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.bytes_paramsOf
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.NCf_of_params
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.decodeParams_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.decodeParams_sound
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.paramsOfV_decVP
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.params_bytes_length
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.colourFits_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.spec_colorFits
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.spec_alphaTwin
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.flags_facts
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.begin_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.start_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.end_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.u32At_frame_tag
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.u32At_val
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.frame_split
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.verifier_beginFrame
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.pixelBytes_specBpp
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.headerRec_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.hdr_frame_of
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.hdr_fields
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.loop_guard_iff
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.header_first_core
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.headerRecLater_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.headerFrame_facts
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.header_later_core
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.header_window
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.header_first_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.header_later_step
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.control_window_refuses
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.ok_bounds
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.flags_anim_pages
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.paramsOf_bytes
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.paramBounds_of_decode
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.specBpp_le
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.u32At_field
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.headerStep_guard
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.decodeUtf8_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.inByte_eq
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.val3
#assert_standard_axioms OpenCDR.IR.Proofs.Sim.val4

end OpenCDR.IR.AuditCases
