import OpenCDR.IR.Proofs.Sim.ParamsBytes
import OpenCDR.IR.Verifier.Machine
import OpenCDR.IR.Proofs.Sim.TextLookups

/-!
# The step contexts the machine-level iffs take (#87, T1/T2 layer 2)

The public iffs of the step take at most six binders, so their inputs are grouped here:

* `ParamBounds p`: the bounds the header lemmas assume of the decoded parameters (`layout < 256`, sides below
  `2³²`). `paramBounds_of_decode` discharges them from `decodeParams`: an accepted block is a valid block
  (`decodeParams_sound`, `ok_bounds`).
* `StepCtx`: the spec's tables `T`, the lookups `L`, the decoded parameters `p` and their bounds.
* `HeaderIn m f` and `MetaIn m f`: the machine is in phase `Header` (`Meta`) and the window `f` is within the control
  window.
* `MetaCtx`: a `StepCtx` whose lookups agree with its tables (`LookupsAgree`, `TextLookups.lean`).
* `FrameWords f`: a 36-byte header frame has tag `0x0101` and body length `28`, the bytes `stepMachine` reads.

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- The bounds the header lemmas assume of a decoded parameter value. Rules out a header lemma that holds only for a
layout or a side the decoder could not produce. -/
structure ParamBounds (p : VParams) : Prop where
  layout : p.layout.toNat < 256
  width : p.maxWidth.toNat < 2 ^ 32
  height : p.maxHeight.toNat < 2 ^ 32

/-- The context of a step: the spec's tables, the lookups, the decoded parameters and their bounds. -/
structure StepCtx where
  T : Text.Tables
  L : Lookups
  p : VParams
  bnd : ParamBounds p

/-- A machine in phase `Header` and a window within the control window. Rules out a header step on another phase
or on a window longer than `CONTROL_WINDOW`. -/
structure HeaderIn (m : Machine) (f : List UInt8) : Prop where
  phase : m.phase = phaseHeader
  window : f.length ≤ CONTROL_WINDOW

/-- A 36-byte header frame: length 36, tag `0x0101` and body length `28` (the bytes `stepMachine` reads from the
window). Rules out a frame of another kind reaching the header step. -/
structure FrameWords (f : List UInt8) : Prop where
  len : f.length = 36
  tag : OpenCDR.IR.field f 0 4 = 257
  blen : OpenCDR.IR.field f 4 4 = 28

/-- **A decoded block satisfies the header lemmas' bounds.** The decoder accepted the 32 bytes, so the spec's
`Params.ok` holds for the decoded value (`decodeParams_sound`) and bounds its layout and sides (`ok_bounds`). Rules
out a header lemma assumed for parameters the decoder could not have produced. -/
theorem paramBounds_of_decode (T : Text.Tables) (b : List UInt8) (hb : b.length = 32) (v : VParams)
    (h : decodeParams (RawParams.ofBytes b) = some v) : ParamBounds v := by
  obtain ⟨hv, hok, -⟩ := decodeParams_sound T b hb v h
  obtain ⟨hW, hH, -, hL, -, -⟩ := ok_bounds _ _ hok
  rw [← hv] at hW hH hL
  have hW' : v.maxWidth.toNat ≤ 65535 := hW
  have hH' : v.maxHeight.toNat ≤ 65535 := hH
  exact ⟨hL, by omega, by omega⟩

/-- A machine in phase `Meta` and a window within the control window. Rules out a `Meta` step on another phase or on a
window longer than `CONTROL_WINDOW`. -/
structure MetaIn (m : Machine) (f : List UInt8) : Prop where
  phase : m.phase = phaseMeta
  window : f.length ≤ CONTROL_WINDOW

/-- The context of a `Meta` step: the step's context, and lookups that agree with its tables (`Lookups.ofTables T`
does, `lookupsAgree_ofTables`; the shipped `Lookups.v1` is `Lookups.ofTables Tables.v1`, `v1_lookups_literal`). -/
structure MetaCtx extends StepCtx where
  agree : LookupsAgree T L

end OpenCDR.IR.Proofs.Sim
