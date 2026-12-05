import OpenCDR.Verifier

/-!
# The Lean half of the verifier's wasm module (#166, ADR-0004 decisions 6 and 7)

Thin `@[export]` wrappers over `OpenCDR.Verifier.step` and `finish`. They take and return only what
the C glue (`runtime/glue.c`) can build: `RawParams` and `State` as constructor objects, the window
as a `ByteArray`. The glue owns the fixed memory layout and the four wasm exports. Nothing here
decides acceptance; the verifier does.

`tablesFor` is a **placeholder** until the generated `Tables.v1` lands (slice 2 of #86). A module
built from it is a pipeline artefact, never the shipped verifier, and `scripts/verifier-build.sh`
records that in its manifest.
-/

namespace OpenCDR.Wasm

open OpenCDR.IR

-- tables: placeholder
-- (scripts/verifier-build.sh reads this line: `generated` allows dist/verifier/verifier.wasm)

/-- PLACEHOLDER: ASCII only, no combining marks, no joining types, no emoji bases. Replace with the
generated `Tables.v1` (slice 2 of #86) before any hash is pinned for release. -/
def tablesFor (_ : Unit) : OpenCDR.IR.Text.Tables :=
  { allowed := [(0x20, 0x7E)], ccc := [], joining := [], emojiVsBases := [] }

@[export opencdr_lean_step]
def stepExport (raw : RawParams) (s : State) (len : UInt64) (w : ByteArray) : Option State :=
  if h : w.size ≤ CONTROL_WINDOW then
    OpenCDR.Verifier.step (tablesFor ()) raw s len ⟨w, h⟩
  else none

@[export opencdr_lean_finish]
def finishExport (raw : RawParams) (s : State) : Bool :=
  OpenCDR.Verifier.finish raw s

end OpenCDR.Wasm
