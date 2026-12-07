import OpenCDR.IR.Proofs.Sim.Run
import OpenCDR.IR.Proofs.Sim.TextUtf8
import OpenCDR.IR.Proofs.Sim.StepHeaderMachine

/-!
# The `Rows` frames of one picture (#87, T1/T2 layer 3)

A `Rows` frame is judged by its tag and by the body length the page header derives; its samples are never read, and
only the first eight bytes of its window are. This module proves:

* `rows_step`: on a machine in phase `Rows`, an admitted frame steps iff it is `frame TAG_ROWS b` with
  `b.length = min(bandRows, rowsLeft) · rowBytes`, and the next machine is `rowsNext m`;
* `bands_iff`: from `rowsLeft = r`, the run accepts iff the stream starts with the `Rows` frames whose lengths are
  `bandsFrom bandRows rowBytes k r` and accepts the rest after the picture (`afterFrame`);
* `bandLengths_eq`: the spec's `bandLengths w h l` is `bandsFrom (bandRows w l) (rowBytes w l) h h`.

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-- The machine after one `Rows` frame: the picture's end (`afterFrame`) when the rows left fit in one band,
otherwise one band fewer rows left. -/
def rowsNext (m : Machine) : Machine :=
  if m.rowsLeft.toNat ≤ m.bandRows.toNat then afterFrame { m with rowsLeft := 0 }
  else { m with rowsLeft := UInt64.ofNat (m.rowsLeft.toNat - m.bandRows.toNat) }

