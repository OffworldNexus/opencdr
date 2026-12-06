import OpenCDR.Verifier
import OpenCDR.IR.Cases

/-!
# The shipped verifier, evaluated by the kernel (ADR-0004; #165)

Every case runs the verifier through `Abi.run` (frames, with the host's admission) or through `step`
on a synthetic window (large geometry, hostile lengths). Most cases are paired with the spec's
`safeIRb` on the same input (`verdict`): the verifier's verdict and the spec's must be equal. The
tables are `Cases.fixture`, the parameters and streams are those of `OpenCDR.IR.Cases`.

The verifier mirrors `Text.lean`'s rules one-to-one, so these equalities (and the constant checks
below) are what ties the two together. T1 and T2, the proofs of soundness and completeness, are #87.
-/

namespace OpenCDR.Verifier.Cases

open OpenCDR.IR OpenCDR.IR.Cases OpenCDR.IR.Text

set_option maxRecDepth 10000

abbrev vf : VerifierAbi := OpenCDR.Verifier.build fixture

/-- The 32 parameter bytes, as the host passes them. -/
def raw (p : Params) : RawParams := RawParams.ofBytes p.bytes

/-- Raw parameters written field by field (version, kind, sides, colour space, flags, pixels, and
`meta_fields` at offset 24 as a whole `u64`, so a value above 14 bits reaches bytes 26–31), for
hostile values the `Params` type cannot carry. `mf` defaults to zero, the mask of `none`. -/
def rawOf (ver kind mw mh cs flags mp : Nat) (mf : Nat := 0) : RawParams :=
  RawParams.ofBytes (u16 ver ++ u16 kind ++ u32 mw ++ u32 mh ++ u16 cs ++ u16 flags ++ u64 mp ++ u64 mf)

/-- Frame-level acceptance: the host's threading (`run`) and the final test (`finish`). -/
def acceptsB (V : VerifierAbi) (r : RawParams) (frames : List Frame) : Bool :=
  match run V r State.zero frames with
  | some s => V.finish r s
  | none => false

theorem accepts_of_b {V : VerifierAbi} {r : RawParams} {fs : List Frame}
    (h : acceptsB V r fs = true) : Accepts V r fs := by
  unfold acceptsB at h
  split at h
  · rename_i s hs
    exact ⟨s, hs, h⟩
  · simp at h

/-- The verifier's verdict and the spec's `safeIRb` on one input, as a pair: a case is
`verdict p fs = (true, true)` or `(false, false)`, so a disagreement is a failing example. -/
def verdict (p : Params) (fs : List Frame) : Bool × Bool :=
  (acceptsB vf (raw p) fs, safeIRb P p fs)

