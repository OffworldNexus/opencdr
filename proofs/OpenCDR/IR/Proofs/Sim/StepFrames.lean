import OpenCDR.IR.Verifier.Machine
import OpenCDR.IR.Proofs.Sim.Context
import OpenCDR.IR.Proofs.Sim.Bridge

/-!
# One frame, one step: the single-frame iffs of the phase machine (#87, T1/T2 layer 2)

`Machine.stepMachine` judges one frame per step. For the frames that carry no variable payload (`Begin`,
`FrameStart`, `End`) this module proves the iff the proof of T1 and T2 needs: on a window that holds the
frame, the step returns the next machine state exactly when the spec's condition holds for the frame, and
the state is the one the plan names. A refusal returns `none`. Nothing in this module says the caller's state is left alone on a refusal: the
state is written only on accept, which is the glue's obligation (`glue.c`, the model of `Abi.run`). What each iff
gives is the acceptance set: a state comes back exactly for the frames the spec accepts, and that state is the one
the frame determines.

* `begin_step`: `Begin` accepts `beginFrame` (16 bytes) and nothing else.
* `start_step`: `FrameStart` accepts `frame 0x0103 (u32 d)` with the delay rule of `animFrameOk`.
* `end_step`: `End` accepts `endFrame` once every declared page is present.

`Header` (the variable page checks) and `Meta`/`Rows` are later slices.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-! ## Frames as the verifier reads them -/

theorem length_frame (t : Nat) (b : List UInt8) : (frame t b).length = 8 + b.length := by
  simp [frame, OpenCDR.IR.Proofs.u32_length]; omega

/-- The tag of a frame is its first four bytes. Rules out a tag read from the body. -/
theorem field_frame_tag (t : Nat) (b : List UInt8) (ht : t < 4294967296) :
    OpenCDR.IR.field (frame t b) 0 4 = t := by
  unfold frame
  rw [OpenCDR.IR.Proofs.field_left (xs := u32 t ++ u32 b.length) (ys := b) (off := 0) (w := 4)
      (by simp [OpenCDR.IR.Proofs.u32_length]),
    OpenCDR.IR.Proofs.field_left (xs := u32 t) (ys := u32 b.length) (off := 0) (w := 4)
      (by simp [OpenCDR.IR.Proofs.u32_length])]
  unfold u32
  rw [OpenCDR.IR.Proofs.field_le]
  exact Nat.mod_eq_of_lt ht

/-- The body length of a frame is its second four bytes. Rules out a length read from the wrong word. -/
theorem field_frame_len (t : Nat) (b : List UInt8) (hb : b.length < 4294967296) :
    OpenCDR.IR.field (frame t b) 4 4 = b.length := by
  unfold frame
  rw [OpenCDR.IR.Proofs.field_left (xs := u32 t ++ u32 b.length) (ys := b) (off := 4) (w := 4)
      (by simp [OpenCDR.IR.Proofs.u32_length]),
    OpenCDR.IR.Proofs.field_skip (xs := u32 t) (ys := u32 b.length) (off := 4) (w := 4)
      (by simp [OpenCDR.IR.Proofs.u32_length])]
  simp only [OpenCDR.IR.Proofs.u32_length, Nat.sub_self]
  unfold u32
  rw [OpenCDR.IR.Proofs.field_le]
  exact Nat.mod_eq_of_lt hb

/-- The body of a frame starts at offset 8. Rules out a body field read at the header's offsets. -/
theorem field_frame_body (t : Nat) (b : List UInt8) (k w : Nat) :
    OpenCDR.IR.field (frame t b) (8 + k) w = OpenCDR.IR.field b k w := by
  unfold frame
  rw [OpenCDR.IR.Proofs.field_skip (xs := u32 t ++ u32 b.length) (ys := b) (off := 8 + k) (w := w)
      (by simp [OpenCDR.IR.Proofs.u32_length])]
  simp only [List.length_append, OpenCDR.IR.Proofs.u32_length, Nat.add_sub_cancel_left]