/-- A machine in phase `Rows` with rows still to come and bands of at least one row (the plan's `I_4`). -/
structure RowsIn (m : Machine) : Prop where
  phase : m.phase = phaseRows
  fits : Fits m
  rows : 1 ≤ m.rowsLeft.toNat
  band : 1 ≤ m.bandRows.toNat

/-- The first `w ≤ 4096 - i` bytes of the window are the frame's. -/
theorem field_take (f : Frame) (i : Nat) (hi : i + 4 ≤ CONTROL_WINDOW) :
    OpenCDR.IR.field (f.take CONTROL_WINDOW) i 4 = OpenCDR.IR.field f i 4 := by
  unfold OpenCDR.IR.field
  rw [List.drop_take, List.take_take]
  congr 2
  simp only [CONTROL_WINDOW] at *
  omega

/-- The tag and body-length words of an admitted frame, read from its window. -/
theorem window_words (f : Frame) (h8 : 8 ≤ f.length) :
    u32At (f.take CONTROL_WINDOW) 0 = some (UInt64.ofNat (OpenCDR.IR.field f 0 4)) ∧
    u32At (f.take CONTROL_WINDOW) 4 = some (UInt64.ofNat (OpenCDR.IR.field f 4 4)) := by
  have hl : 8 ≤ (f.take CONTROL_WINDOW).length := by
    rw [List.length_take]; unfold CONTROL_WINDOW; omega
  constructor
  · rw [u32At_field _ 0 (by decide) (by show 0 + 4 ≤ _; omega)]
    exact congrArg (fun x => some (UInt64.ofNat x)) (field_take f 0 (by decide))
  · rw [u32At_field _ 4 (by decide) (by show 4 + 4 ≤ _; omega)]
    exact congrArg (fun x => some (UInt64.ofNat x)) (field_take f 4 (by decide))

/-- The verifier's band height: `min(bandRows, rowsLeft)`. -/
theorem rowsW_toNat (m : Machine) :
    (if leW m.bandRows m.rowsLeft = true then m.bandRows else m.rowsLeft).toNat =
      min m.bandRows.toNat m.rowsLeft.toNat := by
  by_cases h : m.bandRows.toNat ≤ m.rowsLeft.toNat
  · have e : leW m.bandRows m.rowsLeft = true := (leW_iff _ _).mpr h
    simp only [e, ↓reduceIte]; omega
  · have e : leW m.bandRows m.rowsLeft = false := by
      cases e : leW m.bandRows m.rowsLeft
      · rfl
      · exact absurd ((leW_iff _ _).mp e) h
    simp only [e, Bool.false_eq_true, ↓reduceIte]; omega

/-- The verifier's next machine after a band is `rowsNext`. -/
theorem rows_next_eq (m : Machine) (hb : 1 ≤ m.bandRows.toNat) :
    (if m.rowsLeft - (if leW m.bandRows m.rowsLeft = true then m.bandRows else m.rowsLeft) = 0
      then afterFrame { m with rowsLeft := 0 }
      else { m with rowsLeft := m.rowsLeft - (if leW m.bandRows m.rowsLeft = true then m.bandRows else m.rowsLeft) })
      = rowsNext m := by
  unfold rowsNext
  by_cases h : m.bandRows.toNat ≤ m.rowsLeft.toNat
  · have hw : leW m.bandRows m.rowsLeft = true := (leW_iff _ _).mpr h
    have hs : (m.rowsLeft - m.bandRows).toNat = m.rowsLeft.toNat - m.bandRows.toNat := toNat_sub_of_le' _ _ h
    simp only [hw, ↓reduceIte]
    by_cases he : m.rowsLeft.toNat ≤ m.bandRows.toNat
    · have hz : m.rowsLeft - m.bandRows = 0 := UInt64.toNat_inj.mp (by rw [hs]; show _ = 0; omega)
      simp [hz, he]
    · have hz : ¬ m.rowsLeft - m.bandRows = 0 := fun e => by
        have := congrArg UInt64.toNat e; rw [hs] at this; exact he (by simp at this; omega)
      have hv : m.rowsLeft - m.bandRows = UInt64.ofNat (m.rowsLeft.toNat - m.bandRows.toNat) :=
        UInt64.toNat_inj.mp (by rw [hs, toNat_ofNat_lt' _ (by have := m.rowsLeft.toNat_lt; omega)])
      simp only [hz, he, ↓reduceIte]
      rw [hv]
  · have hw : leW m.bandRows m.rowsLeft = false := by
      cases e : leW m.bandRows m.rowsLeft
      · rfl
      · exact absurd ((leW_iff _ _).mp e) h
    simp [hw, show m.rowsLeft.toNat ≤ m.bandRows.toNat by omega]

/-- **The `Rows` step.** On a machine in phase `Rows` with rows still to come, an admitted frame steps iff it is
`frame TAG_ROWS b` with `b.length = min(bandRows, rowsLeft) · rowBytes`, and the machine becomes `rowsNext m`. Rules
out a band of another length or tag, and a band after the picture's last row; the samples are free. -/
theorem rows_step (c : StepCtx) (m : Machine) (f : Frame) (hm : RowsIn m) (ha : hostAdmits f = true)
    (m' : Machine) :
    stepMachine c.L c.p m (UInt64.ofNat f.length) (f.take CONTROL_WINDOW) = some m' ↔
      ∃ b, f = frame TAG_ROWS b ∧ b.length = min m.bandRows.toNat m.rowsLeft.toNat * m.rowBytes.toNat ∧
        m' = rowsNext m := by
  obtain ⟨hph, hfit, hr1, hb1⟩ := hm
  obtain ⟨h8, hmax⟩ := admits_bounds f ha
  have hBB : BAND_BYTES = 524288 := rfl
  obtain ⟨w0, w4⟩ := window_words f h8
  have hR : decide (m.phase = phaseRows) = true := by rw [hph]; decide
  have hF0 := field4_lt' f 0
  have hF4 := field4_lt' f 4
  have hlenW : (UInt64.ofNat f.length).toNat = f.length := toNat_ofNat_lt' _ (by omega)
  have hF4W : (UInt64.ofNat (OpenCDR.IR.field f 4 4)).toNat = OpenCDR.IR.field f 4 4 := toNat_ofNat_lt' _ (by omega)
  have hF0W : (UInt64.ofNat (OpenCDR.IR.field f 0 4)).toNat = OpenCDR.IR.field f 0 4 := toNat_ofNat_lt' _ (by omega)
  have hsum : (UInt64.ofNat (OpenCDR.IR.field f 4 4) + 8).toNat = OpenCDR.IR.field f 4 4 + 8 := by
    rw [toNat_add_small _ _ (by rw [hF4W]; show _ + 8 < _; omega), hF4W]; rfl
  have hrows := rowsW_toNat m
  have hprod : ((if leW m.bandRows m.rowsLeft = true then m.bandRows else m.rowsLeft) * m.rowBytes).toNat =
      min m.bandRows.toNat m.rowsLeft.toNat * m.rowBytes.toNat := by
    rw [UInt64.toNat_mul, hrows, Nat.mod_eq_of_lt]
    have h1 : min m.bandRows.toNat m.rowsLeft.toNat < 2 ^ 32 := by have := hfit.bandRows; omega
    have h2 := hfit.rowBytes
    calc min m.bandRows.toNat m.rowsLeft.toNat * m.rowBytes.toNat
        < 2 ^ 32 * 2 ^ 32 := Nat.mul_lt_mul'' h1 h2
      _ = 2 ^ 64 := by decide
  unfold stepMachine
  simp only [w0, w4, some_bind_eq, hR, ↓reduceIte, rowsStep, need_bind_some_iff, Bool.and_eq_true,
    decide_eq_true_eq, pure_some_eq, Option.some.injEq]
  rw [rows_next_eq m hb1]
  constructor
  · rintro ⟨hlen, htag, ⟨-, hbl⟩, rfl⟩
    have hl := congrArg UInt64.toNat hlen
    rw [hsum, hlenW] at hl
    have ht := congrArg UInt64.toNat htag
    rw [hF0W] at ht
    have hb := congrArg UInt64.toNat hbl
    rw [hF4W, hprod] at hb
    have hdrop : (f.drop 8).length = OpenCDR.IR.field f 4 4 := by rw [List.length_drop]; omega
    have hfe := frame_split f h8 hdrop
    rw [show OpenCDR.IR.field f 0 4 = TAG_ROWS from ht] at hfe
    exact ⟨f.drop 8, hfe, by rw [hdrop, hb], rfl⟩
  · rintro ⟨b, rfl, hbl, rfl⟩
    have hbl32 : b.length < 4294967296 := by rw [length_frame] at hmax; omega
    rw [field_frame_tag _ _ (by decide), field_frame_len _ _ hbl32, length_frame]
    refine ⟨?_, rfl, ⟨?_, ?_⟩, rfl⟩
    · apply UInt64.toNat_inj.mp
      rw [toNat_add_small _ _ (by rw [toNat_ofNat_lt' _ (by omega)]; show _ + 8 < _; omega),
        toNat_ofNat_lt' _ (by omega), toNat_ofNat_lt' _ (by omega)]
      show b.length + 8 = 8 + b.length; omega
    · intro h0
      have := congrArg UInt64.toNat h0
      rw [hrows] at this
      exact absurd this (by show _ ≠ 0; omega)
    · apply UInt64.toNat_inj.mp
      rw [toNat_ofNat_lt' _ (by omega), hprod, hbl]

/-! ## The bands of one picture -/

/-- The body lengths of the bands still to come, from `r` rows left (`k` is fuel, at least `r`). -/
def bandsFrom (br rb : Nat) : Nat → Nat → List Nat
  | 0, _ => []
  | k + 1, r => if r = 0 then [] else min br r * rb :: bandsFrom br rb k (r - min br r)

theorem bandsFrom_zero (br rb k : Nat) : bandsFrom br rb k 0 = [] := by
  cases k <;> rfl

/-- The fitting widths survive the picture's end (`afterFrame` writes the phase and zero rows left). -/
theorem fits_afterFrame (m : Machine) (h : Fits m) : Fits (afterFrame { m with rowsLeft := 0 }) := by
  have z : (0 : UInt64).toNat < 2 ^ 32 := by decide
  unfold afterFrame
  split
  · exact ⟨h.1, h.2, h.3, h.4, h.5, z, h.7, h.8, h.9, h.10, h.11, h.12⟩
  · split
    · exact ⟨h.1, h.2, h.3, h.4, h.5, z, h.7, h.8, h.9, h.10, h.11, h.12⟩
    · exact ⟨h.1, h.2, h.3, h.4, h.5, z, h.7, h.8, h.9, h.10, h.11, h.12⟩

/-- A `Rows` frame of a band that fits `BAND_BYTES` is admitted by the host. -/
theorem rows_admitted (b : List UInt8) (h : b.length ≤ BAND_BYTES) : hostAdmits (frame TAG_ROWS b) = true := by
  simp only [hostAdmits, length_frame, MAX_FRAME_BYTES, FRAME_HEADER, Bool.and_eq_true, decide_eq_true_eq]
  omega

/-- **The bands of a picture, from `r` rows left.** On a machine in phase `Rows` whose bands fit `BAND_BYTES`, the
run accepts `fs` iff `fs` starts with `Rows` frames of the lengths `bandsFrom bandRows rowBytes k r` and the run
accepts the rest from the picture's end. Rules out a missing, extra, short or long band. -/
theorem bands_iff (c : StepCtx) (k : Nat) :
    ∀ (m : Machine) (fs : List Frame), RowsIn m → m.bandRows.toNat * m.rowBytes.toNat ≤ BAND_BYTES →
      m.rowsLeft.toNat ≤ k →
      (accM c.L c.p m fs ↔ ∃ (bs : List (List UInt8)) (rest : List Frame), fs = bs.map (frame TAG_ROWS) ++ rest ∧
        bs.map List.length = bandsFrom m.bandRows.toNat m.rowBytes.toNat k m.rowsLeft.toNat ∧
        accM c.L c.p (afterFrame { m with rowsLeft := 0 }) rest) := by
  induction k with
  | zero => intro m _ hm _ hk; have := hm.rows; omega
  | succ k ih =>
    intro m fs hm hfit hk
    have hr0 : m.rowsLeft.toNat ≠ 0 := by have := hm.rows; omega
    simp only [bandsFrom, hr0, ↓reduceIte]
    cases fs with
    | nil =>
      simp only [accM, hm.phase]
      constructor
      · intro h; exact absurd h (by decide)
      · rintro ⟨bs, rest, he, hl, -⟩
        cases bs with
        | nil => simp at hl
        | cons _ _ => simp at he
    | cons f fs =>
      rw [accM_cons]
      have hmin : min m.bandRows.toNat m.rowsLeft.toNat * m.rowBytes.toNat ≤ BAND_BYTES :=
        Nat.le_trans (Nat.mul_le_mul_right _ (Nat.min_le_left _ _)) hfit
      by_cases hlast : m.rowsLeft.toNat ≤ m.bandRows.toNat
      · have hnext : rowsNext m = afterFrame { m with rowsLeft := 0 } := by simp [rowsNext, hlast]
        have hz : m.rowsLeft.toNat - min m.bandRows.toNat m.rowsLeft.toNat = 0 := by omega
        rw [hz, bandsFrom_zero]
        constructor
        · rintro ⟨ha, m', hs, hacc⟩
          obtain ⟨b, rfl, hbl, rfl⟩ := (rows_step c m f hm ha m').mp hs
          rw [hnext, unpack_pack _ (fits_afterFrame m hm.fits)] at hacc
          exact ⟨[b], fs, rfl, by simp [hbl], hacc⟩
        · rintro ⟨bs, rest, he, hl, hacc⟩
          cases bs with
          | nil => simp at hl
          | cons b bs =>
            cases bs with
            | cons _ _ => simp at hl
            | nil =>
            simp only [List.map_cons, List.map_nil, List.cons.injEq, and_true] at hl
            simp only [List.map_cons, List.map_nil, List.cons_append, List.nil_append, List.cons.injEq] at he
            obtain ⟨rfl, rfl⟩ := he
            refine ⟨rows_admitted b (by omega), _, (rows_step c m _ hm (rows_admitted b (by omega)) _).mpr
              ⟨b, rfl, hl, rfl⟩, ?_⟩
            rw [hnext, unpack_pack _ (fits_afterFrame m hm.fits)]
            exact hacc
      · have hmn : min m.bandRows.toNat m.rowsLeft.toNat = m.bandRows.toNat := by omega
        let m2 : Machine := { m with rowsLeft := UInt64.ofNat (m.rowsLeft.toNat - m.bandRows.toNat) }
        have hnext : rowsNext m = m2 := by simp [rowsNext, hlast, m2]
        have hm2r : m2.rowsLeft.toNat = m.rowsLeft.toNat - m.bandRows.toNat :=
          toNat_ofNat_lt' _ (by have := m.rowsLeft.toNat_lt; omega)
        have hf2 : Fits m2 := ⟨hm.fits.1, hm.fits.2, hm.fits.3, hm.fits.4, hm.fits.5,
          by show m2.rowsLeft.toNat < _; rw [hm2r]; have := hm.fits.6; omega,
          hm.fits.7, hm.fits.8, hm.fits.9, hm.fits.10, hm.fits.11, hm.fits.12⟩
        have hr2 : RowsIn m2 := ⟨hm.phase, hf2, by rw [hm2r]; omega, hm.band⟩
        have hk2 : m2.rowsLeft.toNat ≤ k := by rw [hm2r]; have := hm.band; omega
        have hih := fun fs' => ih m2 fs' hr2 hfit hk2
        have hafter : afterFrame { m2 with rowsLeft := 0 } = afterFrame { m with rowsLeft := 0 } := rfl
        rw [hmn]
        constructor
        · rintro ⟨ha, m', hs, hacc⟩
          obtain ⟨b, rfl, hbl, rfl⟩ := (rows_step c m f hm ha m').mp hs
          rw [hnext, unpack_pack _ hf2, hih, hafter] at hacc
          obtain ⟨bs, rest, rfl, hl, hacc⟩ := hacc
          refine ⟨b :: bs, rest, rfl, ?_, hacc⟩
          simp only [List.map_cons, hbl, hmn, List.cons.injEq, true_and]
          rw [hl, hm2r]
        · rintro ⟨bs, rest, he, hl, hacc⟩
          cases bs with
          | nil => simp at hl
          | cons b bs =>
            simp only [List.map_cons, List.cons.injEq] at hl
            simp only [List.map_cons, List.cons_append, List.cons.injEq] at he
            obtain ⟨rfl, rfl⟩ := he
            obtain ⟨hbl, hl⟩ := hl
            have hadm := rows_admitted b (by rw [hbl]; omega)
            refine ⟨hadm, m2, (rows_step c m _ hm hadm _).mpr ⟨b, rfl, by rw [hbl, hmn], hnext.symm⟩, ?_⟩
            rw [unpack_pack _ hf2, hih, hafter]
            exact ⟨bs, rest, rfl, by rw [hl, hm2r], hacc⟩

/-! ## The spec's band lengths -/

theorem bandsFrom_range (br rb h : Nat) (hb : 1 ≤ br) :
    ∀ (n i k : Nat), (h - i * br + br - 1) / br = n → h - i * br ≤ k →
      (List.range' i n).map (fun j => min br (h - j * br) * rb) = bandsFrom br rb k (h - i * br) := by
  intro n
  induction n with
  | zero =>
    intro i k hn _
    have : h - i * br = 0 := by
      rcases Nat.eq_zero_or_pos (h - i * br) with h0 | hpos
      · exact h0
      · have := (Nat.div_eq_zero_iff_lt (by omega)).mp hn; omega
    rw [this, bandsFrom_zero]; rfl
  | succ n ih =>
    intro i k hn hk
    have hlo := (Nat.le_div_iff_mul_le (by omega : 0 < br)).mp (by omega : n + 1 ≤ (h - i * br + br - 1) / br)
    have hhi := (Nat.div_lt_iff_lt_mul (by omega : 0 < br)).mp (by omega : (h - i * br + br - 1) / br < n + 1 + 1)
    have hsm : (n + 1) * br = n * br + br := Nat.succ_mul n br
    have hsm2 : (n + 1 + 1) * br = n * br + br + br := by rw [Nat.succ_mul, hsm]
    rw [hsm] at hlo; rw [hsm2] at hhi
    have hi1 : (i + 1) * br = i * br + br := Nat.succ_mul i br
    have hr : 1 ≤ h - i * br := by omega
    obtain ⟨k', rfl⟩ : ∃ k', k = k' + 1 := ⟨k - 1, by omega⟩
    have hnext : h - i * br - min br (h - i * br) = h - (i + 1) * br := by rw [hi1]; omega
    simp only [List.range'_succ, List.map_cons, bandsFrom, show h - i * br ≠ 0 by omega, ↓reduceIte]
    rw [hnext, ih (i + 1) k' ?_ (by rw [hi1]; omega)]
    rw [hi1]
    apply Nat.div_eq_of_lt_le
    · omega
    · rw [Nat.succ_mul]; omega

/-- **The spec's band lengths are the machine's.** `bandLengths w h l`, the body lengths of a picture's `Rows`
frames, is `bandsFrom` from `h` rows left with the page's band rows and row bytes. Rules out a band count or a
last-band length that differs between the verifier and the spec. -/
theorem bandLengths_eq (w h : Nat) (l : Layout) :
    bandLengths w h l = bandsFrom (bandRows w l) (rowBytes w l) h h := by
  have hb : 1 ≤ bandRows w l := by unfold bandRows; omega
  have := bandsFrom_range (bandRows w l) (rowBytes w l) h hb (bandCount w h l) 0 h
    (by simp [bandCount]) (by simp)
  simpa [bandLengths, List.range_eq_range'] using this

end OpenCDR.IR.Proofs.Sim
