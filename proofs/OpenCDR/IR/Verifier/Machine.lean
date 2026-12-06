import OpenCDR.IR.Abi
import OpenCDR.IR.Verifier.Bytes
import OpenCDR.IR.Verifier.Layout
import OpenCDR.IR.Verifier.Meta

set_option compiler.extract_closed false

/-!
# The phase machine: one frame per step (ADR-0002 decision 1, ADR-0001 decision 6)

Grammar, checked one frame per step: `Begin FirstPage Page* End`, where a page is its header, then
(first page only) its `Meta` frames, then for each frame a `FrameStart` and its `Rows`. A `Rows`
frame is judged by tag and by the length derived from its page header; its samples are never read.
The whole memory of the verifier is the 64-byte `State`, unpacked into named words on each step.
-/

namespace OpenCDR.IR.Verifier


def phaseBegin : UInt64 := 0
def phaseHeader : UInt64 := 1
def phaseMeta : UInt64 := 2
def phaseStart : UInt64 := 3
def phaseRows : UInt64 := 4
def phaseEnd : UInt64 := 5
def phaseDone : UInt64 := 6

def tagEnd : UInt64 := 0x0002
def tagHeader : UInt64 := 0x0101
def tagMeta : UInt64 := 0x0102
def tagFrameStart : UInt64 := 0x0103
def tagRows : UInt64 := 0x0104

/-- `BAND_BYTES` (2^19, ADR-0004 decision 8). -/
def bandBytes : UInt64 := 524288
/-- `MAX_DELAY_MS`. -/
def maxDelayMs : UInt64 := 655350
/-- `MAX_LOOP`. -/
def maxLoop : UInt64 := 65535

/-- The `Begin` frame: tag 1, body length 8, `"OCIR"`, `ir_version = 1`, `kind = 1`. -/
def beginFrame : List UInt8 :=
  [0x01, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x4F, 0x43, 0x49, 0x52, 0x01, 0x00, 0x01, 0x00]

/-- The verifier's memory, named. Words of the `State` pack as: `w0` phase; `w1` pages done | page
count; `w2` frames done | frame count (this page); `w3` height | rows left; `w4` row bytes | band
rows; `w5` layout | meta count | meta done | last field id. Every field is a `UInt64` word. -/
structure Machine where
  phase : UInt64
  pagesDone : UInt64
  pageCount : UInt64
  framesDone : UInt64
  frameCount : UInt64
  height : UInt64
  rowsLeft : UInt64
  rowBytes : UInt64
  bandRows : UInt64
  layout : UInt64
  metaCount : UInt64
  metaDone : UInt64
  lastMeta : UInt64

def unpack (s : OpenCDR.IR.State) : Machine :=
  { phase := s.w0
    pagesDone := s.w1 &&& 0xFFFFFFFF
    pageCount := s.w1 >>> 32
    framesDone := s.w2 &&& 0xFFFFFFFF
    frameCount := s.w2 >>> 32
    height := s.w3 &&& 0xFFFFFFFF
    rowsLeft := s.w3 >>> 32
    rowBytes := s.w4 &&& 0xFFFFFFFF
    bandRows := s.w4 >>> 32
    layout := s.w5 &&& 0xFFFF
    metaCount := (s.w5 >>> 16) &&& 0xFF
    metaDone := (s.w5 >>> 24) &&& 0xFF
    lastMeta := (s.w5 >>> 32) &&& 0xFFFF }

def pack (m : Machine) : OpenCDR.IR.State :=
  ⟨m.phase,
   m.pagesDone ||| (m.pageCount <<< 32),
   m.framesDone ||| (m.frameCount <<< 32),
   m.height ||| (m.rowsLeft <<< 32),
   m.rowBytes ||| (m.bandRows <<< 32),
   m.layout ||| (m.metaCount <<< 16) ||| (m.metaDone <<< 24) ||| (m.lastMeta <<< 32),
   0, 0⟩

/-- After the last band of a frame: the page's next frame, the next page's header, or `End`. -/
def afterFrame (m : Machine) : Machine :=
  if ltW m.framesDone m.frameCount then { m with phase := phaseStart, rowsLeft := 0 }
  else if ltW m.pagesDone m.pageCount then { m with phase := phaseHeader, rowsLeft := 0 }
  else { m with phase := phaseEnd, rowsLeft := 0 }

/-- `Begin`: exactly the 16 bytes of `beginFrame`. -/
def beginStep (m : Machine) (fr : List UInt8) : Option Machine := do
  need (sameBytes fr beginFrame)
  pure { m with phase := phaseHeader }