/-- A window holding exactly `bs` (the host's copy: its first `min(len, 4096)` bytes). -/
def winOf (bs : List UInt8) (h : bs.length ≤ CONTROL_WINDOW) : Window :=
  ⟨⟨bs.toArray⟩, by simpa [ByteArray.size] using h⟩

theorem le_length : ∀ (k n : Nat), (le n k).length = k
  | 0, _ => rfl
  | k + 1, n => by simp [le, le_length k]

theorem u32_length (n : Nat) : (u32 n).length = 4 := le_length 4 n

/-- A `Rows` window: its tag and body length only, the samples are never read. -/
def rowsWin (blen : Nat) : Window :=
  winOf (u32 0x0104 ++ u32 blen) (by simp [u32_length, CONTROL_WINDOW])

/-- Steps through `(len, window)` items; `none` at the first refusal. -/
def stepAll (V : VerifierAbi) (r : RawParams) : State → List (UInt64 × Window) → Option State
  | s, [] => some s
  | s, (len, w) :: rest =>
    match V.step r s len w with
    | some s' => stepAll V r s' rest
    | none => none

/-- The items of a list of frames, as the host hands them over. -/
def items (fs : List Frame) : List (UInt64 × Window) :=
  fs.map fun f => (UInt64.ofNat f.length, window f)

def seqB (V : VerifierAbi) (r : RawParams) (xs : List (UInt64 × Window)) : Bool :=
  match stepAll V r State.zero xs with
  | some s => V.finish r s
  | none => false

/-! ### Constants and tables: the verifier's copies agree with the spec's -/

example : OpenCDR.IR.Verifier.tagHeader.toNat = TAG_HEADER := by decide +kernel
example : OpenCDR.IR.Verifier.tagMeta.toNat = TAG_META := by decide +kernel
example : OpenCDR.IR.Verifier.tagFrameStart.toNat = TAG_FRAMESTART := by decide +kernel
example : OpenCDR.IR.Verifier.tagRows.toNat = TAG_ROWS := by decide +kernel
example : OpenCDR.IR.Verifier.tagEnd.toNat = TAG_END := by decide +kernel
example : OpenCDR.IR.Verifier.zwj.toNat = ZWJ := by decide +kernel
example : OpenCDR.IR.Verifier.zwnj.toNat = ZWNJ := by decide +kernel
example : OpenCDR.IR.Verifier.lrm.toNat = LRM := by decide +kernel
example : OpenCDR.IR.Verifier.rlm.toNat = RLM := by decide +kernel
example : OpenCDR.IR.Verifier.alm.toNat = ALM := by decide +kernel
example : OpenCDR.IR.Verifier.lri.toNat = LRI := by decide +kernel
example : OpenCDR.IR.Verifier.rli.toNat = RLI := by decide +kernel
example : OpenCDR.IR.Verifier.fsi.toNat = FSI := by decide +kernel
example : OpenCDR.IR.Verifier.pdi.toNat = PDI := by decide +kernel
example : OpenCDR.IR.Verifier.vs15.toNat = VS15 := by decide +kernel
example : OpenCDR.IR.Verifier.vs16.toNat = VS16 := by decide +kernel
example : OpenCDR.IR.Verifier.viramaCcc.toNat = VIRAMA_CCC := by decide +kernel
example : OpenCDR.IR.Verifier.maxIsolateDepth.toNat = MAX_ISOLATE_DEPTH := by decide +kernel
example : OpenCDR.IR.Verifier.transparent = OpenCDR.IR.Verifier.joinCode JoiningType.T := by decide +kernel
example : OpenCDR.IR.Verifier.hardDenyRanges = OpenCDR.IR.Text.hardDenyRanges := by decide +kernel
example : OpenCDR.IR.Verifier.beginFrame = OpenCDR.IR.beginFrame := by decide +kernel
example : OpenCDR.IR.Verifier.bandBytes.toNat = BAND_BYTES := by decide +kernel
example : OpenCDR.IR.Verifier.maxDelayMs.toNat = MAX_DELAY_MS := by decide +kernel
example : OpenCDR.IR.Verifier.maxLoop.toNat = MAX_LOOP := by decide +kernel
example : (List.range 10).all (fun c =>
    (OpenCDR.IR.Verifier.pixelBytes (UInt64.ofNat c)).toNat
      == ((layoutsV1.lookup c).map Layout.bytesPerPixel).getD 0) = true := by decide +kernel
-- `depthBytes` is read only for a valid layout code (1-8), so codes 0 and 9 are not compared.
example : [1, 2, 3, 4, 5, 6, 7, 8].all (fun c =>
    (OpenCDR.IR.Verifier.depthBytes (UInt64.ofNat c)).toNat
      == ((layoutsV1.lookup c).map fun l => l.depth.bytes).getD 0) = true := by decide +kernel
example : (List.range 16).all (fun c =>
    (OpenCDR.IR.Verifier.colourMinDepth (UInt64.ofNat c)).toNat
      == ((colorSpacesV1.lookup c).map Depth.bytes).getD 0) = true := by decide +kernel
example : (List.range 10).filter (fun c => OpenCDR.IR.Verifier.isRGB (UInt64.ofNat c))
    = (List.range 10).filter (alphaTwinIn layoutsV1) := by decide +kernel

/-- The borrow form of `<` agrees with `Nat` order on boundary values (the verifier has no `<`). -/
def edges : List UInt64 :=
  [0, 1, 2, 3, 15, 16, 255, 256, 65534, 65535, 65536, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF,
   0x100000000, 0x7FFFFFFFFFFFFFFF, 0x8000000000000000, 0xFFFFFFFFFFFFFFFE, 0xFFFFFFFFFFFFFFFF]

example : edges.all (fun a => edges.all (fun b =>
    OpenCDR.IR.Verifier.ltW a b == decide (a.toNat < b.toNat)
      && OpenCDR.IR.Verifier.leW a b == decide (a.toNat ≤ b.toNat))) = true := by decide +kernel

/-- The change points of `hardDeny` (both readings): the start and the end-plus-one of every hard-deny
range, the surrogate block, the two noncharacter blocks, and for each plane (`0..17`, so the range
up to U+110000 is covered) the start of the plane and its `FFFE` point. Both verdicts are unions of
intervals whose ends are in this list, so each is constant from one breakpoint to the next, and
agreeing at every breakpoint is agreeing at every code point up to U+110000 and beyond.

An exhaustive byte-wise kernel run over all 1,114,112 code points was measured and timed out at
16,384 code points, so the check uses the breakpoints instead. -/
def hardDenyBreakpoints : List Nat :=
  [0] ++ hardDenyRanges.map (·.1) ++ hardDenyRanges.map (fun r => r.2 + 1)
    ++ [0xD800, 0xE000, 0xFDD0, 0xFDF0]
    ++ (List.range 18).map (fun p => p * 0x10000)
    ++ (List.range 18).map (fun p => p * 0x10000 + 0xFFFE)

example : hardDenyBreakpoints.all (fun c =>
    OpenCDR.IR.Verifier.hardDeny (OpenCDR.IR.Verifier.Lookups.ofTables fixture) (UInt64.ofNat c)
      == OpenCDR.IR.Text.hardDeny c) = true := by
  decide +kernel

/-! ### Accepted: each canonical v1 shape, and the boundaries -/

example : verdict (params 3) (serialise gray8) = (true, true) := by decide +kernel
example : verdict (params 2) (serialise rgba8) = (true, true) := by decide +kernel
example : verdict (params 6) (serialise rgba16) = (true, true) := by decide +kernel
example : Accepts vf (raw (params 3)) (serialise gray8) := accepts_of_b (by decide +kernel)

-- two pages (the pages flag), narrow and wide pages of one layout, a still under a Display P3 row
example : verdict pagesOn tw = (true, true) := by decide +kernel
example : verdict pagesOn (serialise ⟨[], narrow.pages ++ wide.pages⟩) = (true, true) := by decide +kernel
example : verdict (twin 1) (serialise rgb8) = (true, true) := by decide +kernel
example : verdict (twin 1) (serialise rgba8) = (true, true) := by decide +kernel
example : verdict (twin 5) (serialise rgb16) = (true, true) := by decide +kernel
example : verdict (twin 5) (serialise rgba16) = (true, true) := by decide +kernel
example : verdict { params 3 with colorSpace := 2 } (serialise (still 1 1 3 [[0x7F]] 2)) = (true, true) := by
  decide +kernel
example : verdict { params 2 with animation := true }
    (serialise (still 2 1 2 [[0xFF, 0xFE, 0x80, 0x00, 0xC0, 0xAF, 0xED, 0xA0]])) = (true, true) := by
  decide +kernel

-- an animated stream (animation flag), each frame a full canvas; the boundaries of delay and loop
example : verdict { params 3 with animation := true }
    (serialise ⟨[], [⟨1, 1, 3, 1, 2, 0, [⟨100, [[0]]⟩, ⟨100, [[0]]⟩]⟩]⟩) = (true, true) := by decide +kernel
example : verdict { params 3 with animation := true }
    (serialise ⟨[], [⟨1, 1, 3, 1, 2, 65535, [⟨655350, [[0]]⟩, ⟨0, [[0]]⟩]⟩]⟩) = (true, true) := by
  decide +kernel

-- metadata: opted in, the typed fields accepted at their bounds
example : verdict pk (serialise (withMeta [make, iso])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [])) = (true, true) := by decide +kernel
example : verdict { pk with metaMode := .external } (serialise (withMeta [make])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x0628, ZWNJ, 0x0627])⟩])) = (true, true) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x0915, 0x094D, ZWJ, 0x0937])⟩])) =
    (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [FSI, 0x61, LRI, RLI, FSI, 0x62, PDI, PDI, PDI, PDI])⟩])) =
    (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x2764, VS16])⟩])) = (true, true) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x61, 0x0316, 0x0315])⟩])) = (true, true) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨8, .utcOffset (-720)⟩])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨8, .utcOffset 840⟩])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨7, .dateTime 2024 2 29 23 59 59⟩])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨13, .gps (-900000000) 1800000000⟩])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨14, .altitude (-1000000000)⟩])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨11, .count 16777215⟩])) = (true, true) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (List.replicate 64 0x61)⟩])) = (true, true) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨4, .text (List.replicate 256 0x61)⟩])) = (true, true) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨6, .text (List.replicate 1024 0x61)⟩])) = (true, true) := by
  decide +kernel