/-- The window reads of a frame: its tag at 0, its length at 4 (the `u32At` of `Words`). -/
theorem u32At_frame_tag (t : Nat) (b : List UInt8) (ht : t < 4294967296) :
    u32At (frame t b) 0 = some (UInt64.ofNat t) := by
  have hlen : (0 : UInt64).toNat + 4 ≤ (frame t b).length := by
    rw [length_frame]; show 0 + 4 ≤ 8 + b.length; omega
  rw [u32At_eq (frame t b) 0 (by decide)]
  simp only [hlen, ↓reduceIte]
  show some (UInt64.ofNat (OpenCDR.IR.field (frame t b) 0 4)) = _
  rw [field_frame_tag t b ht]

theorem u32At_frame_len (t : Nat) (b : List UInt8) (hb : b.length < 4294967296) :
    u32At (frame t b) 4 = some (UInt64.ofNat b.length) := by
  have hlen : (4 : UInt64).toNat + 4 ≤ (frame t b).length := by
    rw [length_frame]; show 4 + 4 ≤ 8 + b.length; omega
  rw [u32At_eq (frame t b) 4 (by decide)]
  simp only [hlen, ↓reduceIte]
  show some (UInt64.ofNat (OpenCDR.IR.field (frame t b) 4 4)) = _
  rw [field_frame_len t b hb]

/-- The first body word of a frame (`u32At` at 8). -/
theorem u32At_frame_body (t : Nat) (b : List UInt8) (hb : 4 ≤ b.length) :
    u32At (frame t b) 8 = some (UInt64.ofNat (OpenCDR.IR.field b 0 4)) := by
  have hlen : (8 : UInt64).toNat + 4 ≤ (frame t b).length := by
    rw [length_frame]; show 8 + 4 ≤ 8 + b.length; omega
  rw [u32At_eq (frame t b) 8 (by decide)]
  simp only [hlen, ↓reduceIte]
  show some (UInt64.ofNat (OpenCDR.IR.field (frame t b) (8 + 0) 4)) = _
  rw [field_frame_body]

/-- `Begin`'s frame is the verifier's own literal (`Machine.beginFrame`). Rules out a literal that differs from
the spec's `Begin` bytes: T1 and T2 both read `Begin` through this equality. -/
theorem verifier_beginFrame : Verifier.beginFrame = OpenCDR.IR.beginFrame := by decide

