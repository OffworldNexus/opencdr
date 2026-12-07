import OpenCDR.IR.Proofs.Sim.StepHeader
import OpenCDR.IR.Proofs.Sim.Context
import OpenCDR.IR.Proofs.Sim.Bridge

/-!
# The header step at machine level (#87, T1/T2 layer 2, the `Header` row of the plan)

`StepHeader.lean` proves the first header's iff on `headerStep`. This module adds:

* `header_later_core`: a later header (`pagesDone ≠ 0`) repeats the document's layout and carries zero counts
  (`pageFrames q 0 0`). The step returns the state iff the frame is `headerFrame pg 0 0` with `headerLaterOk`.
* `header_window`: `stepMachine` on a window holding a header frame reads the frame's tag and body length from the
  window. The step returns the state iff those are `0x0101` and `28`, the length is `36`, and `headerStep` accepts
  the frame. `headerStep` never reads the tag and length itself, so this iff is where they are checked.
* `header_first_step` and `header_later_step`: the two iffs at machine level, `stepMachine c.L c.p m
  (UInt64.ofNat f.length) f = some m' ↔ …`, one for each kind of header. These are the statements the T1 and T2
  proofs consume.

A refusal returns `none`. Nothing here says the caller's state is left alone on a refusal: the state is written only
on accept, which is the glue's obligation (`glue.c`, the model of `Abi.run`). The iffs give the acceptance set: a state
comes back exactly for the frames the spec accepts, and that state is the one the frame determines.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- A header body is 28 bytes, so a header frame is 36 bytes. -/
theorem hdrBody_length (pg : Page) (mc pc : Nat) : (hdrBody pg mc pc).length = 28 := by
  simp [hdrBody, u16, u32, OpenCDR.IR.Proofs.le_length]

/-- A header frame has length 36, tag `0x0101` and body length 28: the bytes the window reads. Rules out a header
built with another frame size, which the window would read as another frame. -/
theorem headerFrame_facts (pg : Page) (mc pc : Nat) :
    (headerFrame pg mc pc).length = 36 ∧ OpenCDR.IR.field (headerFrame pg mc pc) 0 4 = 257 ∧
      OpenCDR.IR.field (headerFrame pg mc pc) 4 4 = 28 := by
  have hbl : (hdrBody pg mc pc).length < 2 ^ 32 := by rw [hdrBody_length]; decide
  refine ⟨?_, ?_, ?_⟩
  · rw [headerFrame_eq, length_frame, hdrBody_length]
  · rw [headerFrame_eq]; exact field_frame_tag _ _ (by decide)
  · rw [headerFrame_eq]; exact (field_frame_len _ _ hbl).trans (hdrBody_length pg mc pc)

/-- A `u32At` read of a window at offset `i`, when the frame holds the four bytes (`u32At_eq`). -/
theorem u32At_field (f : List UInt8) (i : UInt64) (hi : i.toNat + 4 ≤ 4096) (hl : i.toNat + 4 ≤ f.length) :
    u32At f i = some (UInt64.ofNat (OpenCDR.IR.field f i.toNat 4)) := by
  rw [u32At_eq f i hi]
  simp only [hl, ↓reduceIte]

