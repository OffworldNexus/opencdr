import OpenCDR.IR.Theorems
import OpenCDR.Audit

/-!
# Kernel-evaluated non-vacuity witnesses (no `sorry`, no theorem with `sorry` used)

Evaluated by the Lean kernel against the **spec**, so the spec can be neither trivially true nor
trivially false. An accept-all verifier fails T1 and a reject-all verifier fails T2.

`Cases.fixture` is a small hand-written test table (ASCII, a few Latin-1, Arabic, Devanagari
letters, two combining marks and one emoji base). It is **not** `Tables.v1`: it only exercises the
predicate's logic. The negative cases state `safeIRb … = false`; `safeIRb_iff` turns each into
`¬ SafeIR …` once `canonical` is proved.

#87 adds the same cases (and more) evaluated on the verifier itself, and the differential suite
runs every case here against the Rust reference verifier.
-/

namespace OpenCDR.IR.Cases

open OpenCDR.IR OpenCDR.IR.Text

def fixture : Tables where
  allowed := [(0x20, 0x7E), (0xC0, 0xFF), (0x0315, 0x0316), (0x0627, 0x0628), (0x0644, 0x0644),
              (0x064E, 0x064E), (0x0915, 0x0939), (0x093E, 0x094D), (0x2764, 0x2764)]
  ccc := [(0x0315, 0x0315, 232), (0x0316, 0x0316, 220), (0x064E, 0x064E, 30), (0x094D, 0x094D, 9)]
  joining := [(0x0627, 0x0627, .R), (0x0628, 0x0628, .D), (0x0644, 0x0644, .D),
              (0x064E, 0x064E, .T)]
  emojiVsBases := [(0x2764, 0x2764)]

example : fixture.WellFormed = true := by decide

abbrev P : Profile := Profile.v1 fixture

/-! ## Text predicate -/

def txt (cps : List Nat) : Bool := textOk fixture (utf8EncodeAll cps)

-- Accepted: ASCII; Latin-1; Persian-style ZWNJ (BEH ZWNJ ALEF, and across a transparent FATHA);
-- Devanagari ZWJ after virama; emoji VS16; marks in canonical order; bidi marks; nested isolates.
example : txt [0x43, 0x61, 0x6D] = true := by decide
example : txt [0xC9, 0x74, 0xE9] = true := by decide
example : txt [0x0628, ZWNJ, 0x0627] = true := by decide
example : txt [0x0628, 0x064E, ZWNJ, 0x0627] = true := by decide
example : txt [0x0628, ZWNJ, 0x064E, 0x0627] = true := by decide
example : txt [0x0915, 0x094D, ZWJ, 0x0937] = true := by decide
example : txt [0x0915, 0x094D, ZWNJ, 0x0937] = true := by decide
example : txt [0x2764, VS16] = true := by decide
example : txt [0x61, 0x0316, 0x0315] = true := by decide
example : txt [0x61, 0x0316, 0x0316] = true := by decide
example : txt [RLM, 0x61, LRM, ALM] = true := by decide
example : txt [FSI, 0x61, LRI, RLI, FSI, 0x62, PDI, PDI, PDI, PDI] = true := by decide

