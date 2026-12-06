import OpenCDR.IR.Wire
import OpenCDR.IR.Text

/-!
# `SafeIR`: the IR v1 acceptance predicate (ADR-0002, ADR-0004)

Written from the ir-contract rules and design §4.4-§4.7, **independently of the verifier**: this
module never imports it. A stream is safe when it is *the serialisation of a valid document*:

    SafeIR P p frames  :=  ∃ d, docOk P p d ∧ serialise d = frames

so canonical encoding is part of the definition (the bytes are exactly what `serialise` writes),
and `docOk` carries the grammar, bounds, derived lengths, typed metadata and the text predicate.

Everything a later IR amendment may change is **data** in `Profile` (layout table, colour spaces,
page rule, Unicode tables). Every length is a function of the layout's channels and sample depth;
nothing assumes one byte per sample or three or four channels.

`parse` (a lax whole-stream reader) and `safeIRb` exist only so the kernel can evaluate cases;
`safeIRb_iff` in `Theorems.lean` ties them to `SafeIR`.
-/

namespace OpenCDR.IR

open Text

/-! ## Layout slots: channels × sample depth (× colour space) -/

inductive Channels where
  | gray | grayAlpha | rgb | rgba
  deriving DecidableEq, Repr

def Channels.count : Channels → Nat
  | .gray => 1 | .grayAlpha => 2 | .rgb => 3 | .rgba => 4

inductive Depth where
  | d8 | d16
  deriving DecidableEq, Repr

def Depth.bytes : Depth → Nat
  | .d8 => 1 | .d16 => 2

structure Layout where
  channels : Channels
  depth : Depth
  deriving DecidableEq, Repr

def Layout.bytesPerPixel (l : Layout) : Nat := l.channels.count * l.depth.bytes
def rowBytes (width : Nat) (l : Layout) : Nat := width * l.bytesPerPixel
/-- Rows per band: as many whole rows as fit in `BAND_BYTES`, at least one. -/
def bandRows (width : Nat) (l : Layout) : Nat := max 1 (BAND_BYTES / rowBytes width l)
def bandCount (width height : Nat) (l : Layout) : Nat :=
  (height + bandRows width l - 1) / bandRows width l
/-- The derived body length of every `Rows` frame of one picture, in order. -/
def bandLengths (width height : Nat) (l : Layout) : List Nat :=
  (List.range (bandCount width height l)).map fun i =>
    min (bandRows width l) (height - i * bandRows width l) * rowBytes width l

/-- The invariant "every band holds at least one row" for a layout at the maximum side. -/
def FitsBand (l : Layout) : Prop := MAX_SIDE * l.bytesPerPixel ≤ BAND_BYTES

instance (l : Layout) : Decidable (FitsBand l) := inferInstanceAs (Decidable (_ ≤ _))

/-- Kernel-checked: the invariant holds for every layout the enums can express (8 bytes/pixel max). -/
example : ∀ c : Channels, ∀ d : Depth, FitsBand ⟨c, d⟩ := by
  intro c d; cases c <;> cases d <;> decide

/-- What an IR version pins as data. A `layouts` row that breaks the band invariant makes the
profile fail to elaborate (`layoutsFit` is discharged by `decide`). -/
structure Profile where
  /-- `ImageHeader.layout` wire code ↦ layout. -/
  layouts : List (Nat × Layout)
  layoutsFit : ∀ r ∈ layouts, FitsBand r.2 := by decide
  /-- The enabled rows of the generated `ColorSpace` table: `color_space` wire code ↦ the minimum
  sample depth a layout needs to carry it. -/
  colorSpaces : List (Nat × Depth)
  /-- Which `page_count` values this version can express (the page slot). -/
  pagesOk : Nat → Bool
  /-- The Unicode tables of the text predicate. -/
  text : Tables

/-- The `Layout` table of IR v1 (ADR-0002 decision 2; wire codes final). -/
def layoutsV1 : List (Nat × Layout) :=
  [(1, ⟨.rgb, .d8⟩), (2, ⟨.rgba, .d8⟩), (3, ⟨.gray, .d8⟩), (4, ⟨.grayAlpha, .d8⟩),
   (5, ⟨.rgb, .d16⟩), (6, ⟨.rgba, .d16⟩), (7, ⟨.gray, .d16⟩), (8, ⟨.grayAlpha, .d16⟩)]