/-- A full metadata set: all 14 fields, ascending, each once, every value in range and reduced. -/
def full14 : List MetaEntry :=
  [⟨1, .text (utf8EncodeAll [0x43, 0x61, 0x6D])⟩, ⟨2, .text (utf8EncodeAll [0x4D, 0x6F, 0x64])⟩,
   ⟨3, .text (utf8EncodeAll [0x4C, 0x65, 0x6E, 0x73])⟩, ⟨4, .text (utf8EncodeAll [0x41, 0x72])⟩,
   ⟨5, .text (utf8EncodeAll [0x28, 0x43, 0x29, 0x20, 0x31])⟩,
   ⟨6, .text (utf8EncodeAll [0x44, 0x65, 0x73])⟩, ⟨7, .dateTime 2024 1 2 3 4 5⟩,
   ⟨8, .utcOffset 60⟩, ⟨9, .rational 1 250⟩, ⟨10, .rational 14 5⟩, ⟨11, .count 400⟩,
   ⟨12, .rational 50 1⟩, ⟨13, .gps 0 0⟩, ⟨14, .altitude 100⟩]

example : verdict pk (serialise (withMeta full14)) = (true, true) := by decide +kernel

/-! ### Refused: every malformed shape of `TESTING_PLAN` §8 -/

