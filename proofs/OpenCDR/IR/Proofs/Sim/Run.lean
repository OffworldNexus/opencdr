import OpenCDR.Verifier
import OpenCDR.IR.Proofs.Sim.StepFrames
import OpenCDR.IR.Proofs.Sim.Params

/-!
# The host's run, read at the machine (#87, T1/T2 layer 3)

`Abi.run` threads the 64-byte `State` through the frames; the shipped verifier unpacks it into a `Machine`, steps,
and packs the result. This module restates the run over machines once, so the segment lemmas never see a `State`:

* `accM L v m fs`: the frames `fs` are accepted from the machine `m` (every frame admitted by the host and stepped,
  each next machine read back through `unpack ∘ pack`, and the last machine in phase `Done`);
* `accepts_iff`: `Accepts (build T) raw fs` holds iff the parameter words decode to some `v` and `accM` holds from the
  zero machine;
* `unpack_pack`: a machine whose fields fit their packed widths (`Fits`) survives the round trip, so on the machines
  the segment lemmas reach the read-back is the identity;
* `ctrl_step`: outside `Rows`, an admitted frame steps only if it lies within the control window, and then the
  window is the frame;
* `done_iff`, `end_iff`: after `End` nothing more is accepted; at `End` only `endFrame` is.

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- **Acceptance from a machine.** Every frame is admitted by the host (`hostAdmits`) and stepped on its window
(`take CONTROL_WINDOW`, what `Abi.window` copies), the next machine is the one the next step unpacks, and the run
ends in phase `Done` (what `finish` checks once the parameters decode). -/
def accM (L : Lookups) (v : VParams) : Machine → List Frame → Prop
  | m, [] => m.phase = phaseDone
  | m, f :: fs => hostAdmits f = true ∧ ∃ m', stepMachine L v m (UInt64.ofNat f.length) (f.take CONTROL_WINDOW) =
      some m' ∧ accM L v (unpack (pack m')) fs

/-- One step of `accM` (its definition, by name). -/
theorem accM_cons (L : Lookups) (v : VParams) (m : Machine) (f : Frame) (fs : List Frame) :
    accM L v m (f :: fs) ↔ hostAdmits f = true ∧ ∃ m', stepMachine L v m (UInt64.ofNat f.length)
      (f.take CONTROL_WINDOW) = some m' ∧ accM L v (unpack (pack m')) fs := Iff.rfl

/-- The window the host copies, as the list the step reads. -/
theorem window_take (f : Frame) : (window f).bytes.data.toList = f.take CONTROL_WINDOW := by
  simp [window]

/-- **`Abi.run` is `accM`.** Under parameter words that decode to `v`, the run from a state accepts exactly when
`accM` holds from its unpacked machine. Rules out a model of the host that differs from `Abi.run`: the state the
next step reads is `pack` of the machine the last step returned, unpacked again. -/
theorem run_accM (L : Lookups) (raw : RawParams) (v : VParams) (hv : decodeParams raw = some v) :
    ∀ (fs : List Frame) (s : State),
      (∃ s', run ⟨OpenCDR.Verifier.step L, OpenCDR.Verifier.finish⟩ raw s fs = some s' ∧
        OpenCDR.Verifier.finish raw s' = true) ↔ accM L v (unpack s) fs
  | [], s => by simp [run, accM, OpenCDR.Verifier.finish, hv]
  | f :: fs, s => by
    rw [accM_cons]
    by_cases ha : hostAdmits f = true
    · simp only [run, ha, ↓reduceIte, true_and, OpenCDR.Verifier.step, hv, window_take]
      cases h : stepMachine L v (unpack s) (UInt64.ofNat f.length) (f.take CONTROL_WINDOW) with
      | none => simp
      | some m' => simp [run_accM L raw v hv fs (pack m')]
    · simp [run, ha]