/-- `ImageHeader` (28-byte body). The first header declares the document's counts and the page
geometry; a later one repeats the layout and carries zero counts. Every page is checked against the
policy: sides, pixels per page, colour space, the layout (or its alpha twin), the frame count and the
loop count. -/
def headerStep (m : Machine) (p : VParams) (tag blen : UInt64) (fr : List UInt8) :
    Option Machine := do
  need (decide (tag = tagHeader) && decide (blen = 28))
  let width ← u32At fr 8
  let height ← u32At fr 12
  let layout ← u16At fr 16
  let cs ← u16At fr 18
  let fc ← u32At fr 20
  let loop ← u32At fr 24
  let mc ← u32At fr 28
  let pc ← u32At fr 32
  let first := decide (m.pagesDone = 0)
  if first then
    need (decide (pc ≠ 0) && (decide (pc = 1) || p.pages) && leW mc 14
      && (decide (mc = 0) || decide (p.metaMode ≠ 0)))
    need (decide (layout = p.layout) || (p.alphaTwin && decide (layout = p.layout + 1)))
  else
    need (decide (pc = 0) && decide (mc = 0) && decide (layout = m.layout))
  need (decide (cs = p.colour) && colourFits cs layout)
  need (leW 1 width && leW width p.maxWidth && leW 1 height && leW height p.maxHeight)
  need (leW (width * height) p.maxPixels)
  need (decide (fc ≠ 0) && (decide (fc = 1) || p.animation))
  need (if decide (fc = 1) then decide (loop = 0) else leW loop maxLoop)
  let rb := width * pixelBytes layout
  let q := bandBytes / rb
  pure { phase := if decide (mc = 0) then phaseStart else phaseMeta
         pagesDone := m.pagesDone + 1
         pageCount := if first then pc else m.pageCount
         framesDone := 0
         frameCount := fc
         height := height
         rowsLeft := 0
         rowBytes := rb
         bandRows := if decide (q = 0) then 1 else q
         layout := if first then layout else m.layout
         metaCount := mc
         metaDone := 0
         lastMeta := 0 }

/-- One `Meta` frame; the document's `meta_count` of them follow the first header. -/
def metaStep (L : Lookups) (p : VParams) (m : Machine) (tag : UInt64) (fr : List UInt8) (len : UInt64) :
    Option Machine := do
  need (decide (tag = tagMeta) && ltW m.metaDone m.metaCount)
  let id ← metaFrameOk L fr len m.lastMeta
  -- the field's bit must be in the mask (#181): bit `id − 1`; the `1 ≤ id` test is local
  need (leW 1 id && decide (((p.metaMask >>> (id - 1)) &&& 1) = 1))
  let done := m.metaDone + 1
  pure { m with metaDone := done, lastMeta := id,
                phase := if decide (done = m.metaCount) then phaseStart else phaseMeta }

/-- `FrameStart` (4-byte body): `0` for a still page, at most `MAX_DELAY_MS` otherwise. -/
def startStep (m : Machine) (tag blen : UInt64) (fr : List UInt8) : Option Machine := do
  need (decide (tag = tagFrameStart) && decide (blen = 4) && ltW m.framesDone m.frameCount)
  let delay ← u32At fr 8
  need (if decide (m.frameCount = 1) then decide (delay = 0) else leW delay maxDelayMs)
  pure { m with phase := phaseRows, framesDone := m.framesDone + 1, rowsLeft := m.height }

/-- `Rows`: the length is `min(band_rows, rows left) × row bytes`, from the page header. The samples
are never read, so the window is not needed. -/
def rowsStep (m : Machine) (tag blen : UInt64) : Option Machine := do
  need (decide (tag = tagRows))
  let rows := if leW m.bandRows m.rowsLeft then m.bandRows else m.rowsLeft
  need (decide (rows ≠ 0) && decide (blen = rows * m.rowBytes))
  let left := m.rowsLeft - rows
  pure (if decide (left = 0) then afterFrame { m with rowsLeft := 0 } else { m with rowsLeft := left })

/-- `End`: only once every declared page is present. Nothing may follow it. -/
def endStep (m : Machine) (tag blen : UInt64) : Option Machine := do
  need (decide (tag = tagEnd) && decide (blen = 0) && decide (m.pagesDone = m.pageCount))
  pure { m with phase := phaseDone }

/-- One step: `len` is the frame length, `win` the window (the first `min(len, 4096)` bytes). The
frame's tag and body length are read from the window first; every control frame must lie wholly
inside the window, and only the first `len` window bytes are read. -/
def stepMachine (L : Lookups) (p : VParams) (m : Machine) (len : UInt64) (win : List UInt8) :
    Option Machine := do
  let tag ← u32At win 0
  let blen ← u32At win 4
  need (decide (blen + 8 = len))
  if decide (m.phase = phaseRows) then
    rowsStep m tag blen
  else do
    let fr ← takeExact win len
    if decide (m.phase = phaseBegin) then beginStep m fr
    else if decide (m.phase = phaseHeader) then headerStep m p tag blen fr
    else if decide (m.phase = phaseMeta) then metaStep L p m tag fr len
    else if decide (m.phase = phaseStart) then startStep m tag blen fr
    else if decide (m.phase = phaseEnd) then endStep m tag blen
    else none

end OpenCDR.IR.Verifier