-- Grammar and framing: truncated frame, truncated stream, trailing frame after End, unknown tag,
-- Rows before FrameStart, a repeated header, a body byte after End, no frames at all, a second
-- Begin mid-stream.
def truncHdr : List Frame := g.set 1 (frame TAG_HEADER ((body (g.getD 1 [])).take 27))
example : verdict (params 3) truncHdr = (false, false) := by decide +kernel
example : verdict (params 3) (g.take 4) = (false, false) := by decide +kernel
example : verdict (params 3) (g ++ [g.getD 4 []]) = (false, false) := by decide +kernel
example : verdict (params 3) (g.set 2 (retag 0x0105 (g.getD 2 []))) = (false, false) := by decide +kernel
example : verdict (params 3) (g.take 2 ++ [g.getD 3 [], g.getD 2 [], g.getD 4 []]) = (false, false) := by
  decide +kernel
example : verdict (params 3) (g.take 2 ++ [g.getD 1 []] ++ g.drop 2) = (false, false) := by decide +kernel
example : verdict (params 3) (g.take 1 ++ [beginFrame] ++ g.drop 1) = (false, false) := by decide +kernel
example : verdict (params 3) (g.set 4 (frame TAG_END [0])) = (false, false) := by decide +kernel
example : verdict (params 3) [] = (false, false) := by decide +kernel
example : verdict (params 3) [beginFrame] = (false, false) := by decide +kernel

-- Begin: the magic, ir_version and kind, in order.
example : verdict (params 3) (g.set 0 (frame TAG_BEGIN (u16 1 ++ u16 1 ++ MAGIC))) = (false, false) := by
  decide +kernel
example : verdict (params 3) (g.set 0 (frame TAG_BEGIN (MAGIC ++ u16 2 ++ u16 1))) = (false, false) := by
  decide +kernel
example : verdict (params 3) (g.set 0 (frame TAG_BEGIN (MAGIC ++ u16 1 ++ u16 2))) = (false, false) := by
  decide +kernel

-- Counts that do not multiply out, and declared counts the stream does not meet.
example : verdict (params 3) (serialise ⟨[], [⟨1, 1, 3, 1, 2, 0, [⟨0, [[0]]⟩, ⟨0, [[0]]⟩]⟩]⟩) = (false, false) := by
  decide +kernel
example : verdict { params 3 with animation := true }
    (serialise ⟨[], [⟨1, 1, 3, 1, 2, 0, [⟨100, [[0]]⟩]⟩]⟩) = (false, false) := by decide +kernel
example : verdict pagesOn (tw.take 4 ++ [endFrame]) = (false, false) := by decide +kernel
example : verdict (params 3) tw = (false, false) := by decide +kernel
example : verdict pk ((serialise (withMeta [make, iso])).set 1 (hdr 1 1 3 1 1 1)) = (false, false) := by
  decide +kernel
