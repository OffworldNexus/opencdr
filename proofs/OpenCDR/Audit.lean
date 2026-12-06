import Lean

/-!
# Audits for `make proofs` (ADR-0004 decision 6)

Elaboration-time checks over the Lean environment (declarations, not source text):

* `#assert_standard_axioms n`: `n` depends on no axiom other than `propext`, `Classical.choice` and
  `Quot.sound`. This refuses `sorryAx`, `Lean.ofReduceBool` (`native_decide`) and declared axioms.
* `#assert_package_axioms`: the same for every declaration of every `OpenCDR.*` module, including
  the auxiliary declarations that `native_decide` would create inside an `example`.
* `#assert_verifier_subset n allowing [p, …]`: walks the definitions the compiled code of `n` is
  built from. The walk follows definition bodies and `@[csimp]` replacements, stops at primitives (`@[extern]`, `@[implemented_by]`), which must be in
  the allow list (the trusted primitive surface), also walks `@[csimp]` replacements, and refuses
  `unsafe`, `partial` and `opaque` definitions, well-founded recursion, and any road from a 32- or
  64-bit value to a `Nat`. Every loop left is structural on data bounded by the window, a constant
  table or a byte value; nesting is bounded by the measured fuel, not by this audit (T3).
* `#assert_imports_exclude m [a, …]`: module `m` does not import any of `a, …`, even transitively.
-/

namespace OpenCDR.Audit

open Lean Elab Command

def standardAxioms : List Name := [``propext, ``Classical.choice, ``Quot.sound]

def nonStandard (axioms : Array Name) : List Name :=
  axioms.toList.filter fun a => !standardAxioms.contains a

elab "#assert_standard_axioms " id:ident : command => do
  let n ← liftCoreM <| realizeGlobalConstNoOverloadWithInfo id
  let bad := nonStandard (← Lean.collectAxioms n)
  unless bad.isEmpty do
    throwError m!"{n} depends on {bad}; only propext, Classical.choice and Quot.sound are allowed"

elab "#assert_package_axioms" : command => do
  let env ← getEnv
  let ours := fun (n : Name) => match env.getModuleIdxFor? n with
    | some i => (`OpenCDR).isPrefixOf (env.header.moduleNames[i.toNat]!)
    | none => false
  let names := env.constants.fold (init := #[]) fun acc n ci =>
    if ours n && ci.isTheorem then acc.push n else acc
  let mut failures : Array MessageData := #[]
  for n in names do
    let bad := nonStandard (← Lean.collectAxioms n)
    unless bad.isEmpty do failures := failures.push m!"{n} depends on {bad}"
  unless failures.isEmpty do
    throwError m!"non-standard axioms in the package:{indentD (MessageData.joinSep failures.toList "\n")}"
  logInfo m!"package axioms: {names.size} theorems use only the standard axioms"

/-- Constants whose presence in executed code breaks the verifier subset: every road from a 16-, 32- or
64-bit value to a `Nat` (the named conversions, the `toBitVec` field, a match on the structure),
and the escape hatches. -/
def forbidden : List Name :=
  [``UInt32.toNat, ``UInt64.toNat, ``USize.toNat, ``UInt32.toUSize, ``UInt64.toUSize,
   ``UInt32.toBitVec, ``UInt64.toBitVec, ``USize.toBitVec, ``UInt32.rec, ``UInt64.rec, ``USize.rec,
   ``UInt16.toNat, ``UInt16.toBitVec, ``UInt16.rec,
   -- the spec's and host model's byte readers build unbounded `Nat`s (a `u64` field reaches 2⁶⁴)
   `OpenCDR.IR.leNat, `OpenCDR.IR.field, `OpenCDR.IR.RawParams.ofBytes,
   ``sorryAx, `Lean.ofReduceBool, `Lean.trustCompiler]

