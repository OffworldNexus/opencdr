import OpenCDR.IR.Proofs.Sim.StepFrames
import OpenCDR.IR.Proofs.Sim.Context
import OpenCDR.IR.Proofs.Sim.Bridge
import OpenCDR.IR.Proofs.Sim.HeaderSpec

/-!
# One header frame, one step: the first header's iff on `headerStep` (#87, T1/T2 layer 2, the `Header` row)

`Machine.headerStep` judges an `ImageHeader` (28-byte body, tag `0x0101`). This module holds the machine
record a header leaves (`headerState`), the frame lemmas that relate the step's reads to `headerFrame`, and the
first header's iff on the step, `header_first_core`. `StepHeaderMachine.lean` holds the later header, the window
that reads the frame's tag and length, and the two machine-level iffs. The spec side is `HeaderSpec.lean`.

A refusal returns `none`. Nothing here says the caller's state is left alone on a refusal: the state is written only
on accept, which is the glue's obligation (`glue.c`, the model of `Abi.run`). The iffs give the acceptance set: a state
comes back exactly for the frames the spec accepts, and that state is the one the frame determines.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- The machine record a page's header leaves: the plan's `Header` row (`pagesDone` counts the page, `pageCount`
is the declared count, `rowBytes` and `bandRows` are the page's). A first header sets the layout and the page count;
a later one keeps them. -/
def headerState (m : Machine) (pg : Page) (mc pc : Nat) (first : Bool) : Machine :=
  { phase := if mc = 0 then phaseStart else phaseMeta
    pagesDone := m.pagesDone + 1
    pageCount := if first then UInt64.ofNat pc else m.pageCount
    framesDone := 0
    frameCount := UInt64.ofNat pg.frameCount
    height := UInt64.ofNat pg.height
    rowsLeft := 0
    rowBytes := UInt64.ofNat (pg.width * specBpp pg.layout)
    bandRows := UInt64.ofNat (max 1 (524288 / (pg.width * specBpp pg.layout)))
    layout := if first then UInt64.ofNat pg.layout else m.layout
    metaCount := UInt64.ofNat mc
    metaDone := 0
    lastMeta := 0 }

/-! ## The header body: its fields and its split -/

/-- The body of a header frame: width, height, layout, colour space, frame count, loop count, metadata count,
page count (`headerFrame`). -/
def hdrBody (pg : Page) (mc pc : Nat) : List UInt8 :=
  u32 pg.width ++ u32 pg.height ++ u16 pg.layout ++ u16 pg.colorSpace ++ u32 pg.frameCount ++ u32 pg.loopCount
    ++ u32 mc ++ u32 pc

theorem headerFrame_eq (pg : Page) (mc pc : Nat) : headerFrame pg mc pc = frame 0x0101 (hdrBody pg mc pc) := rfl

/-- The fields of a header body are the page's words (each modulo its width). Rules out a field read from the
wrong position of the body. -/
theorem hdrBody_fields (pg : Page) (mc pc : Nat) :
    OpenCDR.IR.field (hdrBody pg mc pc) 0 4 = pg.width % 4294967296 ∧
    OpenCDR.IR.field (hdrBody pg mc pc) 4 4 = pg.height % 4294967296 ∧
    OpenCDR.IR.field (hdrBody pg mc pc) 8 2 = pg.layout % 65536 ∧
    OpenCDR.IR.field (hdrBody pg mc pc) 10 2 = pg.colorSpace % 65536 ∧
    OpenCDR.IR.field (hdrBody pg mc pc) 12 4 = pg.frameCount % 4294967296 ∧
    OpenCDR.IR.field (hdrBody pg mc pc) 16 4 = pg.loopCount % 4294967296 ∧
    OpenCDR.IR.field (hdrBody pg mc pc) 20 4 = mc % 4294967296 ∧
    OpenCDR.IR.field (hdrBody pg mc pc) 24 4 = pc % 4294967296 := by
  unfold hdrBody
  simp [u16, u32, OpenCDR.IR.Proofs.field_left, OpenCDR.IR.Proofs.field_skip, OpenCDR.IR.Proofs.field_le,
    OpenCDR.IR.Proofs.le_length]

/-- A header frame's 28-byte body is its eight fields, read in order from byte 8 of the frame. Rules out a header
whose bytes do not re-serialise to the page's words: the split is by the offsets of `ImageHeader`. -/
theorem frame_body_split (f : List UInt8) (h : f.length = 36) :
    f.drop 8 = u32 (OpenCDR.IR.field f 8 4) ++ u32 (OpenCDR.IR.field f 12 4) ++ u16 (OpenCDR.IR.field f 16 2)
      ++ u16 (OpenCDR.IR.field f 18 2) ++ u32 (OpenCDR.IR.field f 20 4) ++ u32 (OpenCDR.IR.field f 24 4)
      ++ u32 (OpenCDR.IR.field f 28 4) ++ u32 (OpenCDR.IR.field f 32 4) := by
  have s1 : (f.drop 8).take 4 ++ f.drop (8 + 4) = f.drop 8 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s2 : (f.drop 12).take 4 ++ f.drop (12 + 4) = f.drop 12 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s3 : (f.drop 16).take 2 ++ f.drop (16 + 2) = f.drop 16 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s4 : (f.drop 18).take 2 ++ f.drop (18 + 2) = f.drop 18 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s5 : (f.drop 20).take 4 ++ f.drop (20 + 4) = f.drop 20 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s6 : (f.drop 24).take 4 ++ f.drop (24 + 4) = f.drop 24 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s7 : (f.drop 28).take 4 ++ f.drop (28 + 4) = f.drop 28 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s8 : (f.drop 32).take 4 ++ f.drop (32 + 4) = f.drop 32 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have e : f.drop 36 = [] := List.drop_of_length_le (by omega)
  simp only [show (8:Nat) + 4 = 12 from rfl, show (12:Nat) + 4 = 16 from rfl,
    show (16:Nat) + 2 = 18 from rfl, show (18:Nat) + 2 = 20 from rfl, show (20:Nat) + 4 = 24 from rfl,
    show (24:Nat) + 4 = 28 from rfl, show (28:Nat) + 4 = 32 from rfl, show (32:Nat) + 4 = 36 from rfl,
    e, List.append_nil] at s1 s2 s3 s4 s5 s6 s7 s8
  have s8' : (f.drop 32).take 4 = f.drop 32 := by simpa using s8
  unfold u32 u16
  rw [le_field f 8 4 (by omega), le_field f 12 4 (by omega), le_field f 16 2 (by omega),
    le_field f 18 2 (by omega), le_field f 20 4 (by omega), le_field f 24 4 (by omega),
    le_field f 28 4 (by omega), le_field f 32 4 (by omega)]
  simp only [List.append_assoc, s8', s7, s6, s5, s4, s3, s2, s1]

/-- The header words of a 36-byte frame: each read of `headerStep` is the frame's field at its offset. -/
theorem hdr_reads (fr : List UInt8) (hl : fr.length = 36) :
    u32At fr 8 = some (UInt64.ofNat (OpenCDR.IR.field fr 8 4)) ∧
    u32At fr 12 = some (UInt64.ofNat (OpenCDR.IR.field fr 12 4)) ∧
    u16At fr 16 = some (UInt64.ofNat (OpenCDR.IR.field fr 16 2)) ∧
    u16At fr 18 = some (UInt64.ofNat (OpenCDR.IR.field fr 18 2)) ∧
    u32At fr 20 = some (UInt64.ofNat (OpenCDR.IR.field fr 20 4)) ∧
    u32At fr 24 = some (UInt64.ofNat (OpenCDR.IR.field fr 24 4)) ∧
    u32At fr 28 = some (UInt64.ofNat (OpenCDR.IR.field fr 28 4)) ∧
    u32At fr 32 = some (UInt64.ofNat (OpenCDR.IR.field fr 32 4)) := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;>
    first
    | (rw [u32At_eq fr _ (by decide)]; simp [hl])
    | (rw [u16At_eq fr _ (by decide)]; simp [hl])

/-- The verifier's band rows (`if bandBytes / rb = 0 then 1 else bandBytes / rb`) are `max 1 (BAND_BYTES / rb)`. Rules
out a band height the spec's `bandLengths` does not give. -/
theorem band_word (rb : UInt64) :
    (if bandBytes / rb = 0 then (1 : UInt64) else bandBytes / rb) = UInt64.ofNat (max 1 (524288 / rb.toNat)) := by
  have hq : (bandBytes / rb).toNat = 524288 / rb.toNat := by
    rw [UInt64.toNat_div]; rfl
  split
  · rename_i hc
    have h0 : 524288 / rb.toNat = 0 := by
      have := congrArg UInt64.toNat hc
      rw [hq] at this
      exact this
    rw [h0]
    rfl
  · rename_i hc
    have hpos : 524288 / rb.toNat ≠ 0 := by
      intro h0
      apply hc
      apply UInt64.toNat_inj.mp
      rw [hq, h0]
      rfl
    apply UInt64.toNat_inj.mp
    rw [hq, UInt64.toNat_ofNat', Nat.max_eq_right (by omega), Nat.mod_eq_of_lt]
    exact Nat.lt_of_le_of_lt (Nat.div_le_self _ _) (by decide)

/-- The metadata mode's `none` test: a code is `none` exactly when it is `0` (the inverse of `MetaMode.code`).
Rules out a metadata rule read against the wrong mode. -/
theorem ofCode_ne_none (m : Nat) : MetaMode.ofCode m ≠ MetaMode.none ↔ m ≠ 0 := by
  unfold MetaMode.ofCode
  by_cases h0 : m = 0
  · simp [h0]
  · by_cases h1 : m = 1 <;> simp [h0, h1]

/-- A parameter's metadata mode is not `none` exactly when its word is not `0`. -/
theorem ofCode_toNat_ne (x : UInt64) : MetaMode.ofCode x.toNat ≠ MetaMode.none ↔ x ≠ 0 := by
  rw [ofCode_ne_none]
  exact ⟨fun h hx => h (by subst hx; rfl), fun h hx => h (UInt64.toNat_inj.mp (hx.trans u64_zero_toNat.symm))⟩

/-! ## The first header: the record the step writes -/

/-- The verifier's first-header record, over the page's values, is `headerState` (the page's width times its spec
bytes per pixel; the band rows are `max 1 (BAND_BYTES / rowBytes)`). Rules out a state whose row or band sizes come
from another pixel size than the spec's. -/
theorem headerRec_eq (m : Machine) (pg : Page) (mc pc : Nat) (hlay : pg.layout < 256) (hw : pg.width < 2 ^ 32)
    (hmc : mc < 2 ^ 64) :
    ({ phase := if decide (UInt64.ofNat mc = 0) = true then phaseStart else phaseMeta
       pagesDone := m.pagesDone + 1
       pageCount := UInt64.ofNat pc
       framesDone := 0
       frameCount := UInt64.ofNat pg.frameCount
       height := UInt64.ofNat pg.height
       rowsLeft := 0
       rowBytes := UInt64.ofNat pg.width * pixelBytes (UInt64.ofNat pg.layout)
       bandRows := if decide (bandBytes / (UInt64.ofNat pg.width * pixelBytes (UInt64.ofNat pg.layout)) = 0) = true
         then 1 else bandBytes / (UInt64.ofNat pg.width * pixelBytes (UInt64.ofNat pg.layout))
       layout := UInt64.ofNat pg.layout
       metaCount := UInt64.ofNat mc
       metaDone := 0
       lastMeta := 0 } : Machine) = headerState m pg mc pc true := by
  have hrb : UInt64.ofNat pg.width * pixelBytes (UInt64.ofNat pg.layout)
      = UInt64.ofNat (pg.width * specBpp pg.layout) := by
    rw [pixelBytes_specBpp pg.layout hlay, ofNat_mul_word]
  have hs := specBpp_le pg.layout hlay
  have hbound : pg.width * specBpp pg.layout < 2 ^ 64 := by
    have h1 : pg.width * specBpp pg.layout ≤ pg.width * 8 := Nat.mul_le_mul_left _ hs
    have h2 : pg.width * 8 < 2 ^ 64 := by omega
    omega
  have hrbN : (UInt64.ofNat (pg.width * specBpp pg.layout)).toNat = pg.width * specBpp pg.layout :=
    toNat_ofNat_lt' _ hbound
  simp only [hrb, headerState, ↓reduceIte, decide_eq_true_eq, ofNat_eq_iff' mc 0 hmc, u64_zero_toNat]
  rw [band_word, hrbN]

/-! ## The first header's frame: its fields and its bytes -/

/-- The page a first header declares: its body's fields (`ImageHeader`, offsets 8 to 31 of the frame). -/
def pageOfHdr (f : List UInt8) : Page :=
  ⟨OpenCDR.IR.field f 8 4, OpenCDR.IR.field f 12 4, OpenCDR.IR.field f 16 2, OpenCDR.IR.field f 18 2,
    OpenCDR.IR.field f 20 4, OpenCDR.IR.field f 24 4, []⟩

/-- A 36-byte frame of tag `0x0101` and body length `28` is `headerFrame` of its own fields. Rules out a header whose
fields do not re-serialise to the frame's bytes (the split of `frame_body_split`). -/
theorem hdr_frame_of (f : List UInt8) (hl : f.length = 36) (h0 : OpenCDR.IR.field f 0 4 = 257)
    (h4 : OpenCDR.IR.field f 4 4 = 28) :
    f = headerFrame (pageOfHdr f) (OpenCDR.IR.field f 28 4) (OpenCDR.IR.field f 32 4) := by
  have hdrop : (f.drop 8).length = OpenCDR.IR.field f 4 4 := by
    rw [h4, List.length_drop, hl]
  have hfe := frame_split f (by omega) hdrop
  rw [h0] at hfe
  have hbody := frame_body_split f hl
  refine hfe.trans ?_
  rw [headerFrame_eq]
  exact congrArg (frame 257) hbody

theorem mod32_id (x : Nat) (hx : x < 2 ^ 32) : x % 4294967296 = x := Nat.mod_eq_of_lt hx
theorem mod16_id (x : Nat) (hx : x < 2 ^ 16) : x % 65536 = x := Nat.mod_eq_of_lt hx

/-- The fields of `headerFrame` at their offsets: each header word is the page's value (below its width). Rules out
a header word read from another offset than the one `ImageHeader` names. -/
theorem hdr_fields (pg : Page) (mc pc : Nat) (h1 : pg.width < 2 ^ 32) (h2 : pg.height < 2 ^ 32)
    (h3 : pg.layout < 2 ^ 16) (h4 : pg.colorSpace < 2 ^ 16) (h5 : pg.frameCount < 2 ^ 32)
    (h6 : pg.loopCount < 2 ^ 32) (h7 : mc < 2 ^ 32) (h8 : pc < 2 ^ 32) :
    OpenCDR.IR.field (headerFrame pg mc pc) 8 4 = pg.width ∧
    OpenCDR.IR.field (headerFrame pg mc pc) 12 4 = pg.height ∧
    OpenCDR.IR.field (headerFrame pg mc pc) 16 2 = pg.layout ∧
    OpenCDR.IR.field (headerFrame pg mc pc) 18 2 = pg.colorSpace ∧
    OpenCDR.IR.field (headerFrame pg mc pc) 20 4 = pg.frameCount ∧
    OpenCDR.IR.field (headerFrame pg mc pc) 24 4 = pg.loopCount ∧
    OpenCDR.IR.field (headerFrame pg mc pc) 28 4 = mc ∧
    OpenCDR.IR.field (headerFrame pg mc pc) 32 4 = pc := by
  obtain ⟨e0, e4, e8, e10, e12, e16, e20, e24⟩ := hdrBody_fields pg mc pc
  have f8 : OpenCDR.IR.field (headerFrame pg mc pc) 8 4 = OpenCDR.IR.field (hdrBody pg mc pc) 0 4 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 0 4
  have f12 : OpenCDR.IR.field (headerFrame pg mc pc) 12 4 = OpenCDR.IR.field (hdrBody pg mc pc) 4 4 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 4 4
  have f16 : OpenCDR.IR.field (headerFrame pg mc pc) 16 2 = OpenCDR.IR.field (hdrBody pg mc pc) 8 2 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 8 2
  have f18 : OpenCDR.IR.field (headerFrame pg mc pc) 18 2 = OpenCDR.IR.field (hdrBody pg mc pc) 10 2 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 10 2
  have f20 : OpenCDR.IR.field (headerFrame pg mc pc) 20 4 = OpenCDR.IR.field (hdrBody pg mc pc) 12 4 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 12 4
  have f24 : OpenCDR.IR.field (headerFrame pg mc pc) 24 4 = OpenCDR.IR.field (hdrBody pg mc pc) 16 4 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 16 4
  have f28 : OpenCDR.IR.field (headerFrame pg mc pc) 28 4 = OpenCDR.IR.field (hdrBody pg mc pc) 20 4 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 20 4
  have f32 : OpenCDR.IR.field (headerFrame pg mc pc) 32 4 = OpenCDR.IR.field (hdrBody pg mc pc) 24 4 := by
    rw [headerFrame_eq]; exact field_frame_body _ _ 24 4
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · rw [f8, e0]; exact mod32_id _ h1
  · rw [f12, e4]; exact mod32_id _ h2
  · rw [f16, e8]; exact mod16_id _ h3
  · rw [f18, e10]; exact mod16_id _ h4
  · rw [f20, e12]; exact mod32_id _ h5
  · rw [f24, e16]; exact mod32_id _ h6
  · rw [f28, e20]; exact mod32_id _ h7
  · rw [f32, e24]; exact mod32_id _ h8

/-- **The loop-count guard.** A still page (one frame) has loop `0`; an animation has at most `MAX_LOOP`. Rules out a
loop count read against the wrong frame-count test. -/
theorem loop_guard_iff (fc lp : Nat) (hf : fc < 2 ^ 32) (hl : lp < 2 ^ 32) :
    (if decide (UInt64.ofNat fc = 1) = true then decide (UInt64.ofNat lp = 0)
      else leW (UInt64.ofNat lp) maxLoop) = true ↔
      (if fc = 1 then lp = 0 else lp ≤ MAX_LOOP) := by
  have hfc := lt64_of32 hf
  have hlc := lt64_of32 hl
  by_cases h1 : fc = 1
  · have e1 : decide (UInt64.ofNat fc = 1) = true := by
      rw [decide_eq_true_eq, ofNat_eq_iff' fc 1 hfc, u64_one_toNat]; exact h1
    simp only [e1, eq_true h1, ↓reduceIte, decide_eq_true_eq, ofNat_eq_iff' lp 0 hlc, u64_zero_toNat]
  · have e1 : decide (UInt64.ofNat fc = 1) = false := by
      rw [decide_eq_false_iff_not, ofNat_eq_iff' fc 1 hfc, u64_one_toNat]; exact h1
    simp only [e1, eq_false h1, ↓reduceIte, Bool.false_eq_true, leW_ofNat_l lp maxLoop hlc, u64_maxLoop_toNat]

/-! ## The first header's step -/

/-- **The first header (`pagesDone = 0`) of a document, as `headerStep` judges it.** On a 36-byte frame whose tag and
body length are the header's (`FrameWords`), the step returns the state the plan names iff the frame is
`headerFrame pg mc pc` for a page satisfying `headerFirstOk`. The bounds of the decoded parameters come from the
context (`Context.lean`). Rules out a first page whose layout, colour space, sides, pixels, frame or loop count, page
count or metadata count disagree with the spec, and a state whose row or band sizes come from another pixel size. -/
theorem header_first_core (c : StepCtx) (m : Machine) (f : List UInt8) (fw : FrameWords f) (hp : m.pagesDone = 0)
    (m' : Machine) :
    headerStep m c.p tagHeader 28 f = some m' ↔
      ∃ pg mc pc, f = headerFrame pg mc pc ∧ headerFirstOk c.T (paramsOfV c.p) pg mc pc ∧
        m' = headerState m pg mc pc true := by
  obtain ⟨T, -, p, bnd⟩ := c
  obtain ⟨hl, h0, h4⟩ := fw
  have hpl := bnd.layout
  have hw := bnd.width
  have hh := bnd.height
  have hfirst : decide (m.pagesDone = 0) = true := by simp [hp]
  have hsucc : (p.layout + 1).toNat = p.layout.toNat + 1 := toNat_succ_small p.layout (by omega)
  obtain ⟨r8, r12, r16, r18, r20, r24, r28, r32⟩ := hdr_reads f hl
  constructor
  · intro h
    unfold headerStep at h
    rw [r8, r12, r16, r18, r20, r24, r28, r32] at h
    simp only [hfirst, ↓reduceIte, some_bind_eq, need_bind_some_iff, pure_some_eq, Option.some.injEq] at h
    obtain ⟨-, gp, gl, gc, gs, gm, gf, gfl, rfl⟩ := h
    have b8 : OpenCDR.IR.field f 8 4 < 2 ^ 64 := lt64_of32 (field4_lt' f 8)
    have b12 : OpenCDR.IR.field f 12 4 < 2 ^ 64 := lt64_of32 (field4_lt' f 12)
    have b16 : OpenCDR.IR.field f 16 2 < 2 ^ 64 := Nat.lt_trans (field2_lt' f 16) (by decide)
    have b18 : OpenCDR.IR.field f 18 2 < 2 ^ 64 := Nat.lt_trans (field2_lt' f 18) (by decide)
    have b20 : OpenCDR.IR.field f 20 4 < 2 ^ 64 := lt64_of32 (field4_lt' f 20)
    have b28 : OpenCDR.IR.field f 28 4 < 2 ^ 64 := lt64_of32 (field4_lt' f 28)
    have b32 : OpenCDR.IR.field f 32 4 < 2 ^ 64 := lt64_of32 (field4_lt' f 32)
    have bmul : OpenCDR.IR.field f 8 4 * OpenCDR.IR.field f 12 4 < 2 ^ 64 := by
      have hA : OpenCDR.IR.field f 8 4 ≤ 4294967295 := by have := field4_lt' f 8; omega
      have hB : OpenCDR.IR.field f 12 4 ≤ 4294967295 := by have := field4_lt' f 12; omega
      exact Nat.lt_of_le_of_lt (Nat.mul_le_mul hA hB) (by decide)
    simp only [Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq, ne_eq, ofNat_mul_word, ofNat_eq_iff',
      leW_ofNat_l, leW_ofNat_r, colourFits_iff, toNat_ofNat_lt', u64_zero_toNat, u64_one_toNat,
      u64_fourteen_toNat, hsucc, b8, b12, b16, b18, b20, b28, b32, bmul] at gp gl gc gs gm gf
    have hG := (loop_guard_iff _ _ (field4_lt' f 20) (field4_lt' f 24)).mp gfl
    obtain ⟨⟨⟨gp0, gp1⟩, gp2⟩, gp3⟩ := gp
    obtain ⟨gc1, gc2⟩ := gc
    have hl8 : OpenCDR.IR.field f 16 2 < 256 := by have := gc2.2.2; omega
    refine ⟨pageOfHdr f, OpenCDR.IR.field f 28 4, OpenCDR.IR.field f 32 4, hdr_frame_of f hl h0 h4, ?_, ?_⟩
    · unfold headerFirstOk pageFieldsOk
      refine ⟨?_, gp1, gp2, gp3.imp id (fun h => (ofCode_toNat_ne p.metaMode).mpr h), ?_, gc1, ?_,
        gs.1.1.1, gs.1.1.2, gs.1.2, gs.2, gm, Nat.one_le_iff_ne_zero.mpr gf.1, field4_lt' f 20, gf.2, ?_⟩
      · simp only [Profile.v1, Bool.and_eq_true, decide_eq_true_eq]
        exact ⟨Nat.one_le_iff_ne_zero.mpr gp0, field4_lt' f 32⟩
      · simp only [layoutAdmitted, paramsOfV, beq_iff_eq, Bool.or_eq_true, Bool.and_eq_true]
        exact gl
      · exact (spec_colorFits T _ _).mpr gc2
      · exact hG
    · exact headerRec_eq m (pageOfHdr f) _ _ hl8 (field4_lt' f 8) (lt64_of32 (field4_lt' f 28))
  · rintro ⟨pg, mc, pc, hf, hok, rfl⟩
    obtain ⟨hpv, hpg, hmc, hmeta, hlay, hpf⟩ := hok
    obtain ⟨hcs, hcol, hw1, hw2, hh1, hh2, hmp, hf1, hf2, hfa, hlp⟩ := hpf
    have hcl := (spec_colorFits T _ _).mp hcol
    have hpcv : 1 ≤ pc ∧ pc < 2 ^ 32 := by
      simp only [Profile.v1, Bool.and_eq_true, decide_eq_true_eq] at hpv; exact hpv
    have hwB : pg.width < 2 ^ 32 := Nat.lt_of_le_of_lt hw2 hw
    have hhB : pg.height < 2 ^ 32 := Nat.lt_of_le_of_lt hh2 hh
    have hlB : pg.layout < 256 := by have := hcl.2.2; omega
    have hlB16 : pg.layout < 2 ^ 16 := by omega
    have hcB : pg.colorSpace < 2 ^ 16 := by rcases hcl.1 with h | h <;> omega
    have hloopB : pg.loopCount < 2 ^ 32 := by
      by_cases hc : pg.frameCount = 1
      · simp only [eq_true hc, ↓reduceIte] at hlp; omega
      · simp only [eq_false hc, ↓reduceIte] at hlp; unfold MAX_LOOP at hlp; omega
    have hmcB : mc < 2 ^ 32 := by omega
    have hpcB : pc < 2 ^ 32 := hpcv.2
    have F := hdr_fields pg mc pc hwB hhB hlB16 hcB hf2 hloopB hmcB hpcB
    obtain ⟨F1, F2, F3, F4, F5, F6, F7, F8⟩ := F
    have hlayS : pg.layout = p.layout.toNat ∨ p.alphaTwin = true ∧ pg.layout = p.layout.toNat + 1 := by
      have := hlay
      simp only [layoutAdmitted, paramsOfV, beq_iff_eq, Bool.or_eq_true, Bool.and_eq_true] at this
      exact this
    subst hf
    unfold headerStep
    rw [r8, r12, r16, r18, r20, r24, r28, r32, F1, F2, F3, F4, F5, F6, F7, F8]
    simp only [hfirst, ↓reduceIte, some_bind_eq, need_bind_some_iff, pure_some_eq, Option.some.injEq]
    have bw64 : pg.width < 2 ^ 64 := lt64_of32 hwB
    have bh64 : pg.height < 2 ^ 64 := lt64_of32 hhB
    have bl64 : pg.layout < 2 ^ 64 := Nat.lt_trans hlB (by decide)
    have bc64 : pg.colorSpace < 2 ^ 64 := Nat.lt_of_lt_of_le hcB (by decide)
    have bf64 : pg.frameCount < 2 ^ 64 := lt64_of32 hf2
    have bm64 : mc < 2 ^ 64 := lt64_of32 hmcB
    have bp64 : pc < 2 ^ 64 := lt64_of32 hpcB
    have bmul64 : pg.width * pg.height < 2 ^ 64 := by
      have hA : pg.width ≤ 4294967295 := by omega
      have hB : pg.height ≤ 4294967295 := by omega
      exact Nat.lt_of_le_of_lt (Nat.mul_le_mul hA hB) (by decide)
    refine ⟨by simp, ?_, ?_, ?_, ?_, ?_, ?_, ?_, headerRec_eq m pg mc pc hlB hwB (lt64_of32 hmcB)⟩
    · simp only [Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq, ne_eq, ofNat_eq_iff',
        leW_ofNat_l, u64_zero_toNat, u64_one_toNat, u64_fourteen_toNat, bm64, bp64]
      exact ⟨⟨⟨Nat.one_le_iff_ne_zero.mp hpcv.1, hpg⟩, hmc⟩, hmeta.imp id (fun h => (ofCode_toNat_ne _).mp h)⟩
    · simp only [Bool.or_eq_true, Bool.and_eq_true, decide_eq_true_eq, ofNat_eq_iff', hsucc, bl64]
      exact hlayS
    · simp only [Bool.and_eq_true, decide_eq_true_eq, ofNat_eq_iff', colourFits_iff, toNat_ofNat_lt',
        bc64, bl64]
      exact ⟨hcs, hcl⟩
    · simp only [Bool.and_eq_true, leW_ofNat_r, leW_ofNat_l, u64_one_toNat, bw64, bh64]
      exact ⟨⟨⟨hw1, hw2⟩, hh1⟩, hh2⟩
    · simp only [ofNat_mul_word, leW_ofNat_l, bmul64]
      exact hmp
    · simp only [Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq, ne_eq, ofNat_eq_iff',
        u64_one_toNat, bf64]
      exact ⟨Nat.one_le_iff_ne_zero.mp hf1, hfa⟩
    · exact (loop_guard_iff _ _ hf2 hloopB).mpr hlp

end OpenCDR.IR.Proofs.Sim
