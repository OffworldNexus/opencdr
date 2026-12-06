import OpenCDR.IR.Theorems
import OpenCDR.Audit

/-!
# Kernel-evaluated non-vacuity witnesses (no `sorry`, no theorem with `sorry` used)

Evaluated by the Lean kernel against the **spec**, so the spec can be neither trivially true nor
trivially false. An accept-all verifier fails T1 and a reject-all verifier fails T2. The cases
run under `Profile.v1` (pages and alpha twin included), which enables colour spaces 1 and 2 at
8 bit and no 16-bit row; only the `withRec2020` cases add the row (4, `.d16`) in a test profile.

`Cases.fixture` is a small hand-written test table (ASCII, a few Latin-1, Arabic, Devanagari
letters, two combining marks and one emoji base). It is **not** `Tables.v1`: it only exercises the
predicate's logic. The negative cases state `safeIRb … = false`; `safeIRb_iff` turns each into
`¬ SafeIR …` once `canonical` is proved.

The same kinds of input are run through the shipped verifier in `OpenCDR.IR.VerifierCases` (#165),
which also checks that the verifier agrees with `safeIRb` on each. The proofs that the verifier is
sound and complete (T1, T2) are #87, and the differential against the Rust reference is slice 4.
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
  maybe := []
  decomposable := []
  composing := []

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
-- Refused: a code point in neither `allowed` nor `maybe` (this fixture's `maybe` is empty).
example : txt [0x61, 0x0301] = false := by decide

/-! ## `NFC_Quick_Check = Maybe` (ADR-0004 decision 9, amended by #178)

`nfcFixture` is a second hand-written test table: one letter and the `Maybe` signs of each script
the rule exists for, the composition pairs that concern them (from UCD 18.0.0), and three
decomposable starters (`é`, the Hangul syllables and U+16121). It is not `Tables.v1`. Each verdict
below agrees with an independent NFC normaliser (Unicode 17 `unicodedata`, which assigns every code
point used here), except those marked "doubtful case": those strings are NFC, and the rule refuses
them by design. -/

def nfcFixture : Tables where
  allowed := [(0x20, 0x7E), (0xE9, 0xE9), (0x0316, 0x0316), (0x0915, 0x0939), (0x0995, 0x0995),
              (0x09C7, 0x09C7), (0x0B15, 0x0B15), (0x0B47, 0x0B47), (0x0B95, 0x0B95),
              (0x0BC7, 0x0BC7), (0x0C15, 0x0C15), (0x0C46, 0x0C46), (0x0C95, 0x0C95), (0x0CC6, 0x0CC6),
              (0x0D15, 0x0D15), (0x0D9A, 0x0D9A), (0x0DBB, 0x0DBB), (0x0DD9, 0x0DD9),
              (0x1100, 0x1112), (0xAC00, 0xD7A3), (0x16100, 0x16100)]
  ccc := [(0x0301, 0x0301, 230), (0x0316, 0x0316, 220), (0x0323, 0x0323, 220),
          (0x093C, 0x093C, 7), (0x0C56, 0x0C56, 91), (0x0DCA, 0x0DCA, 9)]
  joining := []
  emojiVsBases := []
  maybe := [(0x0301, 0x0301), (0x0323, 0x0323), (0x093C, 0x093C), (0x09BE, 0x09BE),
            (0x0B3E, 0x0B3E), (0x0BBE, 0x0BBE), (0x0C56, 0x0C56), (0x0CC2, 0x0CC2),
            (0x0D3E, 0x0D3E), (0x0DCA, 0x0DCA), (0x1161, 0x1175), (0x11A8, 0x11C2),
            (0x1611E, 0x1611E), (0x16121, 0x16121)]
  decomposable := [(0xE9, 0xE9), (0xAC00, 0xD7A3), (0x16121, 0x16121)]
  composing := [(0x0301, 0x65, 0x65), (0x0323, 0x65, 0x65), (0x093C, 0x0928, 0x0928),
                (0x093C, 0x0930, 0x0930), (0x093C, 0x0933, 0x0933), (0x09BE, 0x09C7, 0x09C7),
                (0x0B3E, 0x0B47, 0x0B47), (0x0BBE, 0x0BC6, 0x0BC7), (0x0C56, 0x0C46, 0x0C46),
                (0x0CC2, 0x0CC6, 0x0CC6), (0x0D3E, 0x0D46, 0x0D47), (0x0DCA, 0x0DD9, 0x0DD9),
                (0x1611E, 0x1611E, 0x1611E), (0x16121, 0x1611E, 0x1611E)]

example : nfcFixture.WellFormed = true := by decide
-- Fails closed: `maybe` without its composition data, without the Hangul syllables in
-- `decomposable`, a `composing` row for a code point outside `maybe`, or a `Maybe` code point also in
-- `allowed`, is not well formed.
example : ({ nfcFixture with composing := [] } : Tables).WellFormed = false := by decide
example : ({ nfcFixture with decomposable := [(0xE9, 0xE9)] } : Tables).WellFormed = false := by
  decide
example : ({ nfcFixture with composing := nfcFixture.composing ++ [(0x16122, 0x1611E, 0x1611E)] }
    : Tables).WellFormed = false := by decide
example : ({ nfcFixture with allowed := nfcFixture.allowed ++ [(0x16121, 0x16121)] }
    : Tables).WellFormed = false := by decide

/-- Every list empty: a table whose only content is the one row a bound case sets. Each bound refusal below has a
twin that is well formed, so the refusal is the word bound and nothing else (S1, ADR-0004 decision 3). -/
def boundTable : Tables where
  allowed := []
  ccc := []
  joining := []
  emojiVsBases := []
  maybe := []
  decomposable := []
  composing := []

example : ({ boundTable with allowed := [(0x41, 0x41)] } : Tables).WellFormed = true := by decide
-- A range end at or above `2⁶⁴` (`S1`): refused, and the table is otherwise well formed.
example : ({ boundTable with allowed := [(0x41, 2 ^ 64)] } : Tables).WellFormed = false := by decide
example : ({ boundTable with ccc := [(0x41, 0x41, 9)] } : Tables).WellFormed = true := by decide
-- A canonical combining class of `2⁶⁴ + 9`, which the verifier's word would read as `9` (`S1`): refused.
example : ({ boundTable with ccc := [(0x41, 0x41, 2 ^ 64 + 9)] } : Tables).WellFormed = false := by decide
-- The last `composing` row with `aHi = 2⁶⁴` (`S1`): refused. Every other check of `nfcFixture` still passes.
example : ({ nfcFixture with composing := nfcFixture.composing.dropLast ++ [(0x16121, 0x1611E, 2 ^ 64)] }
    : Tables).WellFormed = false := by decide

def nfc (cps : List Nat) : Bool := textOk nfcFixture (utf8EncodeAll cps)

-- Accepted: a vowel sign after a consonant in Bengali, Tamil, Malayalam, Oriya, Kannada and Telugu
-- (U+09BE, U+0BBE, U+0D3E, U+0B3E, U+0CC2 of class 0; U+0C56 of class 91).
example : nfc [0x0995, 0x09BE] = true := by decide
example : nfc [0x0B95, 0x0BBE] = true := by decide
example : nfc [0x0D15, 0x0D3E] = true := by decide
example : nfc [0x0B15, 0x0B3E] = true := by decide
example : nfc [0x0C95, 0x0CC2] = true := by decide
example : nfc [0x0C15, 0x0C56] = true := by decide
-- Accepted: the Sinhala al-lakuna (a virama, class 9), and a ZWJ conjunct after it.
example : nfc [0x0D9A, 0x0DCA] = true := by decide
example : nfc [0x0D9A, 0x0DCA, ZWJ, 0x0DBB] = true := by decide
-- Accepted: the Hindi nukta after KA (U+0958 is a composition exclusion, so this is NFC).
example : nfc [0x0915, 0x093C] = true := by decide
-- Accepted: a decomposed U+0301 after a Latin base without a composite (q́); twice (the second is
-- blocked by the first); at the start of a field (no starter before it).
example : nfc [0x71, 0x0301] = true := by decide
example : nfc [0x71, 0x0301, 0x0301] = true := by decide
example : nfc [0x0301, 0x61] = true := by decide
-- Accepted: U+0323 would compose with `e`, but U+0316 of the same class blocks it.
example : nfc [0x65, 0x0316, 0x0323] = true := by decide
-- Accepted: an LVT syllable then a trailing consonant (no arithmetic composite); a vowel sign that
-- has a decomposition, after a letter it cannot compose with.
example : nfc [0xAC01, 0x11A8] = true := by decide
example : nfc [0x16100, 0x16121] = true := by decide
-- Accepted: a class-0 `Maybe` sign reads the previous code point, not the last starter (U+0316
-- blocks U+09BE from U+09C7); a context-set code point is a starter (LRM after é); marks with no
-- starter before them.
example : nfc [0x09C7, 0x0316, 0x09BE] = true := by decide
example : nfc [0xE9, LRM, 0x0301] = true := by decide
example : nfc [0x0316, 0x0301] = true := by decide

-- Refused: decomposed strings that are not NFC: e U+0301 (NFC é); NA nukta (U+0929); the two-part
-- vowel signs of Bengali, Oriya, Telugu, Kannada and Sinhala (U+09CB, U+0B4B, U+0C48, U+0CCA,
-- U+0DDA); Hangul L V and LV T (arithmetic).
example : nfc [0x65, 0x0301] = false := by decide
example : nfc [0x0928, 0x093C] = false := by decide
example : nfc [0x09C7, 0x09BE] = false := by decide
example : nfc [0x0B47, 0x0B3E] = false := by decide
example : nfc [0x0BC7, 0x0BBE] = false := by decide
example : nfc [0x0C46, 0x0C56] = false := by decide
example : nfc [0x0CC6, 0x0CC2] = false := by decide
example : nfc [0x0DD9, 0x0DCA] = false := by decide
example : nfc [0x1100, 0x1161] = false := by decide
example : nfc [0xAC00, 0x11A8] = false := by decide
-- Refused: U+16121 decomposes to U+1611E U+1611E, so after U+1611E it recomposes differently.
example : nfc [0x1611E, 0x16121] = false := by decide
-- Refused: a precomposed starter followed by a `Maybe` mark. é U+0323 is not NFC (ẹ U+0301);
-- é U+0301 and é U+0316 U+0323 are NFC, and refused anyway (doubtful case).
example : nfc [0xE9, 0x0323] = false := by decide
example : nfc [0xE9, 0x0301] = false := by decide
example : nfc [0xE9, 0x0316, 0x0323] = false := by decide
-- Refused: only a mark of the same class blocks (e U+0316 U+0301 is not NFC: é U+0316); a Hangul
-- syllable is a decomposable starter (가 U+0301 is NFC; doubtful case).
example : nfc [0x65, 0x0316, 0x0301] = false := by decide
example : nfc [0xAC00, 0x0301] = false := by decide
-- Refused: marks out of canonical order (230 before 220).
example : nfc [0x71, 0x0301, 0x0323] = false := by decide

/-! ### Hard deny before `Maybe`

`okAt` checks `hardDeny` before the `Maybe` branch. `hardDenyFirstFixture` lists U+202E (RLO, `Cf`,
hard-denied) in `maybe` as well, and stays well formed. `maybeOk` alone would accept U+202E at the
start of a field (its `ccc` is 0 and nothing precedes it), so the refusal below comes from the
hard-deny check running first, not from a missing `maybe` entry. -/

def hardDenyFirstFixture : Tables :=
  { nfcFixture with
    maybe := nfcFixture.maybe.take 12 ++ [(0x202E, 0x202E)] ++ nfcFixture.maybe.drop 12 }

example : hardDenyFirstFixture.WellFormed = true := by decide
-- Non-vacuity: the `Maybe` branch alone accepts U+202E, so the refusal is the hard-deny check.
example : inRanges hardDenyFirstFixture.maybe 0x202E = true := by decide
example : maybeOk hardDenyFirstFixture [] 0x202E = true := by decide
example : textOk hardDenyFirstFixture (utf8EncodeAll [0x202E]) = false := by decide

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

def still (width height layout : Nat) (rows : List (List UInt8)) (cs : Nat := 1) : Doc :=
  ⟨[], [⟨width, height, layout, cs, 1, 0, [⟨0, rows⟩]⟩]⟩

/-- sRGB, no animation, no metadata, one page, no alpha twin, 16 × 16 and 256 pixels at most. -/
def params (layout : Nat) : Params :=
  { maxWidth := 16, maxHeight := 16, colorSpace := 1, layout := layout, animation := false,
    metaMode := .none, pages := false, alphaTwin := false, maxPixels := 256, metaMask := 0 }

/-- An `ImageHeader` written field by field, independently of `headerFrame`: width, height,
layout, frame count, meta count, page count (colour space 1 sRGB and loop count 0, as every
`still` here). -/
def hdr (w h l fc mc pc : Nat) : Frame :=
  frame TAG_HEADER (u32 w ++ u32 h ++ u16 l ++ u16 1 ++ u32 fc ++ u32 0 ++ u32 mc ++ u32 pc)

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
     [0x01, 0x01, 0, 0, 0x1C, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 3, 0, 1, 0, 1, 0, 0, 0,
      0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0],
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
/-- Metadata kept (`keep`) with every field of the closed table in the mask (`0x3FFF`, bits 0–13). -/
def pk : Params := { params 3 with metaMode := .keep, metaMask := 0x3FFF }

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
example : g.getD 1 [] = hdr 1 1 3 1 0 1 := by decide
example : safeIRb P (params 3) (g.set 1 (hdr 1 1 3 (2 ^ 32 - 1) 0 1)) = false := by decide
example : safeIRb P (params 3) (g.set 1 (hdr 1 1 3 1 0 (2 ^ 32 - 1))) = false := by decide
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
    (g.set 1 (frame TAG_HEADER (body (g.getD 1 []) ++ List.replicate 4068 0))) = false := by decide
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
-- Text at the field's cap (64 bytes for `camera_make`) accepted, one byte over refused (mutant s17:
-- `parse` does not read `byte_len`, so T4 cannot pin the cap; these cases do).
example : safeIRb P pk (serialise (withMeta [⟨1, .text (List.replicate 64 0x61)⟩])) = true := by
  decide
example : safeIRb P pk (serialise (withMeta [⟨1, .text (List.replicate 65 0x61)⟩])) = false := by
  decide
example : safeIRb P pk (serialise (withMeta [⟨15, .count 1⟩])) = false := by decide

/-! ## Pages, alpha twin and colour-space rows (ADR-0002 decisions 1-3 and 8, amended by #128) -/

/-- Every `ImageHeader` body is 28 bytes, whatever its fields hold. -/
example (pg : Page) (m n : Nat) : (body (headerFrame pg m n)).length = 28 := by
  simp [body, headerFrame, frame, u32, u16, le, FRAME_HEADER]

def pagesOn : Params := { params 3 with pages := true }
def two : Doc := ⟨[], gray8.pages ++ gray8.pages⟩
/-- `Begin`, header 1, `FrameStart`, `Rows`, header 2, `FrameStart`, `Rows`, `End`. -/
def tw : List Frame := serialise two

-- Two pages under `Profile.v1`: accepted with the pages flag (metadata after the first header
-- only), refused without it; `Meta` after a later header refused.
example : SafeIR P pagesOn tw := ⟨two, by decide, rfl⟩
example : safeIRb P pagesOn tw = true := by decide
example : safeIRb P (params 3) tw = false := by decide
example : safeIRb P { pk with pages := true } (serialise ⟨[make], two.pages⟩) = true := by decide
example : safeIRb P { pk with pages := true } (tw.take 5 ++ [metaFrame make] ++ tw.drop 5) = false :=
  by decide
-- `page_count` is declared in the first header and is 0 in later ones; `meta_count` too.
example : tw.getD 1 [] = hdr 1 1 3 1 0 2 ∧ tw.getD 4 [] = hdr 1 1 3 1 0 0 := by decide
-- First header: `page_count` 0, 1 (two pages present) or 3.
example : safeIRb P pagesOn (tw.set 1 (hdr 1 1 3 1 0 0)) = false := by decide
example : safeIRb P pagesOn (tw.set 1 (hdr 1 1 3 1 0 1)) = false := by decide
example : safeIRb P pagesOn (tw.set 1 (hdr 1 1 3 1 0 3)) = false := by decide
-- First header: `meta_count` other than the `Meta` frames present (1 for 2; 1 for none).
def gm : List Frame := serialise (withMeta [make, iso])
example : gm.getD 1 [] = hdr 1 1 3 1 2 1 := by decide
example : safeIRb P pk (gm.set 1 (hdr 1 1 3 1 1 1)) = false := by decide
example : safeIRb P pk (g.set 1 (hdr 1 1 3 1 1 1)) = false := by decide
-- Later header: `page_count` or `meta_count` non-zero.
example : safeIRb P pagesOn (tw.set 4 (hdr 1 1 3 1 0 2)) = false := by decide
example : safeIRb P pagesOn (tw.set 4 (hdr 1 1 3 1 0 1)) = false := by decide
example : safeIRb P { pk with pages := true } (tw.set 4 (hdr 1 1 3 1 1 0)) = false := by decide
-- No page at all; the page slot is `1 ≤ page_count < 2³²`.
example : safeIRb P pagesOn (serialise ⟨[], []⟩) = false := by decide
example : (P.pagesOk 0, P.pagesOk 1, P.pagesOk (2 ^ 32 - 1), P.pagesOk (2 ^ 32))
    = (false, true, true, false) := by decide
-- A later page changing layout (GRAY8 then RGBA8) under the pages flag.
example : safeIRb P pagesOn (serialise ⟨[], gray8.pages ++ rgba8.pages⟩) = false := by decide
-- Two pages of different widths: each page's band length is derived from its own width.
def narrow : Doc := still 1 2 3 [[1, 2]]
def wide : Doc := still 3 2 3 [[1, 2, 3, 4, 5, 6]]
example : safeIRb P pagesOn (serialise ⟨[], narrow.pages ++ wide.pages⟩) = true := by decide
example : safeIRb P pagesOn (serialise ⟨[], wide.pages ++ narrow.pages⟩) = true := by decide
example : safeIRb P pagesOn (serialise ⟨[], narrow.pages ++ (still 3 2 3 [[1, 2]]).pages⟩) = false :=
  by decide
example : safeIRb P pagesOn (serialise ⟨[], (still 1 2 3 [[1, 2, 3, 4, 5, 6]]).pages ++ wide.pages⟩)
    = false := by decide

def rgb8 : Doc := still 1 1 1 [[1, 2, 3]]
def rgb16 : Doc := still 1 1 5 [[1, 2, 3, 4, 5, 6]]
def twin (layout : Nat) : Params := { params layout with alphaTwin := true }

/-- `flags`: bit 3 pages, bit 4 alpha twin, bits 8-15 layout (here 1 + 2·1 + 8 + 16 + 256·5). -/
example : ({ twin 5 with animation := true, metaMode := .keep, pages := true } : Params).flags
    = 0x051B := by decide

-- Alpha twin: with bit 4, RGB8 params accept RGB8 and RGBA8 (1 → 2), RGB16 params accept RGB16
-- and RGBA16 (5 → 6); without bit 4 the twin is refused.
example : SafeIR P (twin 1) (serialise rgba8) := ⟨rgba8, by decide, rfl⟩
example : safeIRb P (twin 1) (serialise rgb8) = true := by decide
example : safeIRb P (twin 1) (serialise rgba8) = true := by decide
example : safeIRb P (twin 5) (serialise rgb16) = true := by decide
example : safeIRb P (twin 5) (serialise rgba16) = true := by decide
example : safeIRb P (params 1) (serialise rgba8) = false := by decide
example : safeIRb P (params 5) (serialise rgba16) = false := by decide
-- The twin is `code + 1` only: RGB8 twin params refuse GRAY8 (3) and RGB16 (5).
example : safeIRb P (twin 1) (serialise gray8) = false := by decide
example : safeIRb P (twin 1) (serialise rgb16) = false := by decide
-- Bit 4 with a layout other than RGB makes the params invalid, so nothing is accepted.
example : (List.range 10).filter (fun l => (twin l).ok P) = [1, 5] := by decide
example : (List.range 10).filter (fun l => (params l).ok P) = [1, 2, 3, 4, 5, 6, 7, 8] := by decide
-- Layout 6 (RGBA16) when the params say 3 (GRAY8).
example : safeIRb P (params 3) (serialise rgba16) = false := by decide
-- One layout per document: under bit 4, pages may all be the twin, never a mix.
def twinPages : Params := { twin 1 with pages := true }
example : safeIRb P twinPages (serialise ⟨[], rgba8.pages ++ rgba8.pages⟩) = true := by decide
example : safeIRb P twinPages (serialise ⟨[], rgb8.pages ++ rgb8.pages⟩) = true := by decide
example : safeIRb P twinPages (serialise ⟨[], rgb8.pages ++ rgba8.pages⟩) = false := by decide
example : safeIRb P twinPages (serialise ⟨[], rgba8.pages ++ rgb8.pages⟩) = false := by decide

-- Colour spaces: v1 enables 1 and 2 only; the reserved codes 3-8 are refused even with a 16-bit
-- layout, and a page's colour space must be the params'.
example : (List.range 16).filter (fun cs => ({ params 5 with colorSpace := cs } : Params).ok P)
    = [1, 2] := by decide
example : safeIRb P { params 5 with colorSpace := 2 } (serialise (still 1 1 5 [[1, 2, 3, 4, 5, 6]] 2))
    = true := by decide
example : safeIRb P { params 5 with colorSpace := 4 } (serialise (still 1 1 5 [[1, 2, 3, 4, 5, 6]] 4))
    = false := by decide
example : safeIRb P { params 3 with colorSpace := 3 } (serialise (still 1 1 3 [[0x7F]] 3)) = false :=
  by decide
-- A test profile enabling a 16-bit row (4, Rec.2020) pairs it with 16-bit layouts only.
def withRec2020 : Profile := { P with colorSpaces := P.colorSpaces ++ [(4, .d16)] }
example : safeIRb withRec2020 { params 5 with colorSpace := 4 }
    (serialise (still 1 1 5 [[1, 2, 3, 4, 5, 6]] 4)) = true := by decide
example : safeIRb withRec2020 { params 1 with colorSpace := 4 }
    (serialise (still 1 1 1 [[1, 2, 3]] 4)) = false := by decide
example : (List.range 10).filter (fun l => ({ params l with colorSpace := 4 } : Params).ok withRec2020)
    = [5, 6, 7, 8] := by decide

/-! ## The metadata field mask (#181): spec side; the verifier's cases are in `VerifierCases` -/

-- A mask bit admits exactly its field (camera make is field 1); a zero mask under `keep` admits none
-- (the mode and the mask must agree); the mask does not apply under `none`, where it must be zero.
example : safeIRb P { pk with metaMask := 1 } (serialise (withMeta [make])) = true := by decide
example : safeIRb P { pk with metaMask := 2 } (serialise (withMeta [make])) = false := by decide
example : safeIRb P { pk with metaMask := 0 } (serialise (withMeta [make])) = false := by decide
example : safeIRb P { params 3 with metaMask := 1 } (serialise gray8) = false := by decide
example : (params 3).bytes.length = PARAMS_BYTES := by decide

/-! ## The obligations are not trivially met -/

def acceptAll : VerifierAbi := ⟨fun _ s _ _ => some s, fun _ _ => true⟩
def rejectAll : VerifierAbi := ⟨fun _ _ _ _ => none, fun _ _ => true⟩
theorem serialise_two_frames (d : Doc) : 2 ≤ (serialise d).length := by
  unfold serialise; simp

/-- A verifier that accepts everything is not sound: it accepts a lone frame of 8 bytes. -/
example (T : Tables) : ¬ Sound (Profile.v1 T) acceptAll := by
  intro h
  obtain ⟨p, _, d, _, hd⟩ := h (List.replicate 32 0) [List.replicate 8 0] rfl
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
