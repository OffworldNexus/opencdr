import OpenCDR.IR.Proofs.Sim.StepRows

/-!
# The pictures of one page (#87, T1/T2 layer 3)

A page's pictures are, each, a `FrameStart` frame and its `Rows` bands. This module proves:

* `anim_one`: from phase `FrameStart`, the run accepts iff the stream starts with `animFrames a` for an `a` that
  `animFrameOk` accepts, and accepts the rest from `nextFrame m`;
* `anims_iff`: with `n + 1` pictures still to come, the run accepts iff the stream starts with `n + 1` such pictures
  and accepts the rest from the page's end (`pageEnd m`).

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- The machine at the end of a page's pictures: every picture counted, and the next page's header or `End`. -/
def pageEnd (m : Machine) : Machine :=
  { m with framesDone := m.frameCount, rowsLeft := 0,
           phase := if m.pagesDone.toNat < m.pageCount.toNat then phaseHeader else phaseEnd }

/-- The machine after one picture (`afterFrame` once its last band is in). -/
def nextFrame (m : Machine) : Machine :=
  afterFrame { m with phase := phaseRows, framesDone := m.framesDone + 1, rowsLeft := 0 }

/-- A machine in phase `FrameStart` of a page of width `w`, height `h` and layout `l`, with a picture still to come
(the plan's `I_3`). Rules out a picture lemma assumed of a machine whose band sizes are not the page's. -/
structure AnimIn (m : Machine) (w h : Nat) (l : Layout) : Prop where
  phase : m.phase = phaseStart
  fits : Fits m
  height : m.height.toNat = h
  pos : 1 ≤ h
  rowB : m.rowBytes.toNat = OpenCDR.IR.rowBytes w l
  bandR : m.bandRows.toNat = OpenCDR.IR.bandRows w l
  bandFit : OpenCDR.IR.bandRows w l * OpenCDR.IR.rowBytes w l ≤ BAND_BYTES
  todo : m.framesDone.toNat < m.frameCount.toNat

/-- `animFrameOk` as a proposition. -/
theorem animFrameOk_iff (still : Bool) (w h : Nat) (l : Layout) (a : AnimFrame) :
    animFrameOk still w h l a = true ↔
      (if still = true then a.delayMs = 0 else a.delayMs ≤ MAX_DELAY_MS) ∧
        a.bands.map List.length = bandLengths w h l := by
  unfold animFrameOk
  cases still <;> simp

/-- The `FrameStart` frame of a delay below `2³²`: admitted, within the control window. -/
theorem start_admitted (d : Nat) :
    hostAdmits (frame 0x0103 (u32 d)) = true ∧ (frame 0x0103 (u32 d)).length ≤ CONTROL_WINDOW := by
  have hl : (frame 0x0103 (u32 d)).length = 12 := by
    rw [length_frame]; simp [OpenCDR.IR.Proofs.u32_length]
  exact ⟨admitted_of_window _ (by omega) (by rw [hl]; decide), by rw [hl]; decide⟩

/-- **One picture.** From phase `FrameStart` with a picture still to come, the run accepts iff the stream starts with
the frames of a picture `a` (its `FrameStart`, then its bands) that `animFrameOk` accepts, and the run accepts the
rest from `nextFrame m`. Rules out a picture with a bad delay or bands, and one past the page's frame count. -/
theorem anim_one (c : StepCtx) (w h : Nat) (l : Layout) (m : Machine) (fs : List Frame) (hm : AnimIn m w h l) :
    accM c.L c.p m fs ↔ ∃ (a : AnimFrame) (rest : List Frame), fs = animFrames a ++ rest ∧
      animFrameOk (m.frameCount.toNat == 1) w h l a = true ∧ accM c.L c.p (nextFrame m) rest := by
  have hr : m.phase ≠ phaseRows := by rw [hm.phase]; decide
  let m1 : Machine := { m with phase := phaseRows, framesDone := m.framesDone + 1, rowsLeft := m.height }
  have hfd : (m.framesDone + 1).toNat = m.framesDone.toNat + 1 :=
    toNat_add_small _ _ (by have := hm.fits.frameCount; have := hm.todo; simp; omega)
  have hfd1 : (m.framesDone + 1).toNat < 2 ^ 32 := by
    rw [hfd]; have := hm.fits.frameCount; have := hm.todo; omega
  have hf1 : Fits m1 := ⟨hm.fits.1, hm.fits.2, hfd1, hm.fits.4, hm.fits.5, hm.fits.5, hm.fits.7, hm.fits.8,
    hm.fits.9, hm.fits.10, hm.fits.11, hm.fits.12⟩
  have hbr : 1 ≤ bandRows w l := by unfold bandRows; omega
  have hr1 : RowsIn m1 := ⟨rfl, hf1, by show 1 ≤ m.height.toNat; rw [hm.height]; exact hm.pos,
    by show 1 ≤ m.bandRows.toNat; rw [hm.bandR]; exact hbr⟩
  have hfit1 : m1.bandRows.toNat * m1.rowBytes.toNat ≤ BAND_BYTES := by
    show m.bandRows.toNat * m.rowBytes.toNat ≤ _; rw [hm.bandR, hm.rowB]; exact hm.bandFit
  have hbands := fun fs' => bands_iff c h m1 fs' hr1 hfit1 (Nat.le_of_eq hm.height)
  have hlen : bandsFrom m1.bandRows.toNat m1.rowBytes.toNat h m1.rowsLeft.toNat = bandLengths w h l := by
    show bandsFrom m.bandRows.toNat m.rowBytes.toNat h m.height.toNat = _
    rw [hm.bandR, hm.rowB, hm.height, bandLengths_eq]
  have hafter : afterFrame { m1 with rowsLeft := 0 } = nextFrame m := rfl
  have hmd : MAX_DELAY_MS = 655350 := rfl
  cases fs with
  | nil =>
    simp only [accM, hm.phase]
    constructor
    · intro h; exact absurd h (by decide)
    · rintro ⟨a, rest, he, -⟩; simp [animFrames] at he
  | cons f fs =>
    rw [accM_cons]
    constructor
    · rintro ⟨ha, m', hs, hacc⟩
      obtain ⟨hl, hs⟩ := (ctrl_step c m f hr ha m').mp hs
      obtain ⟨d, hd, rfl, hcond, -, rfl⟩ := (start_step c m f hm.phase hl m').mp hs
      rw [unpack_pack _ hf1, hbands, hlen, hafter] at hacc
      obtain ⟨bs, rest, rfl, hbl, hacc⟩ := hacc
      refine ⟨⟨d, bs⟩, rest, rfl, ?_, hacc⟩
      rw [animFrameOk_iff]
      refine ⟨?_, hbl⟩
      rcases hcond with ⟨h1, h0⟩ | ⟨h1, hle⟩
      · simp [h1, h0]
      · simp [h1, hmd, hle]
    · rintro ⟨a, rest, he, hok, hacc⟩
      rw [animFrameOk_iff] at hok
      obtain ⟨hdel, hbl⟩ := hok
      simp only [animFrames, TAG_FRAMESTART, List.cons_append, List.cons.injEq] at he
      obtain ⟨rfl, rfl⟩ := he
      have hd : a.delayMs < 4294967296 := by
        split at hdel <;> omega
      obtain ⟨had, hwin⟩ := start_admitted a.delayMs
      refine ⟨had, m1, ?_, ?_⟩
      · rw [ctrl_step c m _ hr had]
        refine ⟨hwin, (start_step c m _ hm.phase hwin m1).mpr ⟨a.delayMs, hd, rfl, ?_, hm.todo, rfl⟩⟩
        by_cases h1 : m.frameCount.toNat = 1
        · simp only [h1, beq_self_eq_true, ↓reduceIte] at hdel
          exact Or.inl ⟨h1, hdel⟩
        · simp only [show (m.frameCount.toNat == 1) = false by simp [h1], Bool.false_eq_true, ↓reduceIte]
            at hdel
          exact Or.inr ⟨h1, by omega⟩
      · rw [unpack_pack _ hf1, hbands, hlen, hafter]
        exact ⟨a.bands, rest, rfl, hbl, hacc⟩

/-- After a picture that is not the page's last, the next picture starts. -/
theorem nextFrame_more (m : Machine) (hf : Fits m) (h : m.framesDone.toNat + 1 < m.frameCount.toNat) :
    nextFrame m = { m with phase := phaseStart, framesDone := m.framesDone + 1, rowsLeft := 0 } := by
  have hfd : (m.framesDone + 1).toNat = m.framesDone.toNat + 1 :=
    toNat_add_small _ _ (by have := hf.frameCount; simp; omega)
  have hl : ltW (m.framesDone + 1) m.frameCount = true := (ltW_iff _ _).mpr (by rw [hfd]; exact h)
  simp [nextFrame, afterFrame, hl]

/-- After the page's last picture, the page ends. -/
theorem nextFrame_last (m : Machine) (hf : Fits m) (h : m.framesDone.toNat + 1 = m.frameCount.toNat) :
    nextFrame m = pageEnd m := by
  have hfd : (m.framesDone + 1).toNat = m.framesDone.toNat + 1 :=
    toNat_add_small _ _ (by have := hf.frameCount; simp; omega)
  have hl : ltW (m.framesDone + 1) m.frameCount = false := by
    cases e : ltW (m.framesDone + 1) m.frameCount
    · rfl
    · have := (ltW_iff _ _).mp e; omega
  have he : m.framesDone + 1 = m.frameCount := UInt64.toNat_inj.mp (by rw [hfd, h])
  unfold nextFrame afterFrame pageEnd
  simp only [hl, Bool.false_eq_true, ↓reduceIte]
  rw [he]
  by_cases hp : m.pagesDone.toNat < m.pageCount.toNat
  · simp [(ltW_iff _ _).mpr hp, hp]
  · have hq : ltW m.pagesDone m.pageCount = false := by
      cases e : ltW m.pagesDone m.pageCount
      · rfl
      · exact absurd ((ltW_iff _ _).mp e) hp
    simp [hq, hp]

/-- **The pictures of a page.** From phase `FrameStart` with `n + 1` pictures still to come, the run accepts iff the
stream starts with `n + 1` pictures that `animFrameOk` accepts and the run accepts the rest from the page's end.
Rules out a page with fewer or more pictures than its frame count. -/
theorem anims_iff (c : StepCtx) (w h : Nat) (l : Layout) (n : Nat) :
    ∀ (m : Machine) (fs : List Frame), AnimIn m w h l → m.frameCount.toNat - m.framesDone.toNat = n + 1 →
      (accM c.L c.p m fs ↔ ∃ (as : List AnimFrame) (rest : List Frame), fs = (as.map animFrames).flatten ++ rest ∧
        as.length = n + 1 ∧ (∀ a ∈ as, animFrameOk (m.frameCount.toNat == 1) w h l a = true) ∧
        accM c.L c.p (pageEnd m) rest) := by
  induction n with
  | zero =>
    intro m fs hm hn
    rw [anim_one c w h l m fs hm, nextFrame_last m hm.fits (by omega)]
    constructor
    · rintro ⟨a, rest, rfl, hok, hacc⟩
      exact ⟨[a], rest, by simp, rfl, by simp [hok], hacc⟩
    · rintro ⟨as, rest, rfl, hl, hok, hacc⟩
      match as, hl with
      | [a], _ => exact ⟨a, rest, by simp, hok a (by simp), hacc⟩
  | succ n ih =>
    intro m fs hm hn
    let m2 : Machine := { m with phase := phaseStart, framesDone := m.framesDone + 1, rowsLeft := 0 }
    have hfd : (m.framesDone + 1).toNat = m.framesDone.toNat + 1 :=
      toNat_add_small _ _ (by have := hm.fits.frameCount; simp; omega)
    have hfd2 : (m.framesDone + 1).toNat < 2 ^ 32 := by rw [hfd]; have := hm.fits.frameCount; omega
    have z : (0 : UInt64).toNat < 2 ^ 32 := by decide
    have hf2 : Fits m2 := ⟨hm.fits.1, hm.fits.2, hfd2, hm.fits.4, hm.fits.5, z, hm.fits.7, hm.fits.8, hm.fits.9,
      hm.fits.10, hm.fits.11, hm.fits.12⟩
    have hm2 : AnimIn m2 w h l := ⟨rfl, hf2, hm.height, hm.pos, hm.rowB, hm.bandR, hm.bandFit,
      by show (m.framesDone + 1).toNat < m.frameCount.toNat; rw [hfd]; omega⟩
    have hih := fun fs' => ih m2 fs' hm2 (by show m.frameCount.toNat - (m.framesDone + 1).toNat = _; rw [hfd]; omega)
    have hend : pageEnd m2 = pageEnd m := rfl
    rw [anim_one c w h l m fs hm, nextFrame_more m hm.fits (by omega)]
    constructor
    · rintro ⟨a, rest, rfl, hok, hacc⟩
      rw [hih, hend] at hacc
      obtain ⟨as, rest', rfl, hl, hoks, hacc⟩ := hacc
      refine ⟨a :: as, rest', by simp, by simp [hl], ?_, hacc⟩
      intro x hx
      simp only [List.mem_cons] at hx
      rcases hx with rfl | hx
      · exact hok
      · exact hoks x hx
    · rintro ⟨as, rest, rfl, hl, hok, hacc⟩
      cases as with
      | nil => simp at hl
      | cons a as =>
        refine ⟨a, (as.map animFrames).flatten ++ rest, by simp, hok a (by simp), ?_⟩
        rw [hih, hend]
        exact ⟨as, rest, rfl, by simpa using hl, fun x hx => hok x (by simp [hx]), hacc⟩

end OpenCDR.IR.Proofs.Sim