-- Refused: overlong, surrogate, above U+10FFFF, truncated, stray continuation (raw bytes).
example : textOk fixture [0xC0, 0xAF] = false := by decide
example : textOk fixture [0xE0, 0x80, 0xAF] = false := by decide
example : textOk fixture [0xED, 0xA0, 0x80] = false := by decide
example : textOk fixture [0xF4, 0x90, 0x80, 0x80] = false := by decide
example : textOk fixture [0xE2, 0x82] = false := by decide
example : textOk fixture [0x80] = false := by decide
-- Refused: controls, embeddings and overrides (Trojan Source), separators, BOM, unlisted letters.
example : txt [0x61, 0x0A] = false := by decide
example : txt [0x202E, 0x61] = false := by decide
example : txt [0x202A, 0x61, 0x202C] = false := by decide
example : txt [0x61, 0x2029] = false := by decide
example : txt [0xFEFF, 0x61] = false := by decide
example : txt [0x05D0] = false := by decide
-- Refused: stray PDI, unclosed isolate, depth 5.
example : txt [PDI, 0x61] = false := by decide
example : txt [LRI, 0x61] = false := by decide
example : txt [LRI, LRI, LRI, LRI, LRI, 0x61, PDI, PDI, PDI, PDI, PDI] = false := by decide
-- Refused: ZWJ without a virama, ZWNJ outside a joining context, VS16 after a non-base, VS1.
example : txt [0x0915, ZWJ, 0x0937] = false := by decide
example : txt [0x0627, ZWNJ, 0x0628] = false := by decide
example : txt [0x61, ZWNJ, 0x62] = false := by decide
example : txt [0x61, VS16] = false := by decide
example : txt [0x2764, 0xFE00] = false := by decide
example : txt [0x61, 0x180B] = false := by decide
example : txt [0x61, 0xE0100] = false := by decide
-- Refused: marks out of canonical order.
example : txt [0x61, 0x0315, 0x0316] = false := by decide

/-! ## UAX #9 model: what the predicate prevents is real -/

open Bidi in
def deep : XState := xRun (fun _ => false) (XState.init 0) [RLI, 0x202B]

open Bidi in
example : xRun (fun _ => false) (XState.init 0) [0x202E, 0x61] ≠ XState.init 0 := by decide
open Bidi in
example : xRun (fun _ => false) (xRun (fun _ => false) (XState.init 0) [LRI]) [PDI]
    = XState.init 0 := by decide
open Bidi in
example : xRun (fun _ => false) deep [PDI] ≠ deep := by decide
open Bidi in
example : xRun (fun _ => true) deep [FSI, 0x61, LRI, 0x62, PDI, PDI, LRM] = deep := by decide

/-! ## Streams -/

def still (width height layout : Nat) (rows : List (List UInt8)) : Doc :=
  ⟨[], [⟨width, height, layout, 1, 1, 0, [⟨0, rows⟩]⟩]⟩

def params (layout : Nat) : Params := ⟨16, 16, 1, layout, false, .none, 256⟩

def gray8 : Doc := still 1 1 3 [[0x7F]]
def rgba8 : Doc := still 2 1 2 [[1, 2, 3, 4, 5, 6, 7, 8]]
def rgba16 : Doc := still 1 2 6 [[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]]

-- Each minimal stream is `SafeIR` (no `sorry` involved) and `safeIRb` agrees.
example : SafeIR P (params 3) (serialise gray8) := ⟨gray8, by decide, rfl⟩
example : SafeIR P (params 2) (serialise rgba8) := ⟨rgba8, by decide, rfl⟩
example : SafeIR P (params 6) (serialise rgba16) := ⟨rgba16, by decide, rfl⟩
example : safeIRb P (params 3) (serialise gray8) = true := by decide
example : safeIRb P (params 2) (serialise rgba8) = true := by decide
example : safeIRb P (params 6) (serialise rgba16) = true := by decide

/-- The wire bytes of the minimal gray8 stream, frame by frame (for reviewers and other hosts). -/
example : serialise gray8 =
    [[0x01, 0, 0, 0, 0x08, 0, 0, 0, 0x4F, 0x43, 0x49, 0x52, 0x01, 0, 0x01, 0],
     [0x01, 0x01, 0, 0, 0x18, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 1, 0, 1, 0, 0, 0,
      0, 0, 0, 0, 0, 0, 0, 0],
     [0x03, 0x01, 0, 0, 0x04, 0, 0, 0, 0, 0, 0, 0],
     [0x04, 0x01, 0, 0, 0x01, 0, 0, 0, 0x7F],
     [0x02, 0, 0, 0, 0, 0, 0, 0]] := by decide

