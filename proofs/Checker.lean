import Lean

/-!
# The gate checker (ADR-0004 decision 6; #275 S1)

A standalone program. `make proofs` builds it out of tree, in a temporary directory, with the pinned toolchain, and runs that
binary over the package's built oleans (`scripts/proofs.sh`, step `report`). It imports only `Lean`,
and it loads the package with `importModules`, so no notation, syntax, command or tactic of a package module runs here.
That is the point: `Gate.lean`'s `#gate_check` lines are elaborated by the package's own syntax, which an unpinned module
can override (a `syntax (priority := high)` that prints the expected line). Nothing an unpinned module declares changes
what this program prints, except what it adds to the package: a new theorem or a new axiom changes the counts below.

It prints, on standard output:
* the eight certified statements: each one's type and the axioms it depends on;
* the package scan over the modules `OpenCDR*` and `Gate`: the number of theorems, the axioms declared, and the
  non-standard axioms any theorem depends on;
* the number of constants in the closure of definitions the statements unfold.

It writes the closure itself, in full (the types, and the values of the definitions), to the file named by its argument:
`make proofs` hashes that file and pins the hash, so a change to any definition the statements depend on is caught.
Exit status 1 when a statement is missing or depends on a non-standard axiom.
-/

open Lean

namespace OpenCDR.GateChecker

/-- The eight statements `make proofs` certifies, in the order of `proofs/gate-expected.txt`. -/
def statements : List Name :=
  [`OpenCDR.Gate.t1_t2, `OpenCDR.Gate.v1_wellFormed, `OpenCDR.Gate.exports_eq, `OpenCDR.Gate.exports_t1_t2,
    `OpenCDR.Gate.gray8_accepted, `OpenCDR.IR.canonical, `OpenCDR.IR.safeIRb_iff, `OpenCDR.IR.text_bidi_contained]

/-- The axioms a theorem of the package may depend on: these three, and no other. -/
def standardAxioms : List Name := [`propext, `Classical.choice, `Quot.sound]

/-- The modules of the package scan: `OpenCDR` and every `OpenCDR*` root (`OpenCDRWasm`), and `Gate`. -/
def inPackage (m : Name) : Bool :=
  let root := m.getRoot.toString
  root.startsWith "OpenCDR" || root == "Gate"

def render (e : Expr) : String :=
  toString (repr e)

def kindOf : ConstantInfo → String
  | .axiomInfo _ => "axiom"
  | .defnInfo _ => "definition"
  | .thmInfo _ => "theorem"
  | .opaqueInfo _ => "opaque"
  | .quotInfo _ => "quot"
  | .inductInfo _ => "inductive"
  | .ctorInfo _ => "constructor"
  | .recInfo _ => "recursor"

/-- The constants the statements unfold: those of each type reached, and the value of each definition reached (a
theorem's proof is not followed, so the closure stays the definitions and their types). -/
partial def closure (env : Environment) : List Name → NameSet → NameSet
  | [], seen => seen
  | n :: rest, seen =>
    if seen.contains n then closure env rest seen
    else
      match env.find? n with
      | none => closure env rest (seen.insert n)
      | some ci =>
        let fromValue : List Name := match ci with
          | .defnInfo d => d.value.getUsedConstants.toList
          | _ => []
        closure env (ci.type.getUsedConstants.toList ++ fromValue ++ rest) (seen.insert n)

/-- The dump: every constant of the closure, in name order, with its kind, its type and, for a definition, its value. -/
def dump (env : Environment) (names : List Name) : String := Id.run do
  let mut out := ""
  for n in names do
    if let some ci := env.find? n then
      out := out ++ s!"constant {n}\n  kind {kindOf ci}\n  type {render ci.type}\n"
      if let .defnInfo d := ci then
        out := out ++ s!"  value {render d.value}\n"
  return out

structure Report where
  text : String
  dump : String
  ok : Bool

def report (env : Environment) : CoreM Report := do
  let mut lines : Array String := #[s!"statements {statements.length}"]
  let mut ok := true
  for n in statements do
    match env.find? n with
    | none =>
      lines := lines.push s!"statement {n}: missing"
      ok := false
    | some ci =>
      let axs ← collectAxioms n
      let names := (axs.toList.map toString).toArray.qsort (· < ·)
      let bad := axs.filter (fun a => !standardAxioms.contains a)
      if !bad.isEmpty then ok := false
      lines := lines.push s!"statement {n}"
      lines := lines.push s!"  axioms [{", ".intercalate names.toList}]"
      lines := lines.push s!"  type {render ci.type}"
  let mut theorems := 0
  let mut declared : List Name := []
  let mut nonstandard : List Name := []
  for (n, ci) in env.constants.map₁.toList do
    match env.getModuleIdxFor? n with
    | none => pure ()
    | some idx =>
      match env.header.moduleNames[idx]? with
      | none => pure ()
      | some m =>
        if inPackage m then
          match ci with
          | .axiomInfo _ => declared := n :: declared
          | _ =>
            if ci.isTheorem then
              theorems := theorems + 1
              for a in (← collectAxioms n) do
                if !standardAxioms.contains a then nonstandard := a :: nonstandard
  if !declared.isEmpty || !nonstandard.isEmpty then ok := false
  lines := lines.push "package OpenCDR* and Gate"
  lines := lines.push s!"  theorems {theorems}"
  lines := lines.push s!"  declared axioms {declared.length}"
  lines := lines.push s!"  non-standard axioms used by theorems {nonstandard.length}"
  let closed := closure env statements {}
  lines := lines.push s!"closure {closed.size} constants"
  return { text := "\n".intercalate lines.toList ++ "\n", dump := dump env closed.toList, ok := ok }

def main (args : List String) : IO UInt32 := do
  let dumpPath ← match args with
    | [p] => pure p
    | _ => do
      IO.eprintln "usage: checker <closure dump file>"
      return 2
  Lean.initSearchPath (← Lean.findSysroot)
  let env ← importModules #[{ module := `OpenCDR }, { module := `Gate }] {} 0
  let ctx : Core.Context := { fileName := "checker", fileMap := default }
  let (r, _) ← (report env).toIO ctx { env := env }
  IO.FS.writeFile dumpPath r.dump
  IO.print r.text
  return if r.ok then 0 else 1

end OpenCDR.GateChecker

def main := OpenCDR.GateChecker.main