/-- Any constant under `WellFounded` (`fix`, `Nat.fix`, …) marks well-founded recursion. -/
def isWellFounded (n : Name) : Bool := (`WellFounded).isPrefixOf n

/-- The walk of `#assert_verifier_subset`; returns the first violation found. With
`checkAllow = false` every primitive counts as allowed, so structural violations are found first. -/
partial def subsetWalk (env : Environment) (checkAllow : Bool) (allow : NameSet) (roots : List Name) :
    Option String := Id.run do
  let mut todo := roots
  let mut seen : NameSet := {}
  while true do
    match todo with
    | [] => return none
    | n :: rest =>
      todo := rest
      if seen.contains n then continue
      seen := seen.insert n
      if forbidden.contains n then return some s!"reaches {n}"
      if isWellFounded n then return some s!"uses well-founded recursion ({n})"
      match env.find? n with
      | none => return some s!"unknown constant {n}"
      | some ci =>
        if ci.isUnsafe then return some s!"{n} is unsafe"
        if isExtern env n || (Compiler.getImplementedBy? env n).isSome then
          if !checkAllow || allow.contains n then continue
          return some s!"{n} is a primitive (extern or implemented_by) not in the allow list"
        -- the compiler runs a `@[csimp]` replacement instead of the definition: walk both
        if let some e := (Compiler.CSimp.ext.getState env).map.find? n then
          todo := e.toDeclName :: todo
        match ci with
        | .defnInfo d => todo := d.value.getUsedConstants.toList ++ todo
        | .opaqueInfo _ => return some s!"{n} is opaque or partial"
        | .axiomInfo _ =>
          if !standardAxioms.contains n then return some s!"{n} is an axiom"
        | _ => pure ()
  return none

def assertSubset (id : Ident) (xs : Array Ident) : CommandElabM Unit := do
  let n ← liftCoreM <| realizeGlobalConstNoOverloadWithInfo id
  let env ← getEnv
  let mut allow : NameSet := {}
  for x in xs do
    let a ← liftCoreM <| realizeGlobalConstNoOverloadWithInfo x
    -- only primitives of Lean's own libraries may be trusted; never one of ours, which would
    -- launder an unchecked `implemented_by`
    let fromLean := match env.getModuleIdxFor? a with
      | some i => let m := env.header.moduleNames[i.toNat]!
                  (`Init).isPrefixOf m || (`Std).isPrefixOf m || (`Lean).isPrefixOf m
      | none => false
    unless fromLean do throwError m!"{a} cannot be allowed: only Init, Std and Lean primitives can"
    allow := allow.insert a
  if let some why := (subsetWalk env false allow [n]).orElse fun _ => subsetWalk env true allow [n] then
    throwError m!"{n} leaves the verifier subset: {why}"

elab "#assert_verifier_subset " id:ident : command => assertSubset id #[]

elab "#assert_verifier_subset " id:ident " allowing " "[" xs:ident,* "]" : command =>
  assertSubset id xs.getElems

elab "#assert_imports_exclude " m:ident " [" xs:ident,* "]" : command => do
  let env ← getEnv
  let names := env.header.moduleNames
  let importsOf := fun (mod : Name) => match names.idxOf? mod with
    | some i => (env.header.moduleData[i]!.imports.map (·.module)).toList
    | none => []
  let root := m.getId
  unless names.contains root do throwError m!"module {root} is not imported here"
  let mut todo := [root]
  let mut seen : NameSet := {}
  while !todo.isEmpty do
    let cur := todo.head!
    todo := todo.tail
    if seen.contains cur then continue
    seen := seen.insert cur
    todo := importsOf cur ++ todo
  for x in xs.getElems do
    if seen.contains x.getId then throwError m!"{root} imports {x.getId}"

/-- `native_decide` trusts the compiler through `Lean.ofReduceBool`, and inside an `example` no audit
would see it: every module importing this one refuses the tactic outright. -/
syntax (name := refusedNativeDecide) (priority := high) "native_decide" : tactic

open Lean.Elab.Tactic in
@[tactic refusedNativeDecide] def refuseNativeDecide : Tactic := fun _ =>
  throwError "native_decide is refused in proofs/ (ADR-0004)"

end OpenCDR.Audit