/-- The enabled `ColorSpace` rows of IR v1 (ADR-0002 decision 3): 1 sRGB and 2 Display P3, both
from 8 bits. Codes 3-8 are **reserved, not enabled**, so v1 refuses them like any unknown code
(minimum depth in brackets): 3 Adobe RGB (1998) (8), 4 Rec.2020 SDR (16), 5 Rec.2100 PQ (16),
6 Rec.2100 HLG (16), 7 linear sRGB (16), 8 linear Rec.2020 (16). Enabling one is a row here, an
ADR and a new IR version. -/
def colorSpacesV1 : List (Nat × Depth) := [(1, .d8), (2, .d8)]

/-- IR v1 (ADR-0002 as amended by #128): eight layouts, two enabled colour spaces, and from 1 to
2³² − 1 pages (`page_count` is a `u32`; `> 1` needs the pages flag, checked by `docOk`). -/
def Profile.v1 (T : Tables) : Profile where
  layouts := layoutsV1
  colorSpaces := colorSpacesV1
  pagesOk n := 1 ≤ n && n < 2 ^ 32
  text := T

/-- `code` has an alpha twin: it is an RGB layout and `code + 1` is RGBA at the same depth. In v1
exactly codes 1 (RGB8 ↦ RGBA8) and 5 (RGB16 ↦ RGBA16); see the kernel check below. -/
def alphaTwinIn (layouts : List (Nat × Layout)) (code : Nat) : Bool :=
  match layouts.lookup code, layouts.lookup (code + 1) with
  | some l, some t => l.channels == .rgb && t == ⟨.rgba, l.depth⟩
  | _, _ => false

def Profile.hasAlphaTwin (P : Profile) : Nat → Bool := alphaTwinIn P.layouts

/-- Kernel-checked: of the 256 codes flags bits 8-15 can carry, v1 gives a twin to 1 and 5 only. -/
example : (List.range 256).filter (alphaTwinIn layoutsV1) = [1, 5] := by decide

/-- The colour-space row `cs` is enabled and the layout `code` is deep enough to carry it. -/
def Profile.colorFits (P : Profile) (cs code : Nat) : Bool :=
  match P.colorSpaces.lookup cs, P.layouts.lookup code with
  | some minDepth, some l => minDepth.bytes ≤ l.depth.bytes
  | _, _ => false

/-! ## Verifier parameters (the 32-byte `VerifierParams`, typed; #181) -/

inductive MetaMode where
  | none | keep | external
  deriving DecidableEq, Repr

def MetaMode.code : MetaMode → Nat
  | .none => 0 | .keep => 1 | .external => 2

structure Params where
  maxWidth : Nat
  maxHeight : Nat
  /-- The policy's colour space code. -/
  colorSpace : Nat
  /-- The policy's layout code (channels and depth chosen by the developer, #125/#128). -/
  layout : Nat
  animation : Bool
  metaMode : MetaMode
  /-- More than one page permitted (derived from the alternative's `kind = "pages"`, whose output is multi-page). -/
  pages : Bool
  /-- `channels = "auto"`: the layout's alpha twin (code + 1) is accepted too. -/
  alphaTwin : Bool
  /-- Per page: `width × height ≤ maxPixels` (no total over frames or pages, #125/#128). -/
  maxPixels : Nat
  /-- `meta_fields` (#181): bit `id − 1` set means `Meta` field `id` may appear. Named apart from the
  `metaFields` table. -/
  metaMask : Nat
  deriving DecidableEq, Repr

def Params.ok (P : Profile) (p : Params) : Bool :=
  p.maxWidth ≤ MAX_SIDE && p.maxHeight ≤ MAX_SIDE && p.maxPixels < 2 ^ 64
    -- a layout of the table, an enabled colour-space row, and a depth that meets the row's
    && P.colorFits p.colorSpace p.layout
    -- the twin flag only on a layout that has one (v1: 1 RGB8, 5 RGB16)
    && (!p.alphaTwin || P.hasAlphaTwin p.layout)
    -- the codes must fit their wire fields (`layout` in flags bits 8-15, `color_space` a u16)
    && p.layout < 256 && p.colorSpace < 2 ^ 16
    -- the mask has the 14 field bits only, and is zero exactly when the metadata mode is `none`
    && p.metaMask < 2 ^ 14 && ((p.metaMode == .none) == (p.metaMask == 0))

/-- `flags u16`: bit 0 animation, bits 1-2 metadata mode, bit 3 pages permitted, bit 4 alpha twin
accepted, bits 5-7 zero, bits 8-15 the layout code (ADR-0002 decision 8). -/
def Params.flags (p : Params) : Nat :=
  (if p.animation then 1 else 0) + 2 * p.metaMode.code + 8 * (if p.pages then 1 else 0)
    + 16 * (if p.alphaTwin then 1 else 0) + 256 * p.layout

/-- The 32 bytes the host writes into the verifier's window: the 24 of ADR-0001 decision 6, then
`meta_fields u16` at offset 24 and six zero bytes (#181). -/
def Params.bytes (p : Params) : List UInt8 :=
  u16 IR_VERSION ++ u16 KIND_IMAGE ++ u32 p.maxWidth ++ u32 p.maxHeight ++ u16 p.colorSpace
    ++ u16 p.flags ++ u64 p.maxPixels ++ u16 p.metaMask ++ u16 0 ++ u32 0

/-- `fieldKept p id`: `Meta` field `id` may appear under the mask (bit `id − 1`, #181). -/
def fieldKept (p : Params) (id : Nat) : Bool :=
  1 ≤ id && (p.metaMask >>> (id - 1)) % 2 == 1

/-! ## The document value -/

/-- Typed metadata values (design §4.6). -/
inductive MetaValue where
  | text (bytes : List UInt8)
  | dateTime (year month day hour minute second : Nat)
  | utcOffset (minutes : Int)
  | rational (num den : Nat)
  | count (n : Nat)
  | gps (latE7 lonE7 : Int)
  | altitude (mm : Int)
  deriving DecidableEq, Repr

inductive MetaKind where
  | text (cap : Nat) | dateTime | utcOffset | rational | count | gps | altitude
  deriving DecidableEq, Repr

/-- The closed `MetaField` table: id ↦ kind. -/
def metaFields : List (Nat × MetaKind) :=
  [(1, .text 64), (2, .text 64), (3, .text 64), (4, .text 256), (5, .text 256), (6, .text 1024),
   (7, .dateTime), (8, .utcOffset), (9, .rational), (10, .rational), (11, .count),
   (12, .rational), (13, .gps), (14, .altitude)]

structure MetaEntry where
  field : Nat
  value : MetaValue
  deriving DecidableEq, Repr

structure AnimFrame where
  delayMs : Nat
  /-- The `Rows` bodies: samples only, any byte values. -/
  bands : List (List UInt8)
  deriving DecidableEq, Repr

structure Page where
  width : Nat
  height : Nat
  layout : Nat
  colorSpace : Nat
  frameCount : Nat
  loopCount : Nat
  frames : List AnimFrame
  deriving DecidableEq, Repr

/-- A document: metadata, then `page_count` pages of (header, frames). -/
structure Doc where
  metadata : List MetaEntry
  pages : List Page
  deriving DecidableEq, Repr

/-! ## Serialisation (the one canonical byte form) -/

def MetaValue.bytes : MetaValue → List UInt8
  | .text b => u16 b.length ++ b
  | .dateTime y mo d h mi s => u16 y ++ u8 mo ++ u8 d ++ u8 h ++ u8 mi ++ u8 s
  | .utcOffset z => i16 z
  | .rational n d => u32 n ++ u32 d
  | .count n => u32 n
  | .gps lat lon => i32 lat ++ i32 lon
  | .altitude z => i32 z

def beginFrame : Frame := frame TAG_BEGIN (MAGIC ++ u16 IR_VERSION ++ u16 KIND_IMAGE)
def endFrame : Frame := frame TAG_END []

/-- The 28-byte `ImageHeader` body. The document's counts (`meta_count`, `page_count`) are not page
fields: `serialise` writes them from the document in the first header and `0` in every later one. -/
def headerFrame (pg : Page) (metaCount pageCount : Nat) : Frame :=
  frame TAG_HEADER (u32 pg.width ++ u32 pg.height ++ u16 pg.layout ++ u16 pg.colorSpace
    ++ u32 pg.frameCount ++ u32 pg.loopCount ++ u32 metaCount ++ u32 pageCount)

def metaFrame (e : MetaEntry) : Frame := frame TAG_META (u16 e.field ++ e.value.bytes)

def animFrames (f : AnimFrame) : List Frame :=
  frame TAG_FRAMESTART (u32 f.delayMs) :: f.bands.map (frame TAG_ROWS)

def pageFrames (pg : Page) (metaCount pageCount : Nat) (metas : List Frame) : List Frame :=
  headerFrame pg metaCount pageCount :: metas ++ (pg.frames.map animFrames).flatten

/-- `Begin`, then each page (its header; after the first header, the metadata), then `End`. The
first header declares `meta_count` and `page_count`; later headers write `0` for both. -/
def serialise (d : Doc) : List Frame :=
  beginFrame :: (match d.pages with
    | [] => []
    | pg :: rest => pageFrames pg d.metadata.length d.pages.length (d.metadata.map metaFrame)
        ++ (rest.map fun q => pageFrames q 0 0 []).flatten) ++ [endFrame]

/-! ## Validity of a document -/

def isLeap (y : Nat) : Bool := y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)

def daysIn (y m : Nat) : Nat :=
  if m == 2 then (if isLeap y then 29 else 28)
  else if m == 4 || m == 6 || m == 9 || m == 11 then 30 else 31

def intIn (z : Int) (lo hi : Int) : Bool := decide (lo ≤ z) && decide (z ≤ hi)

def metaValueOk (T : Tables) : MetaKind → MetaValue → Bool
  | .text cap, .text b => 1 ≤ b.length && b.length ≤ cap && textOk T b
  | .dateTime, .dateTime y mo d h mi s =>
      1 ≤ y && y ≤ 9999 && 1 ≤ mo && mo ≤ 12 && 1 ≤ d && d ≤ daysIn y mo && h ≤ 23 && mi ≤ 59
        && s ≤ 59
  | .utcOffset, .utcOffset z => intIn z (-720) 840 && z % 15 == 0
  | .rational, .rational n d => 1 ≤ n && n < 2 ^ 32 && 1 ≤ d && d < 2 ^ 32 && Nat.gcd n d == 1
  | .count, .count n => 1 ≤ n && n ≤ 16777215
  | .gps, .gps lat lon => intIn lat (-900000000) 900000000 && intIn lon (-1800000000) 1800000000
  | .altitude, .altitude z => intIn z (-1000000000) 1000000000
  | _, _ => false

def metaEntryOk (T : Tables) (e : MetaEntry) : Bool :=
  match metaFields.lookup e.field with
  | some k => metaValueOk T k e.value
  | none => false

def strictlyAscending : List Nat → Bool
  | a :: b :: rest => a < b && strictlyAscending (b :: rest)
  | _ => true

def metaOk (P : Profile) (p : Params) (metadata : List MetaEntry) : Bool :=
  (p.metaMode != .none || metadata.isEmpty) && strictlyAscending (metadata.map (·.field))
    && metadata.all (metaEntryOk P.text) && metadata.all (fun e => fieldKept p e.field)

def animFrameOk (still : Bool) (width height : Nat) (l : Layout) (f : AnimFrame) : Bool :=
  (if still then f.delayMs == 0 else f.delayMs ≤ MAX_DELAY_MS)
    && f.bands.map List.length == bandLengths width height l

/-- The page's layout is the policy's, or its alpha twin when the params accept it. -/
def layoutAdmitted (p : Params) (code : Nat) : Bool :=
  code == p.layout || (p.alphaTwin && code == p.layout + 1)

def pageOk (P : Profile) (p : Params) (pg : Page) : Bool :=
  match P.layouts.lookup pg.layout with
  | none => false
  | some l =>
    layoutAdmitted p pg.layout && pg.colorSpace == p.colorSpace
      && 1 ≤ pg.width && pg.width ≤ p.maxWidth && 1 ≤ pg.height && pg.height ≤ p.maxHeight
      && pg.width * pg.height ≤ p.maxPixels
      && 1 ≤ pg.frameCount && pg.frameCount < 2 ^ 32 && (pg.frameCount == 1 || p.animation)
      && (if pg.frameCount == 1 then pg.loopCount == 0 else pg.loopCount ≤ MAX_LOOP)
      && pg.frames.length == pg.frameCount
      && pg.frames.all (animFrameOk (pg.frameCount == 1) pg.width pg.height l)

/-- One layout per document: every page repeats the first page's (owner decision Q9). -/
def oneLayout : List Page → Bool
  | [] => true
  | pg :: rest => rest.all (·.layout == pg.layout)

def docOk (P : Profile) (p : Params) (d : Doc) : Bool :=
  p.ok P && !d.pages.isEmpty && P.pagesOk d.pages.length && (d.pages.length == 1 || p.pages)
    && metaOk P p d.metadata && d.pages.all (pageOk P p) && oneLayout d.pages

/-! ## The acceptance predicate -/

/-- **`SafeIR`**: the frames are exactly the serialisation of a valid document. -/
def SafeIR (P : Profile) (p : Params) (frames : List Frame) : Prop :=
  ∃ d, docOk P p d = true ∧ serialise d = frames

/-- `SafeIR_v1(params, stream)` of ADR-0002 §8, once the generated `Tables.v1` is supplied. -/
abbrev SafeIR_v1 (T : Tables) := SafeIR (Profile.v1 T)

/-! ## Executable form, for kernel-evaluated cases -/

def toInt (bits n : Nat) : Int := if n < 2 ^ (bits - 1) then n else (n : Int) - 2 ^ bits

def tagOf (f : Frame) : Nat := field f 0 4
def body (f : Frame) : List UInt8 := f.drop FRAME_HEADER

/-- Reads a `Meta` body by its field's kind. Lax: `serialise` re-checks every byte. -/
def parseMeta (b : List UInt8) : Option MetaEntry :=
  let id := field b 0 2
  let v := b.drop 2
  match metaFields.lookup id with
  | some (.text _) => some ⟨id, .text (v.drop 2)⟩
  | some .dateTime => some ⟨id, .dateTime (field v 0 2) (field v 2 1) (field v 3 1) (field v 4 1)
      (field v 5 1) (field v 6 1)⟩
  | some .utcOffset => some ⟨id, .utcOffset (toInt 16 (field v 0 2))⟩
  | some .rational => some ⟨id, .rational (field v 0 4) (field v 4 4)⟩
  | some .count => some ⟨id, .count (field v 0 4)⟩
  | some .gps => some ⟨id, .gps (toInt 32 (field v 0 4)) (toInt 32 (field v 4 4))⟩
  | some .altitude => some ⟨id, .altitude (toInt 32 (field v 0 4))⟩
  | none => none

/-- Greedy: each `FrameStart` takes the `Rows` frames that follow it. -/
def parseAnims : Nat → List Frame → List AnimFrame × List Frame
  | 0, fs => ([], fs)
  | _, [] => ([], [])
  | n + 1, f :: rest =>
    if tagOf f == TAG_FRAMESTART then
      let rows := rest.takeWhile (tagOf · == TAG_ROWS)
      let (more, out) := parseAnims n (rest.dropWhile (tagOf · == TAG_ROWS))
      (⟨field (body f) 0 4, rows.map body⟩ :: more, out)
    else ([], f :: rest)

/-- Pages until `End`; metadata only after the first header. Of the 28-byte header body it reads the
page fields (offsets 0-19); `meta_count` (offset 20) and `page_count` (offset 24) are left to
`serialise`, which writes them from the document, so `safeIRb` checks them byte for byte. -/
def parsePages : Nat → Bool → List Frame → Option (List MetaEntry × List Page)
  | 0, _, _ => none
  | _, _, [] => none
  | n + 1, first, f :: rest =>
    if tagOf f == TAG_END then (if rest.isEmpty then some ([], []) else none)
    else if tagOf f == TAG_HEADER then
      let hb := body f
      let metaFs := if first then rest.takeWhile (tagOf · == TAG_META) else []
      let rest1 := if first then rest.dropWhile (tagOf · == TAG_META) else rest
      match metaFs.mapM (parseMeta ∘ body), parsePages n false (parseAnims rest1.length rest1).2 with
      | some metas, some (_, pages) =>
        let pg : Page := ⟨field hb 0 4, field hb 4 4, field hb 8 2, field hb 10 2, field hb 12 4,
          field hb 16 4, (parseAnims rest1.length rest1).1⟩
        some (metas, pg :: pages)
      | _, _ => none
    else none

def parse : List Frame → Option Doc
  | [] => none
  | _ :: rest => (parsePages (rest.length + 1) true rest).map fun (m, pgs) => ⟨m, pgs⟩

/-- Decides `SafeIR` (see `safeIRb_iff`): read, validate, and re-serialise to the same bytes. -/
def safeIRb (P : Profile) (p : Params) (frames : List Frame) : Bool :=
  match parse frames with
  | some d => docOk P p d && serialise d == frames
  | none => false

end OpenCDR.IR