/-- Band split is derived from (W, channels, depth), 512 KiB bands at the widest: 8-bit RGBA takes
two rows per band with a short last band; 16-bit RGBA takes exactly one row per band. -/
example : bandLengths 65535 3 ⟨.rgba, .d8⟩ = [524280, 262140] ∧
    bandRows 65535 ⟨.rgba, .d8⟩ = 2 ∧
    bandLengths 65535 3 ⟨.rgba, .d16⟩ = [524280, 524280, 524280] := by decide

/-- A frame with its tag replaced. -/
def retag (t : Nat) (f : Frame) : Frame := u32 t ++ f.drop 4

def g := serialise gray8
def withMeta (m : List MetaEntry) : Doc := { gray8 with metadata := m }
def pk : Params := { params 3 with metaMode := .keep }

-- Grammar and framing: unknown tag; a frame after `End`; `End` missing; repeated header;
-- `Rows` before `FrameStart`; wrong `ir_version` in `Begin`.
example : safeIRb P (params 3) (g.set 2 (retag 0x0105 (g.getD 2 []))) = false := by decide
example : safeIRb P (params 3) (g ++ [g.getD 4 []]) = false := by decide
example : safeIRb P (params 3) (g.take 4) = false := by decide
example : safeIRb P (params 3) (g.take 2 ++ [g.getD 1 []] ++ g.drop 2) = false := by decide
example : safeIRb P (params 3) (g.take 2 ++ [g.getD 3 [], g.getD 2 [], g.getD 4 []]) = false :=
  by decide
example : safeIRb P (params 3) ((frame TAG_BEGIN (MAGIC ++ u16 2 ++ u16 1)) :: g.drop 1) = false :=
  by decide
-- Derived band length off by one, both ways.
example : safeIRb P (params 3) (serialise (still 1 1 3 [[0x7F, 0]])) = false := by decide
example : safeIRb P (params 3) (serialise (still 1 1 3 [[]])) = false := by decide
-- Bounds from the parameters: width over max_width, area over max_pixels, layout and colour
-- space other than the policy's, layout code outside the table.
example : safeIRb P (params 3) (serialise (still 17 1 3 [List.replicate 17 0])) = false := by decide
example : safeIRb P { params 3 with maxPixels := 15 }
    (serialise (still 4 4 3 [List.replicate 16 0])) = false := by decide
example : safeIRb P (params 3) (serialise rgba8) = false := by decide
example : safeIRb P (params 9) (serialise (still 1 1 9 [[0]])) = false := by decide
example : safeIRb P { params 3 with colorSpace := 2 } (serialise gray8) = false := by decide
-- Hostile u32 values (2³¹ and 2³² − 1) in the header: refused, never wrapped.
example : safeIRb P (params 3) (serialise (still (2 ^ 31) 1 3 [[0]])) = false := by decide
example : safeIRb P (params 3) (g.set 1 (frame TAG_HEADER (u32 1 ++ u32 1 ++ u16 3 ++ u16 1
    ++ u32 (2 ^ 32 - 1) ++ u32 0 ++ u32 0))) = false := by decide
-- Animation without opt-in; a still with a delay.
example : safeIRb P (params 3) (serialise ⟨[], [⟨1, 1, 3, 1, 2, 0,
    [⟨100, [[0]]⟩, ⟨100, [[0]]⟩]⟩]⟩) = false := by decide
example : safeIRb P { params 3 with animation := true } (serialise ⟨[], [⟨1, 1, 3, 1, 2, 0,
    [⟨100, [[0]]⟩, ⟨100, [[0]]⟩]⟩]⟩) = true := by decide
example : safeIRb P (params 3) (serialise (⟨[], [⟨1, 1, 3, 1, 1, 0, [⟨40, [[0]]⟩]⟩]⟩ : Doc)) = false :=
  by decide
