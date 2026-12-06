import OpenCDR.IR.Abi
import OpenCDR.IR.Verifier.Bytes

set_option compiler.extract_closed false

/-!
# Layouts, colour spaces and the 32 parameter bytes (IR v1: ADR-0002 decisions 2, 3 and 8; #181)

The v1 tables are restated here rather than imported from `Spec.lean`, so the verifier stays an
independent implementation. `Cases` checks that they agree with the spec's tables.
-/

namespace OpenCDR.IR.Verifier

/-- Bytes per pixel of layout `code` (codes 1-8 are final); `0` for any other code. -/
def pixelBytes (code : UInt64) : UInt64 :=
  if decide (code = 1) then 3
  else if decide (code = 2) then 4
  else if decide (code = 3) then 1
  else if decide (code = 4) then 2
  else if decide (code = 5) then 6
  else if decide (code = 6) then 8
  else if decide (code = 7) then 2
  else if decide (code = 8) then 4
  else 0

/-- Bytes per sample: codes 1-4 are 8 bit, codes 5-8 are 16 bit (the codes of `pixelBytes`). -/
def depthBytes (code : UInt64) : UInt64 := if leW code 4 then 1 else 2

/-- An RGB layout, whose alpha twin (`code + 1`) is RGBA at the same depth: codes 1 and 5 in v1. -/
def isRGB (code : UInt64) : Bool := decide (code = 1) || decide (code = 5)

/-- Minimum sample bytes of an enabled colour space (ADR-0002 decision 3: 1 sRGB and 2 Display P3,
both from 8 bit); `0` for a code that is not enabled. -/
def colourMinDepth (cs : UInt64) : UInt64 :=
  if decide (cs = 1) || decide (cs = 2) then 1 else 0

/-- The colour space is enabled and the layout is deep enough to carry it (`Profile.colorFits`).
Every enabled row needs one byte, and every valid layout has at least one. -/
def colourFits (cs layout : UInt64) : Bool :=
  decide (colourMinDepth cs ≠ 0) && decide (pixelBytes layout ≠ 0)
    && leW (colourMinDepth cs) (depthBytes layout)

/-- The policy's parameters, validated by `decodeParams` (`Params.ok`). -/
structure VParams where
  maxWidth : UInt64
  maxHeight : UInt64
  colour : UInt64
  layout : UInt64
  animation : Bool
  metaMode : UInt64
  pages : Bool
  alphaTwin : Bool
  maxPixels : UInt64
  /-- `meta_fields` (#181): bit `id − 1` set means the `Meta` field `id` may appear. -/
  metaMask : UInt64

/-- The 32 parameter bytes as the host passes them (ADR-0001 decision 6, #181). Refuses a version or
kind other than 1, a reserved flag bit (5-7), an unknown metadata mode, a side above 65,535, a layout
outside the table, a colour space the profile does not enable, an alpha twin on a layout without one,
a mask with a bit at 14 or above (which includes every byte from 26 to 31), and a mask that is zero
exactly when the metadata mode is not `none` (the implication in each direction). -/
def decodeParams (raw : OpenCDR.IR.RawParams) : Option VParams := do
  let flags := (raw.w1 >>> 48) &&& 0xFFFF
  let p : VParams :=
    { maxWidth := raw.w0 >>> 32
      maxHeight := raw.w1 &&& 0xFFFFFFFF
      colour := (raw.w1 >>> 32) &&& 0xFFFF
      layout := flags >>> 8
      animation := decide ((flags &&& 1) = 1)
      metaMode := (flags >>> 1) &&& 3
      pages := decide ((flags &&& 8) = 8)
      alphaTwin := decide ((flags &&& 16) = 16)
      maxPixels := raw.w2
      metaMask := raw.w3 }
  -- the mode is `none` only when the mask is zero, and the mask is zero only when the mode is `none`
  let noneMode := decide (p.metaMode = 0)
  let zeroMask := decide (p.metaMask = 0)
  need (decide ((raw.w0 &&& 0xFFFF) = 1) && decide (((raw.w0 >>> 16) &&& 0xFFFF) = 1)
    && decide ((flags &&& 0xE0) = 0) && leW p.metaMode 2 && leW p.maxWidth 65535
    && leW p.maxHeight 65535 && colourFits p.colour p.layout && (!p.alphaTwin || isRGB p.layout)
    && decide ((raw.w3 >>> 14) = 0) && (!noneMode || zeroMask) && (!zeroMask || noneMode))
  pure p

end OpenCDR.IR.Verifier