example : verdict { pk with pages := true } (tw.take 5 ++ [metaFrame make] ++ tw.drop 5) = (false, false) := by
  decide +kernel
example : verdict (params 3) (serialise ⟨[], [⟨1, 1, 3, 1, 1, 0, [⟨40, [[0]]⟩]⟩]⟩) = (false, false) := by
  decide +kernel
example : verdict { params 3 with animation := true }
    (serialise ⟨[], [⟨1, 1, 3, 1, 2, 0, [⟨655351, [[0]]⟩, ⟨0, [[0]]⟩]⟩]⟩) = (false, false) := by decide +kernel
example : verdict { params 3 with animation := true }
    (serialise ⟨[], [⟨1, 1, 3, 1, 2, 65536, [⟨0, [[0]]⟩, ⟨0, [[0]]⟩]⟩]⟩) = (false, false) := by decide +kernel
example : verdict (params 3) (g.set 1 (frame TAG_HEADER (body (g.getD 1 []) ++ [0]))) = (false, false) := by
  decide +kernel

-- A later header carrying a page count or a meta count; a layout switch between pages; a first
-- header declaring 2^32 - 1 pages, cut short.
example : verdict pagesOn (tw.set 4 (hdr 1 1 3 1 0 1)) = (false, false) := by decide +kernel
example : verdict { pk with pages := true } (tw.set 4 (hdr 1 1 3 1 1 0)) = (false, false) := by decide +kernel
example : verdict twinPages (serialise ⟨[], rgb8.pages ++ rgba8.pages⟩) = (false, false) := by decide +kernel
example : verdict pagesOn ((tw.set 1 (hdr 1 1 3 1 0 (2 ^ 32 - 1))).take 4 ++ [endFrame]) = (false, false) := by
  decide +kernel

-- Hostile u32 fields, 2^31 and 2^32 - 1: refused, never wrapped and never a trap.
example : verdict (params 3) (serialise (still (2 ^ 31) 1 3 [[0]])) = (false, false) := by decide +kernel
example : verdict (params 3) (g.set 1 (hdr 1 1 3 (2 ^ 32 - 1) 0 1)) = (false, false) := by decide +kernel
example : verdict (params 3) (g.set 1 (hdr 1 1 3 1 0 (2 ^ 32 - 1))) = (false, false) := by decide +kernel
example : verdict (params 3) (g.set 1 (hdr 1 (2 ^ 32 - 1) 3 1 0 1)) = (false, false) := by decide +kernel
example : verdict (params 3) (g.set 1 (hdr 1 1 3 1 (2 ^ 32 - 1) 1)) = (false, false) := by decide +kernel
example : verdict { params 3 with animation := true }
    (g.set 1 (frame TAG_HEADER (u32 1 ++ u32 1 ++ u16 3 ++ u16 1 ++ u32 1 ++ u32 (2 ^ 32 - 1) ++ u32 0 ++ u32 1)))
    = (false, false) := by decide +kernel

-- Geometry and parameters: over max width, over max pixels, layout 6 against 3, layouts 0 and 9,
-- a colour space other than the policy's, the reserved codes 3 and 4, and a band one byte off.
example : verdict (params 3) (serialise (still 17 1 3 [List.replicate 17 0])) = (false, false) := by
  decide +kernel
example : verdict { params 3 with maxPixels := 15 } (serialise (still 4 4 3 [List.replicate 16 0])) =
    (false, false) := by decide +kernel
example : verdict (params 3) (serialise rgba16) = (false, false) := by decide +kernel
example : verdict (params 3) (serialise (still 1 1 9 [[0]])) = (false, false) := by decide +kernel
example : verdict (params 3) (serialise (still 1 1 0 [[0]])) = (false, false) := by decide +kernel
example : verdict (params 3) (serialise (still 1 1 3 [[0x7F]] 2)) = (false, false) := by decide +kernel
example : verdict { params 5 with colorSpace := 4 } (serialise (still 1 1 5 [[1, 2, 3, 4, 5, 6]] 4)) =
    (false, false) := by decide +kernel
example : verdict { params 3 with colorSpace := 3 } (serialise (still 1 1 3 [[0x7F]] 3)) = (false, false) := by
  decide +kernel
example : verdict (params 3) (serialise (still 1 1 3 [[0x7F, 0]])) = (false, false) := by decide +kernel
example : verdict (params 3) (serialise (still 1 1 3 [[]])) = (false, false) := by decide +kernel