-- Declared `frame_count` 2 with one frame (counts that do not multiply out).
example : safeIRb P { params 3 with animation := true } (serialise ⟨[], [⟨1, 1, 3, 1, 2, 0,
    [⟨100, [[0]]⟩]⟩]⟩) = false := by decide
-- A control frame longer than `CONTROL_WINDOW` (a header padded to 4,104 bytes).
set_option maxRecDepth 20000 in
example : safeIRb P (params 3)
    (g.set 1 (frame TAG_HEADER (body (g.getD 1 []) ++ List.replicate 4072 0))) = false := by decide
-- Metadata: accepted when opted in; refused without opt-in, out of order, repeated, unreduced,
-- out of range, impossible date, bad text.
def make : MetaEntry := ⟨1, .text (utf8EncodeAll [0x43, 0x61, 0x6D])⟩
def iso : MetaEntry := ⟨11, .count 400⟩
example : safeIRb P pk (serialise (withMeta [make, iso])) = true := by decide
example : safeIRb P (params 3) (serialise (withMeta [make])) = false := by decide
example : safeIRb P pk (serialise (withMeta [iso, make])) = false := by decide
example : safeIRb P pk (serialise (withMeta [make, make])) = false := by decide
example : safeIRb P pk (serialise (withMeta [⟨9, .rational 2 4⟩])) = false := by decide
example : safeIRb P pk (serialise (withMeta [⟨11, .count 0⟩])) = false := by decide
example : safeIRb P pk (serialise (withMeta [⟨7, .dateTime 2023 2 29 0 0 0⟩])) = false := by decide
example : safeIRb P pk (serialise (withMeta [⟨8, .utcOffset 7⟩])) = false := by decide
example : safeIRb P pk (serialise (withMeta [⟨1, .text (utf8EncodeAll [0x202E, 0x61])⟩])) = false :=
  by decide
example : safeIRb P pk (serialise (withMeta [⟨1, .text []⟩])) = false := by decide
example : safeIRb P pk (serialise (withMeta [⟨15, .count 1⟩])) = false := by decide

-- Two pages: the page slot of v1 admits one. A profile admitting more reads each page, with the
-- metadata after the first page header only; every page must use the policy's layout.
example : safeIRb P (params 3) (serialise ⟨[], gray8.pages ++ gray8.pages⟩) = false := by decide
def manyPages : Profile := { P with pagesOk := fun _ => true }
example : safeIRb manyPages pk (serialise ⟨[make], gray8.pages ++ gray8.pages⟩) = true := by decide
example : safeIRb manyPages pk (serialise ⟨[make], gray8.pages ++ rgba8.pages⟩) = false := by decide

/-! ## The obligations are not trivially met -/

def acceptAll : VerifierAbi := ⟨fun _ s _ _ => some s, fun _ _ => true⟩
def rejectAll : VerifierAbi := ⟨fun _ _ _ _ => none, fun _ _ => true⟩
theorem serialise_two_frames (d : Doc) : 2 ≤ (serialise d).length := by
  unfold serialise; simp

/-- A verifier that accepts everything is not sound: it accepts a lone frame of 8 bytes. -/
example (T : Tables) : ¬ Sound (Profile.v1 T) acceptAll := by
  intro h
  obtain ⟨p, _, d, _, hd⟩ := h (List.replicate 24 0) [List.replicate 8 0] rfl
    ⟨State.zero, by decide, rfl⟩
  have := serialise_two_frames d
  rw [hd] at this
  simp at this

/-- A verifier that rejects everything is not complete. -/
example : ¬ Complete P rejectAll := by
  intro h
  obtain ⟨s, hs, _⟩ := h (params 3) (serialise gray8) ⟨gray8, by decide, rfl⟩
  have : run rejectAll (RawParams.ofBytes (params 3).bytes) State.zero (serialise gray8) = none :=
    by decide
  rw [this] at hs
  cases hs

end OpenCDR.IR.Cases
