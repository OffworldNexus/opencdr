import OpenCDR.IR.Proofs.Sim.Anims
import OpenCDR.IR.Proofs.Sim.StepMeta

/-!
# The metadata run after the first header (#87, T1/T2 layer 3)

* `metas_iff`: from phase `Meta` with `n + 1` fields still to come, the run accepts iff the stream starts with the
  frames of `n + 1` entries, in strictly ascending field order above the last one, each accepted by `metaEntryOk` and
  kept by the mask, and the run accepts the rest from `metaEnd`;
* `strictlyAscending_iff`, `ascFrom_length`: the spec's ordering test as a chain from `0`, and its bound (at most 14
  entries, so the declared count fits the machine's eight bits).

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier OpenCDR.IR.Proofs

/-- `a < x₁ < x₂ < …`: the list ascends strictly from `a`. -/
def ascFrom : Nat → List Nat → Prop
  | _, [] => True
  | a, b :: r => a < b ∧ ascFrom b r

/-- The field of the last entry, or `a` when there is none. -/
def lastField : Nat → List MetaEntry → Nat
  | a, [] => a
  | _, e :: es => lastField e.field es

/-- The machine after the metadata run: every declared field done, `last` the last one, and the first picture next. -/
def metaEnd (m : Machine) (last : Nat) : Machine :=
  { m with metaDone := m.metaCount, lastMeta := UInt64.ofNat last, phase := phaseStart }

/-- A machine in phase `Meta` (the plan's `I_2`, without the count still to come). -/
structure MetaRun (m : Machine) : Prop where
  phase : m.phase = phaseMeta
  fits : Fits m
  count : m.metaCount.toNat ≤ 14

theorem strictlyAscending_cons : ∀ (a : Nat) (xs : List Nat), strictlyAscending (a :: xs) = true ↔ ascFrom a xs
  | _, [] => by simp [strictlyAscending, ascFrom]
  | a, b :: r => by
    simp only [strictlyAscending, Bool.and_eq_true, decide_eq_true_eq, ascFrom]
    rw [strictlyAscending_cons b r]

/-- **The spec's order test is a chain from `0`** when every field is at least `1`. -/
theorem strictlyAscending_iff (xs : List Nat) (h : ∀ x ∈ xs, 1 ≤ x) : strictlyAscending xs = true ↔ ascFrom 0 xs := by
  cases xs with
  | nil => simp [strictlyAscending, ascFrom]
  | cons b r =>
    rw [strictlyAscending_cons]
    simp only [ascFrom]
    have := h b (by simp)
    constructor
    · intro hr; exact ⟨by omega, hr⟩
    · intro hr; exact hr.2

/-- **At most `14 − a` fields ascend from `a` below `15`.** Rules out a metadata count above the 14 fields. -/
theorem ascFrom_length : ∀ (a : Nat) (xs : List Nat), a ≤ 14 → ascFrom a xs → (∀ x ∈ xs, x < 15) →
    xs.length + a ≤ 14
  | a, [], ha, _, _ => by simpa using ha
  | a, b :: r, _, ⟨hab, hr⟩, hx => by
    have := hx b (by simp)
    have := ascFrom_length b r (by omega) hr (fun x hx' => hx x (by simp [hx']))
    simp only [List.length_cons]
    omega