/-- **Acceptance of the shipped verifier, at the machine.** `Accepts (build T) raw fs` holds iff the parameter words
decode and `accM` holds from the zero machine. Rules out an acceptance under parameters the decoder refuses: every
step and `finish` refuse them. -/
theorem accepts_iff (T : Text.Tables) (raw : RawParams) (fs : List Frame) :
    Accepts (OpenCDR.Verifier.build T) raw fs ↔
      ∃ v, decodeParams raw = some v ∧ accM (Lookups.ofTables T) v (unpack State.zero) fs := by
  cases hd : decodeParams raw with
  | none =>
    simp only [Accepts, OpenCDR.Verifier.build, OpenCDR.Verifier.finish, hd, Option.isSome_none,
      Bool.false_and, Bool.false_eq_true, and_false, exists_false, reduceCtorEq, false_and]
  | some v =>
    simp only [Option.some.injEq, exists_eq_left']
    exact run_accM (Lookups.ofTables T) raw v hd fs State.zero

/-! ## The packed widths -/

/-- Every field of the machine below its packed width (the plan's `Fits`, risk S6). Rules out a machine whose
packing loses a bit: the read-back would then be another machine. -/
structure Fits (m : Machine) : Prop where
  pagesDone : m.pagesDone.toNat < 2 ^ 32
  pageCount : m.pageCount.toNat < 2 ^ 32
  framesDone : m.framesDone.toNat < 2 ^ 32
  frameCount : m.frameCount.toNat < 2 ^ 32
  height : m.height.toNat < 2 ^ 32
  rowsLeft : m.rowsLeft.toNat < 2 ^ 32
  rowBytes : m.rowBytes.toNat < 2 ^ 32
  bandRows : m.bandRows.toNat < 2 ^ 32
  layout : m.layout.toNat < 2 ^ 16
  metaCount : m.metaCount.toNat < 2 ^ 8
  metaDone : m.metaDone.toNat < 2 ^ 8
  lastMeta : m.lastMeta.toNat < 2 ^ 16

/-- Two 32-bit halves packed into one word. -/
theorem pair_toNat (a b : UInt64) (ha : a.toNat < 2 ^ 32) (hb : b.toNat < 2 ^ 32) :
    (a ||| (b <<< 32)).toNat = a.toNat + 2 ^ 32 * b.toNat := by
  rw [UInt64.toNat_or, shl_toNat b 32 32 rfl (by decide) (by omega)]
  exact or_mul_pow_eq _ _ 32 ha

/-- The fifth word: layout, metadata count, metadata done and last field, at bits 0, 16, 24 and 32. -/
theorem w5_toNat (l mc md lm : UInt64) (hl : l.toNat < 2 ^ 16) (hc : mc.toNat < 2 ^ 8) (hd : md.toNat < 2 ^ 8)
    (hm : lm.toNat < 2 ^ 16) :
    (l ||| (mc <<< 16) ||| (md <<< 24) ||| (lm <<< 32)).toNat =
      l.toNat + 2 ^ 16 * mc.toNat + 2 ^ 24 * md.toNat + 2 ^ 32 * lm.toNat := by
  rw [UInt64.toNat_or, UInt64.toNat_or, UInt64.toNat_or, shl_toNat mc 16 16 rfl (by decide) (by omega),
    shl_toNat md 24 24 rfl (by decide) (by omega), shl_toNat lm 32 32 rfl (by decide) (by omega),
    or_mul_pow_eq _ _ 16 hl, or_mul_pow_eq _ _ 24 (by omega), or_mul_pow_eq _ _ 32 (by omega)]

/-- **The read-back of a fitting machine is the machine** (`unpack ∘ pack`, risk S6). Rules out a field that the
next step reads at another value than the last step wrote. -/
theorem unpack_pack (m : Machine) (h : Fits m) : unpack (pack m) = m := by
  obtain ⟨h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12⟩ := h
  obtain ⟨ph, pd, pc, fd, fc, he, rl, rb, br, ly, mc, md, lm⟩ := m
  simp only at *
  have p1 := pair_toNat pd pc h1 h2
  have p2 := pair_toNat fd fc h3 h4
  have p3 := pair_toNat he rl h5 h6
  have p4 := pair_toNat rb br h7 h8
  have p5 := w5_toNat ly mc md lm h9 h10 h11 h12
  have k32 : (0xFFFFFFFF : UInt64).toNat = 2 ^ 32 - 1 := rfl
  have k16 : (0xFFFF : UInt64).toNat = 2 ^ 16 - 1 := rfl
  have k8 : (0xFF : UInt64).toNat = 2 ^ 8 - 1 := rfl
  have s32 : ∀ x : UInt64, (x >>> 32).toNat = x.toNat / 2 ^ 32 := fun x => shr_toNat x 32 32 rfl (by decide)
  have s16 : ∀ x : UInt64, (x >>> 16).toNat = x.toNat / 2 ^ 16 := fun x => shr_toNat x 16 16 rfl (by decide)
  have s24 : ∀ x : UInt64, (x >>> 24).toNat = x.toNat / 2 ^ 24 := fun x => shr_toNat x 24 24 rfl (by decide)
  simp only [unpack, pack, Machine.mk.injEq, true_and]
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> apply UInt64.toNat_inj.mp
  · rw [low_eq _ 32 _ k32, p1]; omega
  · rw [s32, p1]; omega
  · rw [low_eq _ 32 _ k32, p2]; omega
  · rw [s32, p2]; omega
  · rw [low_eq _ 32 _ k32, p3]; omega
  · rw [s32, p3]; omega
  · rw [low_eq _ 32 _ k32, p4]; omega
  · rw [s32, p4]; omega
  · rw [low_eq _ 16 _ k16, p5]; omega
  · rw [low_eq _ 8 _ k8, s16, p5]; omega
  · rw [low_eq _ 8 _ k8, s24, p5]; omega
  · rw [low_eq _ 16 _ k16, s32, p5]; omega

/-! ## Control frames and the end of the stream -/

/-- The host's bounds on an admitted frame. -/
theorem admits_bounds (f : Frame) (ha : hostAdmits f = true) : 8 ≤ f.length ∧ f.length ≤ 8 + BAND_BYTES := by
  simp only [hostAdmits, Bool.and_eq_true, MAX_FRAME_BYTES, FRAME_HEADER] at ha
  exact ⟨of_decide_eq_true ha.1, of_decide_eq_true ha.2⟩

/-- **A frame of at least its 8 header bytes, within the control window, is admitted by the host** (the one owner of
the admission fact for control frames; `rows_admitted` is the band's). -/
theorem admitted_of_window (f : Frame) (h8 : 8 ≤ f.length) (hw : f.length ≤ CONTROL_WINDOW) : hostAdmits f = true := by
  simp only [hostAdmits, Bool.and_eq_true]
  unfold CONTROL_WINDOW at hw
  exact ⟨decide_eq_true (by unfold FRAME_HEADER; omega),
    decide_eq_true (by unfold MAX_FRAME_BYTES FRAME_HEADER BAND_BYTES; omega)⟩

/-- **Outside `Rows`, an admitted frame steps only within the control window, and then on itself.** Rules out a
control frame accepted with bytes past the window (`control_window_refuses`) and a step that reads a window other
than the frame. -/
theorem ctrl_step (c : StepCtx) (m : Machine) (f : Frame) (hr : m.phase ≠ phaseRows) (ha : hostAdmits f = true)
    (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) (f.take CONTROL_WINDOW) = some m' ↔
      f.length ≤ CONTROL_WINDOW ∧ stepMachine c.L c.p m (UInt64.ofNat f.length) f = some m' := by
  by_cases hl : f.length ≤ CONTROL_WINDOW
  · rw [List.take_of_length_le hl]
    exact ⟨fun h => ⟨hl, h⟩, fun h => h.2⟩
  · have hadm := (admits_bounds f ha).2
    have hlw : (UInt64.ofNat f.length).toNat = f.length := by
      rw [UInt64.toNat_ofNat']; unfold BAND_BYTES at hadm
      exact Nat.mod_eq_of_lt (by omega)
    have hnone := control_window_refuses c m (UInt64.ofNat f.length) (f.take CONTROL_WINDOW) hr
      ⟨by rw [List.length_take]; exact Nat.min_le_left _ _, Or.inl (by rw [hlw]; omega)⟩
    rw [hnone]
    simp only [reduceCtorEq, false_iff, not_and]
    intro h; exact absurd h hl

/-- **After `End`, nothing is accepted.** In phase `Done` the run accepts exactly the empty rest. Rules out a frame
after `End`. -/
theorem done_iff (L : Lookups) (v : VParams) (m : Machine) (hm : m.phase = phaseDone) (fs : List Frame) :
    accM L v m fs ↔ fs = [] := by
  cases fs with
  | nil => simp [accM, hm]
  | cons f fs =>
    simp only [accM_cons, reduceCtorEq, iff_false, not_and, not_exists]
    intro _ m' h
    exfalso
    have hR : decide (m.phase = phaseRows) = false := by rw [hm]; decide
    have hB : decide (m.phase = phaseBegin) = false := by rw [hm]; decide
    have hH : decide (m.phase = phaseHeader) = false := by rw [hm]; decide
    have hMe : decide (m.phase = phaseMeta) = false := by rw [hm]; decide
    have hS : decide (m.phase = phaseStart) = false := by rw [hm]; decide
    have hE : decide (m.phase = phaseEnd) = false := by rw [hm]; decide
    unfold stepMachine at h
    simp only [hR, hB, hH, hMe, hS, hE, Bool.false_eq_true, ↓reduceIte] at h
    cases h0 : u32At (f.take CONTROL_WINDOW) 0 <;> cases h4 : u32At (f.take CONTROL_WINDOW) 4 <;>
      simp [h0, h4, need] at h

/-- The `End` frame: admitted by the host and within the control window. -/
theorem endFrame_admitted : hostAdmits endFrame = true ∧ endFrame.length ≤ CONTROL_WINDOW :=
  ⟨admitted_of_window _ (by decide) (by decide), by decide⟩

/-- **At `End`, exactly `endFrame` is accepted.** On a fitting machine in phase `End` with every declared page
present, the run accepts `fs` iff `fs` is the `End` frame alone. Rules out a stream that ends without `End`, with
two of them, or with a frame after it. -/
theorem end_iff (c : StepCtx) (m : Machine) (hm : m.phase = phaseEnd) (hp : m.pagesDone = m.pageCount)
    (hf : Fits m) (fs : List Frame) : accM c.L c.p m fs ↔ fs = [endFrame] := by
  have hr : m.phase ≠ phaseRows := by rw [hm]; decide
  have hfit : Fits { m with phase := phaseDone } := ⟨hf.1, hf.2, hf.3, hf.4, hf.5, hf.6, hf.7, hf.8, hf.9, hf.10,
    hf.11, hf.12⟩
  cases fs with
  | nil => simp [accM, hm, phaseEnd, phaseDone]
  | cons f fs =>
    rw [accM_cons]
    constructor
    · rintro ⟨ha, m', hs, hacc⟩
      obtain ⟨hl, hs⟩ := (ctrl_step c m f hr ha m').mp hs
      obtain ⟨rfl, -, rfl⟩ := (end_step c m f hm hl _).mp hs
      rw [unpack_pack _ hfit, done_iff c.L c.p _ rfl] at hacc
      rw [hacc]
    · intro h
      simp only [List.cons.injEq] at h
      obtain ⟨rfl, rfl⟩ := h
      refine ⟨endFrame_admitted.1, { m with phase := phaseDone }, ?_, ?_⟩
      · exact (ctrl_step c m _ hr endFrame_admitted.1 _).mpr
          ⟨endFrame_admitted.2, (end_step c m _ hm endFrame_admitted.2 _).mpr ⟨rfl, hp, rfl⟩⟩
      · rw [unpack_pack _ hfit]; simp [accM]

end OpenCDR.IR.Proofs.Sim
