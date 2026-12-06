import OpenCDR.IR.Spec
import OpenCDR.IR.Verifier.Layout

/-!
# The spec's header conditions (#87, T1/T2 layer 2, the `Header` row of the plan)

The spec side of a page header, as `Spec.lean` states the page (`pageOk`, `docOk`, `serialise`):

* `pageFieldsOk`: the page checks that do not read the frames (colour space, colour fit, sides, pixels,
  frame and loop counts).
* `headerFirstOk`: the first header's condition: the page count (`pagesOk`, `pages` when above one), the metadata
  count (`≤ 14`, and only when the mode is not `none`), the layout (or its alpha twin) and `pageFieldsOk`.
* `headerLaterOk`: a later header's condition: the page repeats the document's layout (`oneLayout`) and
  `pageFieldsOk` holds. Its counts are zero (`pageFrames q 0 0`).

`specBpp` is the spec's bytes per pixel, the one the verifier's `pixelBytes` must equal (`pixelBytes_specBpp`).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- Bytes per pixel of a layout code in the spec's table (`0` for a code the table lacks). -/
def specBpp (code : Nat) : Nat :=
  match layoutsV1.lookup code with
  | some l => l.bytesPerPixel
  | none => 0

/-- The page checks of `pageOk` that do not read the frames: colour space, colour fit, sides, pixels, frame and
loop counts (the header part of the page). -/
def pageFieldsOk (T : Text.Tables) (p : Params) (pg : Page) : Prop :=
  pg.colorSpace = p.colorSpace ∧ (Profile.v1 T).colorFits pg.colorSpace pg.layout = true ∧
  1 ≤ pg.width ∧ pg.width ≤ p.maxWidth ∧ 1 ≤ pg.height ∧ pg.height ≤ p.maxHeight ∧
  pg.width * pg.height ≤ p.maxPixels ∧ 1 ≤ pg.frameCount ∧ pg.frameCount < 2 ^ 32 ∧
  (pg.frameCount = 1 ∨ p.animation = true) ∧
  (if pg.frameCount = 1 then pg.loopCount = 0 else pg.loopCount ≤ MAX_LOOP)

/-- The first header's spec condition: `page_count` in `1..2³²−1` and above one only with the pages flag,
`meta_count ≤ 14` with metadata only when the mode is not `none`, the layout admitted (or its alpha twin), and
the page's header checks. -/
def headerFirstOk (T : Text.Tables) (p : Params) (pg : Page) (mc pc : Nat) : Prop :=
  (Profile.v1 T).pagesOk pc = true ∧ (pc = 1 ∨ p.pages = true) ∧ mc ≤ 14 ∧
  (mc = 0 ∨ p.metaMode ≠ MetaMode.none) ∧ layoutAdmitted p pg.layout = true ∧ pageFieldsOk T p pg

/-- A later header's spec condition: the page repeats the document's layout (`oneLayout`), and its header checks
hold. The counts are zero (`pageFrames q 0 0`). -/
def headerLaterOk (T : Text.Tables) (p : Params) (layout0 : Nat) (pg : Page) : Prop :=
  pg.layout = layout0 ∧ pageFieldsOk T p pg

/-- The verifier's pixel width is the spec's, for every layout code of a byte (kernel-checked). Rules out a row width
computed from a different pixel size than the spec's layout table. -/
theorem pixelBytes_specBpp : ∀ c, c < 256 → pixelBytes (UInt64.ofNat c) = UInt64.ofNat (specBpp c) := by
  decide +kernel

/-- A layout code below 256 has at most eight bytes per pixel in the spec's table (kernel-checked). Rules out a row
width that overflows a word. -/
theorem specBpp_le : ∀ c, c < 256 → specBpp c ≤ 8 := by
  decide +kernel

end OpenCDR.IR.Proofs.Sim
