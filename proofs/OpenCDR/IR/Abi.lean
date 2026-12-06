import OpenCDR.IR.Wire

set_option compiler.extract_closed false

/-!
# The verifier's ABI and the host's threading (ADR-0001 decision 6)

What the host does, modelled exactly: it admits a frame only if `8 ≤ len ≤ MAX_FRAME_BYTES`
(checked import, before the verifier), gives the verifier the 32 parameter bytes, the 64-byte state
it returned last time (64 zero bytes at first) and the first `min(len, CONTROL_WINDOW)` frame bytes,
and accepts the document iff every step returns `0` and `opencdr_verify_end` returns `0`.

The verifier is abstract here: `VerifierAbi` is the signature a Lean verifier (#87) implements.
Nothing in this file depends on how it does it.
-/

namespace OpenCDR.IR

/-- The 64-byte state record as eight little-endian `u64` words. The host never reads it. -/
structure State where
  w0 : UInt64
  w1 : UInt64
  w2 : UInt64
  w3 : UInt64
  w4 : UInt64
  w5 : UInt64
  w6 : UInt64
  w7 : UInt64
  deriving DecidableEq, Repr

/-- A zero word, named and not inlined: a constructor whose fields are all literals is written by the compiler as
static data, and a `UInt64` field of such an object is truncated on wasm32 (ir-proofs.md section 6, F1). -/
@[noinline] def zeroWord : UInt64 := 0

/-- The host's initial state: 64 zero bytes. -/
def State.zero : State := ⟨zeroWord, zeroWord, zeroWord, zeroWord, zeroWord, zeroWord, zeroWord, zeroWord⟩

/-- The parameter bytes the host writes (ADR-0001 decision 6, as amended by #181): 32. -/
def PARAMS_BYTES : Nat := 32

/-- The 32 parameter bytes as four little-endian `u64` words (the glue's only reading of them). -/
structure RawParams where
  w0 : UInt64
  w1 : UInt64
  w2 : UInt64
  w3 : UInt64
  deriving DecidableEq, Repr

def RawParams.ofBytes (b : List UInt8) : RawParams :=
  ⟨UInt64.ofNat (field b 0 8), UInt64.ofNat (field b 8 8), UInt64.ofNat (field b 16 8),
    UInt64.ofNat (field b 24 8)⟩

/-- The frame bytes the verifier may read: never more than `CONTROL_WINDOW`. -/
structure Window where
  bytes : ByteArray
  small : bytes.size ≤ CONTROL_WINDOW

/-- The verifier's signature: what the glue exports as `opencdr_verify_step` and
`opencdr_verify_end`. `step` returns `none` for any non-zero code, `some s'` for `0` and the next state.
Bounded work is not a field here: no Lean statement can observe work, so it is enforced by the
verifier-subset audit and measured as fuel (ADR-0004 decisions 3 and 4, T3). -/
structure VerifierAbi where
  step : RawParams → State → UInt64 → Window → Option State
  finish : RawParams → State → Bool

theorem take_window_small (f : Frame) :
    (ByteArray.mk (f.take CONTROL_WINDOW).toArray).size ≤ CONTROL_WINDOW := by
  simp only [ByteArray.size, List.size_toArray, List.length_take]
  exact Nat.min_le_left _ _

/-- What the host copies into the window for a frame. -/
def window (f : Frame) : Window := ⟨⟨(f.take CONTROL_WINDOW).toArray⟩, take_window_small f⟩

/-- The checked import's per-frame cap (ADR-0001 decision 4; ADR-0003 `max_ir_frame_bytes`). -/
def hostAdmits (f : Frame) : Bool := FRAME_HEADER ≤ f.length && f.length ≤ MAX_FRAME_BYTES

/-- The host's threading of the state through one document's frames. -/
def run (V : VerifierAbi) (raw : RawParams) : State → List Frame → Option State
  | s, [] => some s
  | s, f :: fs =>
    if hostAdmits f then
      match V.step raw s (UInt64.ofNat f.length) (window f) with
      | some s' => run V raw s' fs
      | none => none
    else none

/-- **Accepted**: every step returned `0` and `opencdr_verify_end` returned `0`. -/
def Accepts (V : VerifierAbi) (raw : RawParams) (frames : List Frame) : Prop :=
  ∃ s, run V raw State.zero frames = some s ∧ V.finish raw s = true

end OpenCDR.IR
