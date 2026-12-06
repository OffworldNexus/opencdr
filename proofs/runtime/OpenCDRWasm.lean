import OpenCDR.Verifier
import OpenCDR.IR.Tables.V1

/-!
# The Lean half of the verifier's wasm module (#166, ADR-0004 decisions 6 and 7)

Thin `@[export]` wrappers over `OpenCDR.Verifier.step` and `finish`. They take and return only what
the C glue (`runtime/glue.c`) can build: `RawParams` and `State` as constructor objects, the window
as a `ByteArray`. The glue owns the fixed memory layout and the four wasm exports. Nothing here
decides acceptance; the verifier does.

`lookupsFor` is the balanced range trees of the generated `Tables.v1` (#132: the pinned UCD 18.0.0
tables of the text predicate, ADR-0004 decision 9; #245: `Lookups.ofTables`). It is a closed term, so
the module builds the trees once, at initialisation, and every step reads them. The module built from
it is the shipped verifier's table set.
-/

namespace OpenCDR.Wasm

open OpenCDR.IR

-- tables: generated
-- (scripts/verifier-build.sh reads this line; the module is dist/verifier/verifier.wasm)

/-- The range trees of the generated Unicode tables of the text predicate (`Tables.v1`, UCD 18.0.0). -/
def lookupsFor (_ : Unit) : OpenCDR.IR.Verifier.Lookups :=
  OpenCDR.IR.Verifier.Lookups.ofTables OpenCDR.IR.Text.Tables.v1

@[export opencdr_lean_step]
def stepExport (raw : RawParams) (s : State) (len : UInt64) (w : ByteArray) : Option State :=
  if h : w.size ≤ CONTROL_WINDOW then
    OpenCDR.Verifier.step (lookupsFor ()) raw s len ⟨w, h⟩
  else none

@[export opencdr_lean_finish]
def finishExport (raw : RawParams) (s : State) : Bool :=
  OpenCDR.Verifier.finish raw s

end OpenCDR.Wasm