-- Metadata: out of order, repeated, unreduced, zero, impossible date, bad offset, bidi override,
-- empty text, stray PDI, unclosed isolate, depth 5, ZWJ without virama, VS after a non-base, VS1,
-- hard deny, marks out of order, unknown id, out-of-range GPS, altitude, ISO, over the cap, and
-- metadata with no opt-in.
example : verdict pk (serialise (withMeta [iso, make])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [make, make])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨9, .rational 2 4⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨11, .count 0⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨7, .dateTime 2023 2 29 0 0 0⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨7, .dateTime 2023 13 1 0 0 0⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨8, .utcOffset 7⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨8, .utcOffset 841⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨8, .utcOffset (-735)⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x202E, 0x61])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text []⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [PDI, 0x61])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [LRI, 0x61])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [LRI, LRI, LRI, LRI, LRI, 0x61, PDI, PDI, PDI, PDI, PDI])⟩])) =
    (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x0915, ZWJ, 0x0937])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x61, VS16])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x2764, 0xFE00])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x61, 0x180B])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x61, 0x0315, 0x0316])⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨15, .count 1⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨13, .gps 900000001 0⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨14, .altitude 1000000001⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨11, .count 16777216⟩])) = (false, false) := by decide +kernel
example : verdict (params 3) (serialise (withMeta [make])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text (List.replicate 65 0x61)⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨4, .text (List.replicate 257 0x61)⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨6, .text (List.replicate 1025 0x61)⟩])) = (false, false) := by
  decide +kernel

-- UTF-8 inside a text field: an overlong three-byte form, a surrogate, a value above U+10FFFF, a
-- truncated sequence, a stray continuation byte.
example : verdict pk (serialise (withMeta [⟨1, .text [0xE0, 0x80, 0xAF]⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text [0xED, 0xA0, 0x80]⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text [0xF4, 0x90, 0x80, 0x80]⟩])) = (false, false) := by
  decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text [0xE2, 0x82]⟩])) = (false, false) := by decide +kernel
example : verdict pk (serialise (withMeta [⟨1, .text [0x80]⟩])) = (false, false) := by decide +kernel

-- A text field whose declared u16 length differs from its frame length (both directions).
example : verdict pk ((serialise (withMeta [make])).set 2 (frame TAG_META (u16 1 ++ u16 5 ++ [0x61, 0x62]))) =
    (false, false) := by decide +kernel
example : verdict pk ((serialise (withMeta [make])).set 2 (frame TAG_META (u16 1 ++ u16 1 ++ [0x61, 0x62]))) =
    (false, false) := by decide +kernel

/-! ### Refused at the parameter level (the raw bytes the host passes) -/

example : acceptsB vf (rawOf 1 1 16 16 1 (3 * 256) 256) (serialise gray8) = true := by decide +kernel
example : acceptsB vf (rawOf 2 1 16 16 1 (3 * 256) 256) (serialise gray8) = false := by decide +kernel
example : acceptsB vf (rawOf 1 2 16 16 1 (3 * 256) 256) (serialise gray8) = false := by decide +kernel
example : acceptsB vf (rawOf 1 1 16 16 1 (3 * 256 + 0x20) 256) (serialise gray8) = false := by decide +kernel
example : acceptsB vf (rawOf 1 1 16 16 1 (3 * 256 + 6) 256) (serialise gray8) = false := by decide +kernel
example : acceptsB vf (rawOf 1 1 65536 16 1 (3 * 256) 256) (serialise gray8) = false := by decide +kernel
example : acceptsB vf (rawOf 1 1 16 16 1 0 256) (serialise gray8) = false := by decide +kernel
example : acceptsB vf (rawOf 1 1 16 16 1 (3 * 256 + 16) 256) (serialise gray8) = false := by decide +kernel
example : acceptsB vf (rawOf 1 1 16 16 3 (3 * 256) 256) (serialise gray8) = false := by decide +kernel