/-- A `u32At` read of a window returns the field it names, and only that (the read is in the window). Rules out
a tag or length word read from another offset: the step's conditions are on exactly these values. -/
theorem u32At_val (f : List UInt8) (i t : UInt64) (hi : i.toNat + 4 ≤ CONTROL_WINDOW)
    (h : u32At f i = some t) : t.toNat = OpenCDR.IR.field f i.toNat 4 := by
  rw [u32At_eq f i (by unfold CONTROL_WINDOW at hi; omega)] at h
  by_cases hc : i.toNat + 4 ≤ f.length
  · simp only [hc, ↓reduceIte, Option.some.injEq] at h
    have hb : OpenCDR.IR.field f i.toNat 4 < 2 ^ 64 :=
      Nat.lt_of_lt_of_le (field_lt f i.toNat 4) (by decide)
    rw [← h, UInt64.toNat_ofNat', Nat.mod_eq_of_lt hb]
  · simp only [hc, ↓reduceIte] at h
    exact absurd h (by simp)

/-- A frame whose body length field is its real length is its tag and its remaining body. Rules out a frame
whose declared length disagrees with its bytes: `frame_split` is the reconstruction the `End` step needs. -/
theorem frame_split (f : List UInt8) (h8 : 8 ≤ f.length) (hlen : (f.drop 8).length = OpenCDR.IR.field f 4 4) :
    f = frame (OpenCDR.IR.field f 0 4) (f.drop 8) := by
  have s0 : (f.drop 0).take 4 ++ f.drop 4 = f := by
    have : (f.drop 0).take 4 ++ f.drop (0 + 4) = f.drop 0 := by
      rw [← List.drop_drop]; exact List.take_append_drop _ _
    simp only [Nat.zero_add, List.drop_zero] at this
    exact this
  have s4 : (f.drop 4).take 4 ++ f.drop 8 = f.drop 4 := by
    have : (f.drop 4).take 4 ++ f.drop (4 + 4) = f.drop 4 := by
      rw [← List.drop_drop]; exact List.take_append_drop _ _
    exact this
  unfold frame
  rw [hlen]
  unfold u32
  rw [le_field f 0 4 (by omega), le_field f 4 4 (by omega), List.append_assoc, s4, s0]

/-! ## `Begin` -/

theorem takeExact_frame (f : List UInt8) (hf : f.length ≤ CONTROL_WINDOW) :
    takeExact f (UInt64.ofNat f.length) = some f := by
  have hl : (UInt64.ofNat f.length).toNat = f.length := by
    rw [UInt64.toNat_ofNat']
    unfold CONTROL_WINDOW at hf
    exact Nat.mod_eq_of_lt (by omega)
  rw [takeExact_eq, hl]
  simp

/-- **`Begin` accepts exactly the `Begin` frame.** On a machine in phase `Begin` and a window holding the
frame, the step returns the header-phase state iff the frame is the spec's `beginFrame` (16 bytes). Rules out
a `Begin` that accepts a prefix, an extension or another magic or version. -/
theorem begin_step (c : StepCtx) (m : Machine) (f : List UInt8) (hm : m.phase = phaseBegin)
    (hf : f.length ≤ CONTROL_WINDOW) (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' ↔
      (f = OpenCDR.IR.beginFrame ∧ m' = { m with phase := phaseHeader }) := by
  obtain ⟨-, L, p, -⟩ := c
  have hr : decide (m.phase = phaseRows) = false := by
    rw [hm]; decide
  have hb : decide (m.phase = phaseBegin) = true := by
    rw [hm]; decide
  unfold stepMachine
  simp only [hr, hb, takeExact_frame f hf, beginStep, Bool.false_eq_true, ↓reduceIte]
  constructor
  · intro h
    cases h0 : u32At f 0 with
    | none => simp [h0] at h
    | some t =>
      cases h4 : u32At f 4 with
      | none => simp [h0, h4] at h
      | some bl =>
        simp [h0, h4, need, sameBytes_iff, verifier_beginFrame] at h
        split at h
        · split at h
          · next hfb => exact ⟨hfb, (Option.some.inj h).symm⟩
          · simp at h
        · simp at h
  · rintro ⟨rfl, rfl⟩
    have h0 : u32At OpenCDR.IR.beginFrame 0 = some 1 := by decide
    have h4 : u32At OpenCDR.IR.beginFrame 4 = some 8 := by decide
    have hl : (16 : UInt64) = UInt64.ofNat OpenCDR.IR.beginFrame.length := by decide
    have hs : sameBytes OpenCDR.IR.beginFrame Verifier.beginFrame = true :=
      (sameBytes_iff _ _).mpr verifier_beginFrame.symm
    simp [h0, h4, hl, hs, need]

/-! ## `End` -/

/-- **`End` accepts exactly the `End` frame, once every declared page is present.** On a machine in phase `End`
and a window holding the frame, the step returns the done state iff the frame is the spec's `endFrame` (8
bytes) and the pages are complete. Rules out an `End` before the last page, and one with a body or another tag. -/
theorem end_step (c : StepCtx) (m : Machine) (f : List UInt8) (hm : m.phase = phaseEnd)
    (hf : f.length ≤ CONTROL_WINDOW) (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' ↔
      (f = OpenCDR.IR.endFrame ∧ m.pagesDone = m.pageCount ∧ m' = { m with phase := phaseDone }) := by
  obtain ⟨-, L, p, -⟩ := c
  have hR : decide (m.phase = phaseRows) = false := by rw [hm]; decide
  have hB : decide (m.phase = phaseBegin) = false := by rw [hm]; decide
  have hMe : decide (m.phase = phaseMeta) = false := by rw [hm]; decide
  have hS : decide (m.phase = phaseStart) = false := by rw [hm]; decide
  have hE : decide (m.phase = phaseEnd) = true := by rw [hm]; decide
  have hH : ¬ m.phase = phaseHeader := by rw [hm]; decide
  unfold stepMachine
  simp only [hR, hB, hMe, hS, hE, hH, takeExact_frame f hf, endStep, Bool.false_eq_true, ↓reduceIte]
  constructor
  · intro h
    cases h0 : u32At f 0 with
    | none => simp [h0] at h
    | some t =>
      cases h4 : u32At f 4 with
      | none => simp [h0, h4] at h
      | some bl =>
        simp [h0, h4, need] at h
        have hf4 : f.length ≤ 4096 := hf
        split at h
        · split at h
          · next hc =>
            obtain ⟨⟨htag, hbl⟩, hpc⟩ := hc
            have hv0 := u32At_val f 0 t (by decide) h0
            have hv4 := u32At_val f 4 bl (by decide) h4
            have h00 : (0 : UInt64).toNat = 0 := rfl
            have h44 : (4 : UInt64).toNat = 4 := rfl
            rw [h00] at hv0
            rw [h44] at hv4
            have hl8 : f.length = 8 := by
              rename_i hlen
              have h1 := congrArg UInt64.toNat hlen
              rw [hbl, UInt64.toNat_ofNat'] at h1
              have h2 : ((0 : UInt64) + 8).toNat = 8 := rfl
              rw [h2] at h1
              rw [Nat.mod_eq_of_lt (by omega)] at h1
              omega
            have hz : OpenCDR.IR.field f 4 4 = 0 := by
              rw [hbl] at hv4
              have h0' : (0 : UInt64).toNat = 0 := rfl
              omega
            have hdrop : (f.drop 8).length = OpenCDR.IR.field f 4 4 := by
              rw [hz, List.length_drop, hl8]
            have hfe := frame_split f (by omega) hdrop
            have hnil : f.drop 8 = [] := List.drop_of_length_le (by omega)
            have ht2 : OpenCDR.IR.field f 0 4 = 2 := by
              have : t.toNat = 2 := by rw [htag]; rfl
              omega
            rw [hnil, ht2] at hfe
            exact ⟨hfe, hpc, (by simpa using h.symm)⟩
          · simp at h
        · simp at h
  · rintro ⟨rfl, hpc, rfl⟩
    have h0 : u32At OpenCDR.IR.endFrame 0 = some (UInt64.ofNat 2) := u32At_frame_tag 2 [] (by decide)
    have h4 : u32At OpenCDR.IR.endFrame 4 = some (UInt64.ofNat 0) := u32At_frame_len 2 [] (by decide)
    have hlen : (0 : UInt64) + 8 = UInt64.ofNat OpenCDR.IR.endFrame.length := by decide
    have htag : (UInt64.ofNat 2 : UInt64) = tagEnd := by decide
    have hb0 : (UInt64.ofNat 0 : UInt64) = 0 := by decide
    simp [h0, h4, hlen, htag, hb0, need, hpc]

/-! ## `FrameStart` -/

/-- **`FrameStart` accepts a frame with the delay rule of `animFrameOk`.** On a machine in phase `FrameStart`
and a window holding the frame, the step returns the rows-phase state iff the frame is the spec's
`frame 0x0103 (u32 d)` for some `d < 2³²`, the delay is zero for a still page and at most `MAX_DELAY_MS`
otherwise, and a frame of the page is still to come. Rules out a delay beyond the bound, a non-zero delay on a
still page, and a frame past the declared count. -/
theorem start_step (c : StepCtx) (m : Machine) (f : List UInt8) (hm : m.phase = phaseStart)
    (hf : f.length ≤ CONTROL_WINDOW) (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' ↔
      ∃ d : Nat, d < 4294967296 ∧ f = frame 0x0103 (u32 d) ∧
        ((m.frameCount.toNat = 1 ∧ d = 0) ∨ (m.frameCount.toNat ≠ 1 ∧ d ≤ 655350)) ∧
        m.framesDone.toNat < m.frameCount.toNat ∧
        m' = { m with phase := phaseRows, framesDone := m.framesDone + 1, rowsLeft := m.height } := by
  obtain ⟨-, L, p, -⟩ := c
  have hR : decide (m.phase = phaseRows) = false := by rw [hm]; decide
  have hB : decide (m.phase = phaseBegin) = false := by rw [hm]; decide
  have hMe : decide (m.phase = phaseMeta) = false := by rw [hm]; decide
  have hS : decide (m.phase = phaseStart) = true := by rw [hm]; decide
  have hH : ¬ m.phase = phaseHeader := by rw [hm]; decide
  unfold stepMachine
  simp only [hR, hB, hMe, hS, hH, takeExact_frame f hf, startStep, Bool.false_eq_true, ↓reduceIte]
  constructor
  · intro h
    cases h0 : u32At f 0 with
    | none => simp [h0] at h
    | some t =>
      cases h4 : u32At f 4 with
      | none => simp [h0, h4] at h
      | some bl =>
        simp [h0, h4, need, ltW_iff] at h
        split at h
        · next hlen =>
          split at h
          · next hc =>
            obtain ⟨⟨htag, hbl⟩, hcount⟩ := hc
            cases h8 : u32At f 8 with
            | none => simp [h8] at h
            | some delay =>
              simp [h8] at h
              have h00 : (0 : UInt64).toNat = 0 := rfl
              have h44 : (4 : UInt64).toNat = 4 := rfl
              have h88 : (8 : UInt64).toNat = 8 := rfl
              have hv0 := u32At_val f 0 t (by decide) h0
              have hv4 := u32At_val f 4 bl (by decide) h4
              have hv8 := u32At_val f 8 delay (by decide) h8
              rw [h00] at hv0
              rw [h44] at hv4
              rw [h88] at hv8
              have hl12 : f.length = 12 := by
                have h1 := congrArg UInt64.toNat hlen
                rw [hbl, UInt64.toNat_ofNat'] at h1
                have h2 : ((4 : UInt64) + 8).toNat = 12 := rfl
                rw [h2] at h1
                have hf4 : f.length < 2 ^ 64 := by
                  have := hf; unfold CONTROL_WINDOW at this; omega
                rw [Nat.mod_eq_of_lt hf4] at h1
                omega
              have htagv : OpenCDR.IR.field f 0 4 = 259 := by
                have : t.toNat = 259 := by rw [htag]; rfl
                omega
              have hb4 : OpenCDR.IR.field f 4 4 = 4 := by
                rw [hbl] at hv4
                have h4' : (4 : UInt64).toNat = 4 := rfl
                omega
              have hdrop : (f.drop 8).length = OpenCDR.IR.field f 4 4 := by
                rw [hb4, List.length_drop, hl12]
              have hfe := frame_split f (by omega) hdrop
              rw [htagv] at hfe
              have hdu : u32 (OpenCDR.IR.field f 8 4) = f.drop 8 := by
                unfold u32
                rw [le_field f 8 4 (by omega), List.take_of_length_le (by simp; omega)]
              rw [← hdu] at hfe
              have hlt : OpenCDR.IR.field f 8 4 < 4294967296 := field_lt f 8 4
              split at h
              · next hfc1 =>
                split at h
                · next hd0 =>
                  have hd0' : OpenCDR.IR.field f 8 4 = 0 := by
                    rw [← hv8, hd0]; rfl
                  have h' := h
                  simp at h'
                  exact ⟨OpenCDR.IR.field f 8 4, hlt, hfe,
                    Or.inl ⟨by rw [hfc1]; rfl, hd0'⟩, hcount, h'.symm⟩
                · simp at h
              · next hfc1 =>
                split at h
                · next hle =>
                  have hle' := (leW_iff delay maxDelayMs).mp hle
                  have hmd : maxDelayMs.toNat = 655350 := rfl
                  have hd' : OpenCDR.IR.field f 8 4 ≤ 655350 := by omega
                  have h' := h
                  simp at h'
                  exact ⟨OpenCDR.IR.field f 8 4, hlt, hfe,
                    Or.inr ⟨fun h1 => hfc1 (UInt64.toNat_inj.mp (by rw [h1]; rfl)), hd'⟩, hcount,
                    h'.symm⟩
                · simp at h
          · simp at h
        · simp at h
  · rintro ⟨d, hd, rfl, hcond, hcount, rfl⟩
    have hl : (frame 0x0103 (u32 d)).length = 12 := by
      rw [length_frame]; simp [OpenCDR.IR.Proofs.u32_length]
    have h0 : u32At (frame 0x0103 (u32 d)) 0 = some (UInt64.ofNat 0x0103) :=
      u32At_frame_tag _ _ (by decide)
    have h4 : u32At (frame 0x0103 (u32 d)) 4 = some (UInt64.ofNat 4) := by
      have := u32At_frame_len 0x0103 (u32 d) (by simp [OpenCDR.IR.Proofs.u32_length])
      simpa [OpenCDR.IR.Proofs.u32_length] using this
    have hfd : OpenCDR.IR.field (u32 d) 0 4 = d := by
      unfold u32; rw [OpenCDR.IR.Proofs.field_le]; exact Nat.mod_eq_of_lt hd
    have h8 : u32At (frame 0x0103 (u32 d)) 8 = some (UInt64.ofNat d) := by
      rw [u32At_frame_body _ _ (by simp [OpenCDR.IR.Proofs.u32_length]), hfd]
    have hlen12 : UInt64.ofNat (frame 0x0103 (u32 d)).length = 12 := by
      rw [hl]; rfl
    have htag : (UInt64.ofNat 0x0103 : UInt64) = tagFrameStart := by decide
    rcases hcond with ⟨hfc, rfl⟩ | ⟨hfc, hd'⟩
    · have hfc' : m.frameCount = 1 := UInt64.toNat_inj.mp (by rw [hfc]; rfl)
      have hz : m.framesDone.toNat = 0 := by omega
      simp [h0, h4, h8, hlen12, htag, hfc', hz, ltW_iff, need]
    · have hfc' : ¬ m.frameCount = 1 := fun h1 => hfc (by rw [h1]; rfl)
      have hmd : maxDelayMs.toNat = 655350 := rfl
      have hle : leW (UInt64.ofNat d) maxDelayMs = true := by
        rw [leW_iff, UInt64.toNat_ofNat', hmd, Nat.mod_eq_of_lt (by omega)]
        exact hd'
      simp [h0, h4, h8, hlen12, htag, hfc', hle, ltW_iff, need, hcount]

/-! ## The control window -/

/-- **A control frame longer than the control window, or than its window, is refused.** On a machine not in phase
`Rows`, with a window of at most `CONTROL_WINDOW` bytes, a frame whose length is above the control window or above the
window's length makes the step return `none`: the step takes its frame as `takeExact win len`, which needs `len` bytes
of the window. Rules out a control frame accepted with bytes past the window: the window is all the step reads. -/
theorem control_window_refuses (c : StepCtx) (m : Machine) (len : UInt64) (win : List UInt8)
    (hr : m.phase ≠ phaseRows)
    (hw : win.length ≤ CONTROL_WINDOW ∧ (CONTROL_WINDOW < len.toNat ∨ win.length < len.toNat)) :
    stepMachine c.L c.p m len win = none := by
  obtain ⟨-, L, p, -⟩ := c
  obtain ⟨hwin, hbad⟩ := hw
  have hcw : CONTROL_WINDOW = 4096 := rfl
  have hR : decide (m.phase = phaseRows) = false := decide_eq_false hr
  have hlen : ¬ (len.toNat ≤ win.length) := by omega
  have hT : takeExact win len = none := by
    rw [takeExact_eq]
    simp only [hlen, ↓reduceIte]
  unfold stepMachine
  simp [hR, hT, need]

end OpenCDR.IR.Proofs.Sim
