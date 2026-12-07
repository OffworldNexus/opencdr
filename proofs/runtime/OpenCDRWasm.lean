import OpenCDR.Verifier
import OpenCDR.IR.Tables.V1Trees

set_option compiler.extract_closed false

/-!
# The Lean half of the verifier's wasm module (#166, ADR-0004 decisions 6 and 7)

Thin `@[export]` wrappers over `OpenCDR.Verifier.step` and `finish`. They take and return only what
the C glue (`runtime/glue.c`) can build: `RawParams` and `State` as constructor objects, the window
as a `ByteArray`. The glue owns the fixed memory layout and the four wasm exports. Nothing here
decides acceptance; the verifier does.

`lookupsV1` is `Lookups.v1`: the range trees of the generated `Tables.v1` (#132: the pinned UCD 18.0.0
tables of the text predicate, ADR-0004 decision 9), written as literal constructor terms in `Tables/V1Trees.lean`
(#178, task C). The literals equal `Lookups.ofTables Tables.v1` by kernel evaluation (`AuditCases`), so the
module's table set is the shipped one. The trees are nullary constants: Lean builds them once, at
initialisation, and they are persistent for the module's life. They are not static data: a static constructor truncates
its `UInt64` fields on wasm32 unless `LEAN_EMSCRIPTEN` is defined. The row lists are not in this module.
-/

namespace OpenCDR.Wasm

open OpenCDR.IR

-- tables: generated
-- (scripts/verifier-build.sh reads this line; the module is dist/verifier/verifier.wasm)

/-- The range trees of the generated Unicode tables of the text predicate (`Tables.v1`, UCD 18.0.0). -/
def lookupsV1 : OpenCDR.IR.Verifier.Lookups := OpenCDR.IR.Verifier.Lookups.v1

@[export opencdr_lean_step]
def stepExport (raw : RawParams) (s : State) (len : UInt64) (w : ByteArray) : Option State :=
  if h : w.size ≤ CONTROL_WINDOW then
    OpenCDR.Verifier.step lookupsV1 raw s len ⟨w, h⟩
  else none

@[export opencdr_lean_finish]
def finishExport (raw : RawParams) (s : State) : Bool :=
  OpenCDR.Verifier.finish raw s

end OpenCDR.Wasm