/-! The metadata field mask (#181) is in `VerifierMaskCases`. -/

/-! ### Step-level: large geometry, hostile lengths, the window tail

Each frame is judged from its header and derived length only: a 65,535-wide page's `Rows` lengths are
checked without building the frames. -/

def rawBig : RawParams := rawOf 1 1 65535 65535 1 256 (2 ^ 64 - 1)

-- A 65535 × 3 RGB8 page: bands of two rows (393,210 bytes) then one row (196,605 bytes).
def bigPrefix : List (UInt64 × Window) :=
  [(UInt64.ofNat beginFrame.length, window beginFrame),
   (UInt64.ofNat (hdr 65535 3 1 1 0 1).length, window (hdr 65535 3 1 1 0 1)),
   (UInt64.ofNat (frame TAG_FRAMESTART (u32 0)).length, window (frame TAG_FRAMESTART (u32 0)))]

example : seqB vf rawBig (bigPrefix ++ [(UInt64.ofNat (8 + 393210), rowsWin 393210),
    (UInt64.ofNat (8 + 196605), rowsWin 196605), (8, winOf endFrame (by decide))]) = true := by
  decide +kernel
example : seqB vf rawBig (bigPrefix ++ [(UInt64.ofNat (8 + 196605), rowsWin 196605)]) = false := by
  decide +kernel
example : seqB vf rawBig (bigPrefix ++ [(UInt64.ofNat (8 + 393209), rowsWin 393209)]) = false := by
  decide +kernel
example : seqB vf rawBig (bigPrefix ++ [(UInt64.ofNat (8 + 393210), rowsWin 393210),
    (UInt64.ofNat (8 + 393210), rowsWin 393210)]) = false := by decide +kernel

-- The header of a 65,535 × 65,535 page passes when its pixels fit, and fails one pixel short.
example : (stepAll vf rawBig State.zero [(UInt64.ofNat beginFrame.length, window beginFrame),
    (UInt64.ofNat (hdr 65535 65535 1 1 0 1).length, window (hdr 65535 65535 1 1 0 1))]).isSome = true := by
  decide +kernel
example : (stepAll vf (rawOf 1 1 65535 65535 1 256 4294836224) State.zero
    [(UInt64.ofNat beginFrame.length, window beginFrame),
     (UInt64.ofNat (hdr 65535 65535 1 1 0 1).length, window (hdr 65535 65535 1 1 0 1))]).isSome = false := by
  decide +kernel

-- A stale window tail after the frame's bytes is ignored: the same state either way.
def afterHeader : Option State := stepAll vf (raw (params 3)) State.zero
  [(UInt64.ofNat beginFrame.length, window beginFrame),
   (UInt64.ofNat (hdr 1 1 3 1 0 1).length, window (hdr 1 1 3 1 0 1))]

example : afterHeader.bind (fun s => vf.step (raw (params 3)) s 12
    (winOf (frame TAG_FRAMESTART (u32 0) ++ [0xAA, 0xBB]) (by decide)))
  = afterHeader.bind (fun s => vf.step (raw (params 3)) s 12 (window (frame TAG_FRAMESTART (u32 0)))) := by
  decide +kernel
example : afterHeader.bind (fun s => vf.step (raw (params 3)) s 12
    (winOf (frame TAG_FRAMESTART (u32 0) ++ [0xAA, 0xBB]) (by decide))) ≠ none := by decide +kernel

-- A control frame longer than the window (4,104 bytes) is refused; so is a length that does not match
-- its body, a window shorter than a header, and a length of 2^64 - 1.
set_option maxRecDepth 100000 in
example : (afterHeader.bind fun s => vf.step (raw (params 3)) s 4104
    (winOf (u32 0x0102 ++ u32 4096 ++ List.replicate 4088 0)
      (by simp only [List.length_append, u32_length, List.length_replicate, CONTROL_WINDOW] <;> decide))).isSome
  = false := by decide +kernel
example : (afterHeader.bind fun s => vf.step (raw (params 3)) s 13
    (winOf (frame TAG_FRAMESTART (u32 0) ++ [0]) (by decide))).isSome = false := by decide +kernel
example : (vf.step (raw (params 3)) State.zero 8 (winOf [1, 0, 0, 0] (by decide))).isSome = false := by
  decide +kernel
example : (vf.step (raw (params 3)) State.zero (2 ^ 64 - 1) (winOf (u32 0x0101 ++ u32 28) (by decide))).isSome
  = false := by decide +kernel

-- An empty document and a document whose first frame is a header (no Begin): both refused.
example : seqB vf (raw (params 3)) [] = false := by decide +kernel
example : seqB vf (raw (params 3)) (items [hdr 1 1 3 1 0 1]) = false := by decide +kernel

end OpenCDR.Verifier.Cases
