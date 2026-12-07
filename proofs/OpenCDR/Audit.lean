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
* `#assert_imports_exclude m [a, …]`: module `m` does not import any of `a, …`, even transitively;
  `#assert_imports_exclude_prefix m [p, …]`: nor any module under a prefix `p`.
* `#assert_export_name n s`: `n` is the one declaration exported under the C symbol `s`.
* `#gate_check n`: `#assert_standard_axioms n`, then the line `gate checked n` (the gate's record).
-/

namespace OpenCDR.Audit

open Lean Elab Command

def standardAxioms : List Name := [``propext, ``Classical.choice, ``Quot.sound]

def nonStandard (axioms : Array Name) : List Name :=
  axioms.toList.filter fun a => !standardAxioms.contains a

/-- Resolves `id` and fails unless it depends on the standard axioms alone; returns the resolved name. -/
def checkStandard (id : Ident) : CommandElabM Name := do
  let n ← liftCoreM <| realizeGlobalConstNoOverloadWithInfo id
  let bad := nonStandard (← Lean.collectAxioms n)
  unless bad.isEmpty do
    throwError m!"{n} depends on {bad}; only propext, Classical.choice and Quot.sound are allowed"
  return n

elab "#assert_standard_axioms " id:ident : command => do
  discard <| checkStandard id

/-- The gate's check of one theorem: the axiom check of `#assert_standard_axioms`, then one line
`gate checked <name>`. The printed list is therefore the list of checks that ran. -/
elab "#gate_check " id:ident : command => do
  let n ← checkStandard id
  logInfo m!"gate checked {n}"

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

/-- The modules `root` imports, transitively, itself included. -/
def importClosure (env : Environment) (root : Name) : NameSet := Id.run do
  let names := env.header.moduleNames
  let importsOf := fun (mod : Name) => match names.idxOf? mod with
    | some i => (env.header.moduleData[i]!.imports.map (·.module)).toList
    | none => []
  let mut todo := [root]
  let mut seen : NameSet := {}
  while !todo.isEmpty do
    let cur := todo.head!
    todo := todo.tail
    if seen.contains cur then continue
    seen := seen.insert cur
    todo := importsOf cur ++ todo
  return seen

elab "#assert_imports_exclude " m:ident " [" xs:ident,* "]" : command => do
  let env ← getEnv
  let root := m.getId
  unless env.header.moduleNames.contains root do throwError m!"module {root} is not imported here"
  let seen := importClosure env root
  for x in xs.getElems do
    if seen.contains x.getId then throwError m!"{root} imports {x.getId}"

/-- `#assert_imports_exclude_prefix m [p, …]`: no module `m` imports, even transitively, has a name
under any prefix `p` (`OpenCDR.IR.Proofs` covers every proof module, present and future). -/
elab "#assert_imports_exclude_prefix " m:ident " [" xs:ident,* "]" : command => do
  let env ← getEnv
  let root := m.getId
  unless env.header.moduleNames.contains root do throwError m!"module {root} is not imported here"
  let seen := importClosure env root
  for x in xs.getElems do
    for mod in seen.toList do
      if x.getId.isPrefixOf mod then throwError m!"{root} imports {mod}, under {x.getId}"

/-- `#assert_export_name n s`: the compiled code of `n` is exported under the symbol `s`, and no
other declaration of the environment is. Ties a symbol the C glue calls to the declaration the
proofs are about. -/
elab "#assert_export_name " id:ident sym:ident : command => do
  let n ← liftCoreM <| realizeGlobalConstNoOverloadWithInfo id
  let env ← getEnv
  let s := sym.getId
  unless getExportNameFor? env n == some s do
    throwError m!"{n} is not exported as {s} (it is exported as {(getExportNameFor? env n).getD `nothing})"
  let others := env.constants.fold (init := #[]) fun acc c _ =>
    if c != n && getExportNameFor? env c == some s then acc.push c else acc
  unless others.isEmpty do throwError m!"{s} is also the export name of {others}"

/-- `native_decide` trusts the compiler through `Lean.ofReduceBool`, and inside an `example` no audit
would see it: every module importing this one refuses the tactic outright. -/
syntax (name := refusedNativeDecide) (priority := high) "native_decide" : tactic

open Lean.Elab.Tactic in
@[tactic refusedNativeDecide] def refuseNativeDecide : Tactic := fun _ =>
  throwError "native_decide is refused in proofs/ (ADR-0004)"

/-- `decide +native` and `decide (config := { native := true })` trust the compiler through `Lean.ofReduceBool`, the
same as `native_decide`, and an `example` leaves no constant for the axiom audit. The override refuses a config that
names `native`, and hands every other form (`decide`, `decide +kernel`) to the builtin tactic, under its own kind. -/
syntax (name := refusedDecide) (priority := high) "decide" Lean.Parser.Tactic.optConfig : tactic

open Lean.Elab.Tactic in
@[tactic refusedDecide] def refuseDecide : Tactic := fun stx => do
  if ((toString stx).splitOn "native").length > 1 then
    throwError "decide with native is refused in proofs/ (ADR-0004): it trusts the compiler through Lean.ofReduceBool"
  evalDecide (Syntax.node stx.getHeadInfo `Lean.Parser.Tactic.decide stx.getArgs)

/-- `bv_decide` takes its SAT proof on trust through `Lean.ofReduceBool`: refused in every form. -/
syntax (name := refusedBvDecide) (priority := high) "bv_decide" Lean.Parser.Tactic.optConfig : tactic

open Lean.Elab.Tactic in
@[tactic refusedBvDecide] def refuseBvDecide : Tactic := fun _ =>
  throwError "bv_decide is refused in proofs/ (ADR-0004): it trusts its proof through Lean.ofReduceBool"

end OpenCDR.Audit