/-- A field the spec accepts is a field of the table: from 1 to 14. -/
theorem metaEntryOk_field (T : Text.Tables) (e : MetaEntry) (h : metaEntryOk T e = true) :
    1 ≤ e.field ∧ e.field < 15 := by
  refine ⟨?_, (metaEntry_bounds T e h).1⟩
  rcases Nat.eq_zero_or_pos e.field with h0 | h0
  · unfold metaEntryOk at h
    rw [h0] at h
    have h0' : metaFields.lookup 0 = none := by decide
    rw [h0'] at h
    exact absurd h (by simp)
  · exact h0

/-- A frame of an accepted entry: admitted by the host and within the control window. -/
theorem meta_admitted (T : Text.Tables) (e : MetaEntry) (h : metaEntryOk T e = true) :
    hostAdmits (metaFrame e) = true ∧ (metaFrame e).length ≤ CONTROL_WINDOW := by
  have hb := (metaEntry_bounds T e h).2
  have h8 : 8 ≤ (metaFrame e).length := by unfold metaFrame; rw [length_frame]; omega
  have hw : (metaFrame e).length ≤ CONTROL_WINDOW := by unfold CONTROL_WINDOW; omega
  exact ⟨admitted_of_window _ h8 hw, hw⟩

/-- The fields of accepted entries are fields of the table: from 1 to 14. -/
theorem entry_fields (T : Text.Tables) (es : List MetaEntry) (h : ∀ e ∈ es, metaEntryOk T e = true) :
    ∀ x ∈ es.map (·.field), 1 ≤ x ∧ x < 15 := by
  intro x hx
  simp only [List.mem_map] at hx
  obtain ⟨e, he, rfl⟩ := hx
  exact metaEntryOk_field T e (h e he)

/-- The last field of accepted entries, after a field below 15, is below 15 (it fits `lastMeta`). -/
theorem lastField_lt : ∀ (a : Nat) (es : List MetaEntry), a < 15 → (∀ e ∈ es, e.field < 15) → lastField a es < 15
  | _, [], ha, _ => ha
  | _, e :: es, _, h => lastField_lt e.field es (h e (by simp)) (fun x hx => h x (by simp [hx]))

theorem lastField_cons (a : Nat) (e : MetaEntry) (es : List MetaEntry) :
    lastField a (e :: es) = lastField e.field es := rfl

/-- **One metadata frame.** From phase `Meta` with a field still to come, the run accepts iff the stream starts with
the frame of an entry that `metaEntryOk` accepts, above the last field and kept by the mask, and the run accepts the
rest from `metaState`. -/
theorem meta_one (c : MetaCtx) (m : Machine) (fs : List Frame) (hm : MetaRun m)
    (hd : m.metaDone.toNat < m.metaCount.toNat) :
    accM c.L c.p m fs ↔ ∃ (e : MetaEntry) (rest : List Frame), fs = metaFrame e :: rest ∧
      metaEntryOk c.T e = true ∧ m.lastMeta.toNat < e.field ∧ fieldKept (paramsOfV c.p) e.field = true ∧
      accM c.L c.p (metaState m e.field) rest := by
  have hr : m.phase ≠ phaseRows := by rw [hm.phase]; decide
  have hfd : (m.metaDone + 1).toNat = m.metaDone.toNat + 1 :=
    toNat_add_small _ _ (by have := hm.fits.metaCount; simp; omega)
  have hfit : ∀ i, i < 15 → Fits (metaState m i) := fun i hi =>
    ⟨hm.fits.1, hm.fits.2, hm.fits.3, hm.fits.4, hm.fits.5, hm.fits.6, hm.fits.7, hm.fits.8, hm.fits.9, hm.fits.10,
      (by show (m.metaDone + 1).toNat < _; rw [hfd]; have := hm.fits.metaCount; omega),
      (by show (UInt64.ofNat i).toNat < _; rw [toNat_ofNat_lt' _ (by omega)]; omega)⟩
  cases fs with
  | nil =>
    simp only [accM, hm.phase]
    constructor
    · intro h; exact absurd h (by decide)
    · rintro ⟨e, rest, he, -⟩; simp at he
  | cons f fs =>
    rw [accM_cons]
    constructor
    · rintro ⟨ha, m', hs, hacc⟩
      obtain ⟨hl, hs⟩ := (ctrl_step c.toStepCtx m f hr ha m').mp hs
      obtain ⟨e, rfl, hok, hlast, hkept, -, rfl⟩ := (metaStep_iff c m f ⟨hm.phase, hl⟩ m').mp hs
      rw [unpack_pack _ (hfit _ (metaEntryOk_field c.T e hok).2)] at hacc
      exact ⟨e, fs, rfl, hok, hlast, hkept, hacc⟩
    · rintro ⟨e, rest, he, hok, hlast, hkept, hacc⟩
      simp only [List.cons.injEq] at he
      obtain ⟨rfl, rfl⟩ := he
      obtain ⟨had, hwin⟩ := meta_admitted c.T e hok
      refine ⟨had, metaState m e.field, ?_, ?_⟩
      · rw [ctrl_step c.toStepCtx m _ hr had]
        exact ⟨hwin, (metaStep_iff c m _ ⟨hm.phase, hwin⟩ _).mpr ⟨e, rfl, hok, hlast, hkept, hd, rfl⟩⟩
      · rw [unpack_pack _ (hfit _ (metaEntryOk_field c.T e hok).2)]
        exact hacc

/-- **The metadata run.** From phase `Meta` with `n + 1` fields still to come, the run accepts iff the stream starts
with the frames of `n + 1` entries ascending from the last field, each accepted by `metaEntryOk` and kept by the
mask, and the run accepts the rest from `metaEnd`. Rules out a missing, extra, repeated, out-of-order, unknown,
masked or ill-valued field. -/
theorem metas_iff (c : MetaCtx) (n : Nat) :
    ∀ (m : Machine) (fs : List Frame), MetaRun m → m.metaCount.toNat - m.metaDone.toNat = n + 1 →
      (accM c.L c.p m fs ↔ ∃ (es : List MetaEntry) (rest : List Frame), fs = es.map metaFrame ++ rest ∧
        es.length = n + 1 ∧ ascFrom m.lastMeta.toNat (es.map (·.field)) ∧
        (∀ e ∈ es, metaEntryOk c.T e = true ∧ fieldKept (paramsOfV c.p) e.field = true) ∧
        accM c.L c.p (metaEnd m (lastField m.lastMeta.toNat es)) rest) := by
  induction n with
  | zero =>
    intro m fs hm hn
    have hfd : (m.metaDone + 1).toNat = m.metaDone.toNat + 1 :=
      toNat_add_small _ _ (by have := hm.fits.metaCount; simp; omega)
    have hend : ∀ i, metaState m i = metaEnd m i := fun i => by
      have he : m.metaDone + 1 = m.metaCount := UInt64.toNat_inj.mp (by rw [hfd]; omega)
      simp [metaState, metaEnd, he]
    rw [meta_one c m fs hm (by omega)]
    constructor
    · rintro ⟨e, rest, rfl, hok, hlast, hkept, hacc⟩
      rw [hend] at hacc
      exact ⟨[e], rest, rfl, rfl, ⟨hlast, trivial⟩, by simp [hok, hkept], hacc⟩
    · rintro ⟨es, rest, rfl, hl, hasc, hok, hacc⟩
      match es, hl with
      | [e], _ =>
        obtain ⟨h1, h2⟩ := hok e (by simp)
        refine ⟨e, rest, rfl, h1, hasc.1, h2, ?_⟩
        rw [hend]; exact hacc
  | succ n ih =>
    intro m fs hm hn
    have hfd : (m.metaDone + 1).toNat = m.metaDone.toNat + 1 :=
      toNat_add_small _ _ (by have := hm.fits.metaCount; simp; omega)
    have hne : ¬ m.metaDone + 1 = m.metaCount := fun he => by
      have := congrArg UInt64.toNat he; rw [hfd] at this; omega
    have hstep : ∀ i, i < 15 → MetaRun (metaState m i) ∧ (metaState m i).lastMeta.toNat = i ∧
        (metaState m i).metaCount.toNat - (metaState m i).metaDone.toNat = n + 1 := fun i hi => by
      have hli : (UInt64.ofNat i).toNat = i := toNat_ofNat_lt' _ (by omega)
      refine ⟨⟨by simp [metaState, hne], ⟨hm.fits.1, hm.fits.2, hm.fits.3, hm.fits.4, hm.fits.5, hm.fits.6,
        hm.fits.7, hm.fits.8, hm.fits.9, hm.fits.10, ?_, ?_⟩, hm.count⟩, hli, ?_⟩
      · show (m.metaDone + 1).toNat < _; rw [hfd]; have := hm.fits.metaCount; omega
      · show (UInt64.ofNat i).toNat < _; rw [hli]; omega
      · show m.metaCount.toNat - (m.metaDone + 1).toNat = _; rw [hfd]; omega
    have hend : ∀ i x, metaEnd (metaState m i) x = metaEnd m x := fun _ _ => rfl
    rw [meta_one c m fs hm (by omega)]
    constructor
    · rintro ⟨e, rest, rfl, hok, hlast, hkept, hacc⟩
      obtain ⟨hrun, hli, hcnt⟩ := hstep e.field (metaEntryOk_field c.T e hok).2
      rw [ih _ rest hrun hcnt, hli] at hacc
      simp only [hend] at hacc
      obtain ⟨es, rest', rfl, hl, hasc, hoks, hacc⟩ := hacc
      refine ⟨e :: es, rest', rfl, by simp [hl], ⟨hlast, hasc⟩, ?_, hacc⟩
      intro x hx
      simp only [List.mem_cons] at hx
      rcases hx with rfl | hx
      · exact ⟨hok, hkept⟩
      · exact hoks x hx
    · rintro ⟨es, rest, rfl, hl, hasc, hoks, hacc⟩
      cases es with
      | nil => simp at hl
      | cons e es =>
        obtain ⟨hok, hkept⟩ := hoks e (by simp)
        obtain ⟨hrun, hli, hcnt⟩ := hstep e.field (metaEntryOk_field c.T e hok).2
        refine ⟨e, es.map metaFrame ++ rest, rfl, hok, hasc.1, hkept, ?_⟩
        rw [ih _ _ hrun hcnt, hli]
        simp only [hend]
        exact ⟨es, rest, rfl, by simpa using hl, hasc.2, fun x hx => hoks x (by simp [hx]), hacc⟩

end OpenCDR.IR.Proofs.Sim