/-- A header step is taken only with the header's tag and body length. Rules out a step that accepts another tag or
another body length: `headerStep` is given them, and the window supplies them (`header_window`). -/
theorem headerStep_guard {m m' : Machine} {p : VParams} {t bl : UInt64} {f : List UInt8}
    (h : headerStep m p t bl f = some m') : t = tagHeader ∧ bl = 28 := by
  unfold headerStep at h
  simp only [need_bind_some_iff, Bool.and_eq_true, decide_eq_true_eq] at h
  exact h.1

/-! ## The later header -/

/-- The verifier's later-header record, over a page's values: the page count and the layout are the document's (kept
from the first header), and the band sizes are the page's. Rules out a later page that rewrites the document's count
or layout. -/
theorem headerRecLater_eq (m : Machine) (pg : Page) (mc pc : Nat) (hlay : pg.layout < 256) (hw : pg.width < 2 ^ 32)
    (hmc : mc < 2 ^ 64) :
    ({ phase := if decide (UInt64.ofNat mc = 0) = true then phaseStart else phaseMeta
       pagesDone := m.pagesDone + 1
       pageCount := m.pageCount
       framesDone := 0
       frameCount := UInt64.ofNat pg.frameCount
       height := UInt64.ofNat pg.height
       rowsLeft := 0
       rowBytes := UInt64.ofNat pg.width * pixelBytes (UInt64.ofNat pg.layout)
       bandRows := if decide (bandBytes / (UInt64.ofNat pg.width * pixelBytes (UInt64.ofNat pg.layout)) = 0) = true
         then 1 else bandBytes / (UInt64.ofNat pg.width * pixelBytes (UInt64.ofNat pg.layout))
       layout := m.layout
       metaCount := UInt64.ofNat mc
       metaDone := 0
       lastMeta := 0 } : Machine) = headerState m pg mc pc false := by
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
  simp only [hrb, headerState, ↓reduceIte, Bool.false_eq_true, decide_eq_true_eq, ofNat_eq_iff' mc 0 hmc,
    u64_zero_toNat]
  rw [band_word, hrbN]

/-- **A later header is accepted exactly for the spec's later header.** On a machine past the first page, the step
returns the state the plan names iff the frame is `headerFrame pg 0 0` (both counts zero: the document's `meta_count`
and `page_count` are written only in the first header) for a page repeating the document's layout and satisfying
`pageFieldsOk`. Rules out a later page whose layout differs from the document's (one layout per document) and a later
header that declares a count. -/
theorem header_later_core (c : StepCtx) (m : Machine) (f : List UInt8) (fw : FrameWords f) (hp : m.pagesDone ≠ 0)
    (m' : Machine) :
    headerStep m c.p tagHeader 28 f = some m' ↔
      ∃ pg, f = headerFrame pg 0 0 ∧ headerLaterOk c.T (paramsOfV c.p) m.layout.toNat pg ∧
        m' = headerState m pg 0 0 false := by
  obtain ⟨T, -, p, bnd⟩ := c
  obtain ⟨hl, h0, h4⟩ := fw
  have hw := bnd.width
  have hh := bnd.height
  have hfirst : decide (m.pagesDone = 0) = false := by simp [hp]
  obtain ⟨r8, r12, r16, r18, r20, r24, r28, r32⟩ := hdr_reads f hl
  constructor
  · intro h
    unfold headerStep at h
    rw [r8, r12, r16, r18, r20, r24, r28, r32] at h
    simp only [hfirst, Bool.false_eq_true, ↓reduceIte, some_bind_eq, need_bind_some_iff, pure_some_eq,
      Option.some.injEq] at h
    obtain ⟨-, gp, gc, gs, gm, gf, gfl, rfl⟩ := h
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
      b8, b12, b16, b18, b20, b28, b32, bmul] at gp gc gs gm gf
    have hG := (loop_guard_iff _ _ (field4_lt' f 20) (field4_lt' f 24)).mp gfl
    obtain ⟨⟨gp0, gp1⟩, gp2⟩ := gp
    obtain ⟨gc1, gc2⟩ := gc
    have hl8 : OpenCDR.IR.field f 16 2 < 256 := by have := gc2.2.2; omega
    have hfr := hdr_frame_of f hl h0 h4
    rw [gp1, gp0] at hfr
    refine ⟨pageOfHdr f, hfr, ?_, ?_⟩
    · unfold headerLaterOk pageFieldsOk
      exact ⟨gp2, gc1, (spec_colorFits T _ _).mpr gc2, gs.1.1.1, gs.1.1.2, gs.1.2, gs.2, gm,
        Nat.one_le_iff_ne_zero.mpr gf.1, field4_lt' f 20, gf.2, hG⟩
    · rw [gp1]
      exact headerRecLater_eq m (pageOfHdr f) 0 0 hl8 (field4_lt' f 8) (by decide)
  · rintro ⟨pg, hf, hok, rfl⟩
    obtain ⟨hlayP, hpf⟩ := hok
    obtain ⟨hcs, hcol, hw1, hw2, hh1, hh2, hmp, hf1, hf2, hfa, hlp⟩ := hpf
    have hcl := (spec_colorFits T _ _).mp hcol
    have hwB : pg.width < 2 ^ 32 := Nat.lt_of_le_of_lt hw2 hw
    have hhB : pg.height < 2 ^ 32 := Nat.lt_of_le_of_lt hh2 hh
    have hlB : pg.layout < 256 := by have := hcl.2.2; omega
    have hlB16 : pg.layout < 2 ^ 16 := by omega
    have hcB : pg.colorSpace < 2 ^ 16 := by rcases hcl.1 with h | h <;> omega
    have hloopB : pg.loopCount < 2 ^ 32 := by
      by_cases hc : pg.frameCount = 1
      · simp only [eq_true hc, ↓reduceIte] at hlp; omega
      · simp only [eq_false hc, ↓reduceIte] at hlp; unfold MAX_LOOP at hlp; omega
    have F := hdr_fields pg 0 0 hwB hhB hlB16 hcB hf2 hloopB (by decide) (by decide)
    obtain ⟨F1, F2, F3, F4, F5, F6, F7, F8⟩ := F
    have bw64 : pg.width < 2 ^ 64 := lt64_of32 hwB
    have bh64 : pg.height < 2 ^ 64 := lt64_of32 hhB
    have bl64 : pg.layout < 2 ^ 64 := Nat.lt_trans hlB (by decide)
    have bc64 : pg.colorSpace < 2 ^ 64 := Nat.lt_of_lt_of_le hcB (by decide)
    have bf64 : pg.frameCount < 2 ^ 64 := lt64_of32 hf2
    have bmul64 : pg.width * pg.height < 2 ^ 64 := by
      have hA : pg.width ≤ 4294967295 := by omega
      have hB : pg.height ≤ 4294967295 := by omega
      exact Nat.lt_of_le_of_lt (Nat.mul_le_mul hA hB) (by decide)
    subst hf
    unfold headerStep
    rw [r8, r12, r16, r18, r20, r24, r28, r32, F1, F2, F3, F4, F5, F6, F7, F8]
    simp only [hfirst, Bool.false_eq_true, ↓reduceIte, some_bind_eq, need_bind_some_iff, pure_some_eq,
      Option.some.injEq]
    refine ⟨by simp, ?_, ?_, ?_, ?_, ?_, ?_, headerRecLater_eq m pg 0 0 hlB hwB (by decide)⟩
    · have bz0 : (0 : Nat) < 2 ^ 64 := by decide
      simp only [Bool.and_eq_true, decide_eq_true_eq, ofNat_eq_iff' 0 0 bz0, u64_zero_toNat, hlayP]
      exact ⟨⟨trivial, trivial⟩, (ofNat_eq_iff' m.layout.toNat m.layout m.layout.toNat_lt).mpr rfl⟩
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

/-! ## The header step at machine level -/

/-- **The window of a header frame.** On a machine in phase `Header` and a window within `CONTROL_WINDOW` bytes,
`stepMachine` returns the state iff the frame's own tag is `0x0101`, its body length `28`, its length `36`, and
`headerStep` accepts it with those words. Rules out a header step that trusts tag or length bytes it never read: the
tag and body length come from the window, the length from the step's length argument. -/
theorem header_window (c : StepCtx) (m : Machine) (f : List UInt8) (hi : HeaderIn m f) (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' ↔
      ((f.length = 36 ∧ OpenCDR.IR.field f 0 4 = 257 ∧ OpenCDR.IR.field f 4 4 = 28) ∧
        headerStep m c.p tagHeader 28 f = some m') := by
  obtain ⟨hm, hf⟩ := hi
  have hR : decide (m.phase = phaseRows) = false := by rw [hm]; decide
  have hB : decide (m.phase = phaseBegin) = false := by rw [hm]; decide
  have hH : decide (m.phase = phaseHeader) = true := by rw [hm]; decide
  unfold stepMachine
  simp only [hR, hB, hH, takeExact_frame f hf, Bool.false_eq_true, ↓reduceIte, some_bind_eq]
  constructor
  · intro h
    cases h0 : u32At f 0 with
    | none => simp [h0] at h
    | some t =>
      cases h4 : u32At f 4 with
      | none => simp [h0, h4] at h
      | some bl =>
        simp only [h0, h4, some_bind_eq, need_bind_some_iff] at h
        obtain ⟨hlen, hs⟩ := h
        obtain ⟨rfl, rfl⟩ := headerStep_guard hs
        have hfl : f.length < 2 ^ 64 := Nat.lt_of_le_of_lt hf (show CONTROL_WINDOW < 2 ^ 64 by decide)
        have hlen' := decide_eq_true_eq.mp hlen
        have e := congrArg UInt64.toNat hlen'
        rw [toNat_ofNat_lt' _ hfl] at e
        have e36 : ((28 : UInt64) + 8).toNat = 36 := rfl
        have hv0 : OpenCDR.IR.field f 0 4 = 257 := by
          have := u32At_val f 0 tagHeader (by decide) h0
          rw [u64_zero_toNat] at this
          have e0 : tagHeader.toNat = 257 := rfl
          omega
        have hv4 : OpenCDR.IR.field f 4 4 = 28 := by
          have := u32At_val f 4 28 (by decide) h4
          rw [u64_four_toNat] at this
          have e28 : (28 : UInt64).toNat = 28 := rfl
          omega
        exact ⟨⟨by omega, hv0, hv4⟩, hs⟩
  · rintro ⟨⟨hl36, h0, h4⟩, hs⟩
    have hA : (0 : UInt64).toNat + 4 ≤ f.length := by rw [u64_zero_toNat]; omega
    have hB4 : (4 : UInt64).toNat + 4 ≤ f.length := by rw [u64_four_toNat]; omega
    rw [u32At_field f 0 (by decide) hA, u32At_field f 4 (by decide) hB4]
    simp only [u64_zero_toNat, u64_four_toNat, h0, h4, some_bind_eq, need_bind_some_iff]
    refine ⟨?_, ?_⟩
    · rw [decide_eq_true_eq, hl36]; decide
    · have e1 : (UInt64.ofNat 257 : UInt64) = tagHeader := by decide
      have e2 : (UInt64.ofNat 28 : UInt64) = 28 := by decide
      rw [e1, e2]
      exact hs

/-- **The first header's machine step.** On a machine in phase `Header` with no page yet, `stepMachine` returns the
state the plan names iff the window holds `headerFrame pg mc pc` for a page satisfying `headerFirstOk`. Rules out a
first header the spec does not accept, and a step that writes a state the header does not give. -/
theorem header_first_step (c : StepCtx) (m : Machine) (f : List UInt8) (hi : HeaderIn m f) (hp : m.pagesDone = 0)
    (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' ↔
      ∃ pg mc pc, f = headerFrame pg mc pc ∧ headerFirstOk c.T (paramsOfV c.p) pg mc pc ∧
        m' = headerState m pg mc pc true := by
  rw [header_window c m f hi m']
  constructor
  · rintro ⟨⟨hl, h0, h4⟩, hs⟩
    exact (header_first_core c m f ⟨hl, h0, h4⟩ hp m').mp hs
  · intro hex
    obtain ⟨pg, mc, pc, hfr, hok, hm'⟩ := hex
    have fw : FrameWords f := by
      rw [hfr]
      exact ⟨(headerFrame_facts pg mc pc).1, (headerFrame_facts pg mc pc).2.1, (headerFrame_facts pg mc pc).2.2⟩
    exact ⟨⟨fw.len, fw.tag, fw.blen⟩, (header_first_core c m f fw hp m').mpr ⟨pg, mc, pc, hfr, hok, hm'⟩⟩

/-- **The later header's machine step.** On a machine in phase `Header` past the first page, `stepMachine` returns the
state the plan names iff the window holds `headerFrame pg 0 0` for a page satisfying `headerLaterOk`. Rules out a later
header that declares a count, and a later page with another layout than the document's. -/
theorem header_later_step (c : StepCtx) (m : Machine) (f : List UInt8) (hi : HeaderIn m f) (hp : m.pagesDone ≠ 0)
    (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' ↔
      ∃ pg, f = headerFrame pg 0 0 ∧ headerLaterOk c.T (paramsOfV c.p) m.layout.toNat pg ∧
        m' = headerState m pg 0 0 false := by
  rw [header_window c m f hi m']
  constructor
  · rintro ⟨⟨hl, h0, h4⟩, hs⟩
    exact (header_later_core c m f ⟨hl, h0, h4⟩ hp m').mp hs
  · intro hex
    obtain ⟨pg, hfr, hok, hm'⟩ := hex
    have fw : FrameWords f := by
      rw [hfr]
      exact ⟨(headerFrame_facts pg 0 0).1, (headerFrame_facts pg 0 0).2.1, (headerFrame_facts pg 0 0).2.2⟩
    exact ⟨⟨fw.len, fw.tag, fw.blen⟩, (header_later_core c m f fw hp m').mpr ⟨pg, hfr, hok, hm'⟩⟩

end OpenCDR.IR.Proofs.Sim
