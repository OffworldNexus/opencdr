import OpenCDR.IR.Proofs.Sim.Metas
import OpenCDR.IR.Proofs.Sim.StepHeaderMachine
import OpenCDR.IR.Proofs.Canonical

/-!
# Pages after the header (#87, T1/T2 layer 3)

* `pageOk_iff`: the spec's `pageOk` is the header part the header steps check (`layoutAdmitted`, `pageFieldsOk`)
  and the pictures (`animFrameOk` for each, as many as the frame count);
* `page_anims`: from the first picture of a page, the run accepts iff the stream starts with the page's pictures and
  accepts the rest from the page's end;
* `laterPages_iff`: from a page boundary after the first page, the run accepts iff the stream is `laterFrames qs` for
  as many pages as are still declared, each `pageOk` and of the document's layout.

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier OpenCDR.IR.Proofs

/-! ## The spec's page check, split -/

/-- A layout the parameters admit carries the parameters' colour space (the policy's layout, or its alpha twin at the
same depth; risk S5). -/
theorem colorFits_admitted (T : Text.Tables) (p : Params) (hok : p.ok (Profile.v1 T) = true) (code : Nat)
    (ha : layoutAdmitted p code = true) : (Profile.v1 T).colorFits p.colorSpace code = true := by
  unfold Params.ok at hok
  simp only [Bool.and_eq_true, decide_eq_true_eq, Bool.or_eq_true, Bool.not_eq_true'] at hok
  obtain ⟨⟨⟨⟨⟨⟨⟨⟨-, -⟩, -⟩, hcf⟩, htw⟩, hl⟩, -⟩, -⟩, -⟩ := hok
  unfold layoutAdmitted at ha
  simp only [Bool.or_eq_true, beq_iff_eq, Bool.and_eq_true] at ha
  rcases ha with rfl | ⟨htrue, rfl⟩
  · exact hcf
  · rcases htw with hf | htw
    · rw [hf] at htrue; cases htrue
    · have h15 := (spec_alphaTwin T p.layout hl).mp htw
      have hc := (spec_colorFits T _ _).mp hcf
      exact (spec_colorFits T _ _).mpr ⟨hc.1, by omega, by omega⟩

/-- A page whose colour fits has a layout of the table. -/
theorem lookup_of_fields (T : Text.Tables) (p : Params) (pg : Page) (h : pageFieldsOk T p pg) :
    ∃ l, layoutsV1.lookup pg.layout = some l := by
  have hc := (spec_colorFits T _ _).mp h.2.1
  exact Option.isSome_iff_exists.mp ((layouts_isSome pg.layout).mpr hc.2)

/-- **The spec's page check, split** into the header part the header steps check and the pictures. Rules out a page
check that differs from the conjunction of the header and picture checks the machine makes. -/
theorem pageOk_iff (T : Text.Tables) (p : Params) (hok : p.ok (Profile.v1 T) = true) (pg : Page) :
    pageOk (Profile.v1 T) p pg = true ↔ layoutAdmitted p pg.layout = true ∧ pageFieldsOk T p pg ∧
      ∃ l, layoutsV1.lookup pg.layout = some l ∧ pg.frames.length = pg.frameCount ∧
        ∀ a ∈ pg.frames, animFrameOk (pg.frameCount == 1) pg.width pg.height l a = true := by
  unfold pageOk
  cases hl : (Profile.v1 T).layouts.lookup pg.layout with
  | none =>
    have hl' : layoutsV1.lookup pg.layout = none := hl
    simp only [Bool.false_eq_true, false_iff, not_and]
    intro _ hf
    obtain ⟨l, hl2⟩ := lookup_of_fields T p pg hf
    rw [hl'] at hl2; cases hl2
  | some l =>
    have hl' : layoutsV1.lookup pg.layout = some l := hl
    simp only [Bool.and_eq_true, beq_iff_eq, decide_eq_true_eq, Bool.or_eq_true, List.all_eq_true]
    unfold pageFieldsOk
    constructor
    · rintro ⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨hadm, hcs⟩, hw1⟩, hw2⟩, hh1⟩, hh2⟩, hpx⟩, hf1⟩, hf2⟩, hanim⟩, hloop⟩, hlen⟩, hall⟩
      refine ⟨hadm, ⟨hcs, ?_, hw1, hw2, hh1, hh2, hpx, hf1, hf2, hanim, ?_⟩, l, hl', hlen, hall⟩
      · rw [hcs]; exact colorFits_admitted T p hok _ hadm
      · by_cases h1 : pg.frameCount = 1
        · simp only [h1, ↓reduceIte, beq_iff_eq] at hloop ⊢; exact hloop
        · simp only [h1, ↓reduceIte, decide_eq_true_eq] at hloop ⊢; exact hloop
    · rintro ⟨hadm, ⟨hcs, -, hw1, hw2, hh1, hh2, hpx, hf1, hf2, hanim, hloop⟩, l', hl2, hlen, hall⟩
      rw [hl'] at hl2; cases hl2
      refine ⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨⟨hadm, hcs⟩, hw1⟩, hw2⟩, hh1⟩, hh2⟩, hpx⟩, hf1⟩, hf2⟩, hanim⟩, ?_⟩, hlen⟩, hall⟩
      by_cases h1 : pg.frameCount = 1
      · simp only [h1, ↓reduceIte] at hloop
        simp [h1, hloop]
      · simp only [h1, ↓reduceIte] at hloop
        simp [h1, hloop]

/-! ## A page's pictures -/

/-- The spec's bytes per pixel of a layout of the table. -/
theorem specBpp_of (code : Nat) (l : Layout) (h : layoutsV1.lookup code = some l) :
    specBpp code = l.bytesPerPixel := by
  unfold specBpp; rw [h]

theorem bpp_bounds (l : Layout) : 1 ≤ l.bytesPerPixel ∧ l.bytesPerPixel ≤ 8 := by
  obtain ⟨c, d⟩ := l
  cases c <;> cases d <;> decide

/-- The bounds of a page the header checks admit (sides at most `MAX_SIDE`, a layout of the table). -/
structure PageBounds (pg : Page) : Prop where
  width : 1 ≤ pg.width ∧ pg.width ≤ 65535
  height : 1 ≤ pg.height ∧ pg.height ≤ 65535
  fc : 1 ≤ pg.frameCount ∧ pg.frameCount < 2 ^ 32
  layout : 1 ≤ pg.layout ∧ pg.layout ≤ 8

/-- A machine at the first picture of page `pg` (what the header leaves, after the metadata on the first page). -/
structure PageIn (m : Machine) (pg : Page) : Prop where
  phase : m.phase = phaseStart
  fits : Fits m
  framesDone : m.framesDone.toNat = 0
  frameCount : m.frameCount.toNat = pg.frameCount
  height : m.height.toNat = pg.height
  rowB : m.rowBytes.toNat = pg.width * specBpp pg.layout
  bandR : m.bandRows.toNat = max 1 (524288 / (pg.width * specBpp pg.layout))
  bounds : PageBounds pg

/-- **A page's pictures.** From the first picture of a page of the table's layout `l`, the run accepts iff the stream
starts with `frameCount` pictures that `animFrameOk` accepts and the run accepts the rest from the page's end. -/
theorem page_anims (c : StepCtx) (m : Machine) (pg : Page) (l : Layout) (hl : layoutsV1.lookup pg.layout = some l)
    (hm : PageIn m pg) (fs : List Frame) :
    accM c.L c.p m fs ↔ ∃ (as : List AnimFrame) (rest : List Frame), fs = (as.map animFrames).flatten ++ rest ∧
      as.length = pg.frameCount ∧
      (∀ a ∈ as, animFrameOk (pg.frameCount == 1) pg.width pg.height l a = true) ∧ accM c.L c.p (pageEnd m) rest := by
  have hbpp := specBpp_of _ _ hl
  obtain ⟨hb1, hb8⟩ := bpp_bounds l
  have hrb1 : 1 ≤ pg.width * l.bytesPerPixel := Nat.mul_pos hm.bounds.width.1 hb1
  have hrb2 : pg.width * l.bytesPerPixel ≤ 65535 * 8 := Nat.mul_le_mul hm.bounds.width.2 hb8
  have hq : 1 ≤ 524288 / (pg.width * l.bytesPerPixel) :=
    (Nat.le_div_iff_mul_le (by omega)).mpr (by omega)
  have hfit : OpenCDR.IR.bandRows pg.width l * OpenCDR.IR.rowBytes pg.width l ≤ BAND_BYTES := by
    unfold OpenCDR.IR.bandRows OpenCDR.IR.rowBytes BAND_BYTES
    rw [Nat.max_eq_right hq]
    exact Nat.div_mul_le_self _ _
  have ha : AnimIn m pg.width pg.height l :=
    ⟨hm.phase, hm.fits, hm.height, hm.bounds.height.1, by rw [hm.rowB, hbpp]; rfl,
      by rw [hm.bandR, hbpp]; rfl, hfit, by rw [hm.framesDone, hm.frameCount]; exact hm.bounds.fc.1⟩
  rw [anims_iff c pg.width pg.height l (pg.frameCount - 1) m fs ha
    (by rw [hm.framesDone, hm.frameCount]; have := hm.bounds.fc.1; omega), hm.frameCount]
  constructor
  · rintro ⟨as, rest, h1, h2, h3, h4⟩; exact ⟨as, rest, h1, by have := hm.bounds.fc.1; omega, h3, h4⟩
  · rintro ⟨as, rest, h1, h2, h3, h4⟩; exact ⟨as, rest, h1, by have := hm.bounds.fc.1; omega, h3, h4⟩

/-! ## What a header leaves -/

theorem pageBounds_of (T : Text.Tables) (p : Params) (hok : p.ok (Profile.v1 T) = true) (pg : Page)
    (h : pageFieldsOk T p pg) : PageBounds pg := by
  obtain ⟨hW, hH, -⟩ := ok_bounds _ p hok
  obtain ⟨-, hcf, hw1, hw2, hh1, hh2, -, hf1, hf2, -⟩ := h
  have hc := (spec_colorFits T _ _).mp hcf
  exact ⟨⟨hw1, by omega⟩, ⟨hh1, by omega⟩, ⟨hf1, hf2⟩, hc.2⟩

/-- The row bytes and band rows of a page are words (below `2³²`). -/
theorem rb_bounds (pg : Page) (hb : PageBounds pg) :
    pg.width * specBpp pg.layout ≤ 65535 * 8 ∧ max 1 (524288 / (pg.width * specBpp pg.layout)) ≤ 524288 := by
  have hs := specBpp_le pg.layout (by have := hb.layout.2; omega)
  refine ⟨Nat.mul_le_mul hb.width.2 hs, ?_⟩
  have := Nat.div_le_self 524288 (pg.width * specBpp pg.layout)
  omega

/-- **What a header leaves fits the packed widths.** -/
theorem headerState_fits (m : Machine) (pg : Page) (mc pc : Nat) (first : Bool) (hm : Fits m) (hb : PageBounds pg)
    (hpd : m.pagesDone.toNat + 1 < 2 ^ 32) (hpc : pc < 2 ^ 32) (hmc : mc ≤ 14) :
    Fits (headerState m pg mc pc first) := by
  obtain ⟨h1, h2⟩ := rb_bounds pg hb
  have hpd' : (m.pagesDone + 1).toNat = m.pagesDone.toNat + 1 := toNat_add_small _ _ (by simp; omega)
  have t : ∀ x : Nat, x < 2 ^ 32 → (UInt64.ofNat x).toNat < 2 ^ 32 := fun x hx => by
    rw [toNat_ofNat_lt' _ (by omega)]; exact hx
  have z : (0 : UInt64).toNat < 2 ^ 8 := by decide
  have z32 : (0 : UInt64).toNat < 2 ^ 32 := by decide
  have z16 : (0 : UInt64).toNat < 2 ^ 16 := by decide
  refine ⟨by show (m.pagesDone + 1).toNat < _; rw [hpd']; exact hpd, ?_, z32, t _ hb.fc.2,
    t _ (by have := hb.height.2; omega), z32, t _ (by omega), t _ (by omega), ?_,
    by show (UInt64.ofNat mc).toNat < _; rw [toNat_ofNat_lt' _ (by omega)]; omega, z, z16⟩
  · cases first
    · exact hm.pageCount
    · exact t _ hpc
  · cases first
    · exact hm.layout
    · show (UInt64.ofNat pg.layout).toNat < _; rw [toNat_ofNat_lt' _ (by have := hb.layout.2; omega)]
      have := hb.layout.2; omega

/-- A machine at the first picture of `pg` is what the header wrote: the geometry fields are the page's. -/
structure SameGeom (m : Machine) (pg : Page) : Prop where
  fd : m.framesDone = 0
  fc : m.frameCount = UInt64.ofNat pg.frameCount
  h : m.height = UInt64.ofNat pg.height
  rb : m.rowBytes = UInt64.ofNat (pg.width * specBpp pg.layout)
  br : m.bandRows = UInt64.ofNat (max 1 (524288 / (pg.width * specBpp pg.layout)))

theorem pageIn_of (m : Machine) (pg : Page) (hb : PageBounds pg) (hph : m.phase = phaseStart) (hf : Fits m)
    (hg : SameGeom m pg) : PageIn m pg := by
  obtain ⟨h1, h2⟩ := rb_bounds pg hb
  refine ⟨hph, hf, by rw [hg.fd]; rfl, by rw [hg.fc, toNat_ofNat_lt' _ (by have := hb.fc.2; omega)],
    by rw [hg.h, toNat_ofNat_lt' _ (by have := hb.height.2; omega)], by rw [hg.rb, toNat_ofNat_lt' _ (by omega)],
    by rw [hg.br, toNat_ofNat_lt' _ (by omega)], hb⟩

/-! ## The pages after the first -/

/-- A page boundary after the first page: the next header while pages are still declared, `End` once all are in. -/
structure Between (m : Machine) (layout0 : Nat) : Prop where
  fits : Fits m
  phase : m.phase = if m.pagesDone.toNat < m.pageCount.toNat then phaseHeader else phaseEnd
  started : 1 ≤ m.pagesDone.toNat
  le : m.pagesDone.toNat ≤ m.pageCount.toNat
  layout : m.layout.toNat = layout0

/-- The page boundary a page's end reaches. -/
theorem between_pageEnd (m : Machine) (layout0 : Nat) (hf : Fits m) (h1 : 1 ≤ m.pagesDone.toNat)
    (hle : m.pagesDone.toNat ≤ m.pageCount.toNat) (hl : m.layout.toNat = layout0) : Between (pageEnd m) layout0 :=
  ⟨⟨hf.1, hf.2, hf.4, hf.4, hf.5, (by show (0 : UInt64).toNat < 2 ^ 32; decide), hf.7, hf.8, hf.9, hf.10, hf.11, hf.12⟩, rfl, h1, hle, hl⟩

/-- A header frame: admitted by the host and within the control window. -/
theorem header_admitted (pg : Page) (mc pc : Nat) :
    hostAdmits (headerFrame pg mc pc) = true ∧ (headerFrame pg mc pc).length ≤ CONTROL_WINDOW := by
  have hl := (headerFrame_facts pg mc pc).1
  exact ⟨admitted_of_window _ (by omega) (by rw [hl]; decide), by rw [hl]; decide⟩

/-- **The pages after the first.** From a page boundary with `n` pages still declared, the run accepts iff the stream
is `laterFrames qs` for `n` pages, each `pageOk` and of the document's layout. Rules out a missing or extra page, a
later page of another layout, and a stream that does not end with `End`. -/
theorem laterPages_iff (c : StepCtx) (hok : (paramsOfV c.p).ok (Profile.v1 c.T) = true) (layout0 : Nat)
    (hadm : layoutAdmitted (paramsOfV c.p) layout0 = true) (n : Nat) :
    ∀ (m : Machine) (fs : List Frame), Between m layout0 → m.pageCount.toNat - m.pagesDone.toNat = n →
      (accM c.L c.p m fs ↔ ∃ qs : List Page, fs = laterFrames qs ∧ qs.length = n ∧
        ∀ q ∈ qs, pageOk (Profile.v1 c.T) (paramsOfV c.p) q = true ∧ q.layout = layout0) := by
  induction n with
  | zero =>
    intro m fs hm hn
    have hph : m.phase = phaseEnd := by rw [hm.phase]; simp only [show ¬ m.pagesDone.toNat < m.pageCount.toNat by
      omega, ↓reduceIte]
    have hpc : m.pagesDone = m.pageCount := UInt64.toNat_inj.mp (by have := hm.le; omega)
    rw [end_iff c m hph hpc hm.fits]
    constructor
    · rintro rfl; exact ⟨[], rfl, rfl, by simp⟩
    · rintro ⟨qs, rfl, hl, -⟩
      rw [List.length_eq_zero_iff] at hl; subst hl; rfl
  | succ n ih =>
    intro m fs hm hn
    have hph : m.phase = phaseHeader := by rw [hm.phase]; simp only [show m.pagesDone.toNat < m.pageCount.toNat by
      omega, ↓reduceIte]
    have hr : m.phase ≠ phaseRows := by rw [hph]; decide
    have hp0 : m.pagesDone ≠ 0 := fun h => by have := hm.started; rw [h] at this; exact absurd this (by decide)
    have hpd : m.pagesDone.toNat + 1 < 2 ^ 32 := by have := hm.fits.pageCount; omega
    -- the page boundary after a later page
    have hnext : ∀ (pg : Page), headerLaterOk c.T (paramsOfV c.p) m.layout.toNat pg →
        Fits (headerState m pg 0 0 false) ∧ Between (pageEnd (headerState m pg 0 0 false)) layout0 ∧
        (pageEnd (headerState m pg 0 0 false)).pageCount.toNat -
          (pageEnd (headerState m pg 0 0 false)).pagesDone.toNat = n := by
      intro pg hlo
      have hb := pageBounds_of c.T _ hok pg hlo.2
      have hfit := headerState_fits m pg 0 0 false hm.fits hb hpd (by decide) (by decide)
      have hpd' : (m.pagesDone + 1).toNat = m.pagesDone.toNat + 1 := toNat_add_small _ _ (by simp; omega)
      refine ⟨hfit, between_pageEnd _ _ hfit (by show 1 ≤ (m.pagesDone + 1).toNat; omega)
          (by show (m.pagesDone + 1).toNat ≤ m.pageCount.toNat; omega) (by show m.layout.toNat = _; exact hm.layout),
        by show m.pageCount.toNat - (m.pagesDone + 1).toNat = n; omega⟩
    -- the page a later header declares, and its pictures, from its frame on
    have hpage : ∀ (pg : Page), headerLaterOk c.T (paramsOfV c.p) m.layout.toNat pg → ∀ fs',
        accM c.L c.p (unpack (pack (headerState m pg 0 0 false))) fs' ↔
          ∃ (as : List AnimFrame) (rest : List Frame), fs' = (as.map animFrames).flatten ++ rest ∧
            pageOk (Profile.v1 c.T) (paramsOfV c.p) { pg with frames := as } = true ∧
            accM c.L c.p (pageEnd (headerState m pg 0 0 false)) rest := by
      intro pg hlo fs'
      have hb := pageBounds_of c.T _ hok pg hlo.2
      have hfit := (hnext pg hlo).1
      obtain ⟨l, hl⟩ := lookup_of_fields c.T _ pg hlo.2
      have hin := pageIn_of _ pg hb (by simp [headerState]) hfit ⟨rfl, rfl, rfl, rfl, rfl⟩
      rw [unpack_pack _ hfit, page_anims c _ pg l hl hin]
      have hadm' : layoutAdmitted (paramsOfV c.p) pg.layout = true := by rw [hlo.1, hm.layout]; exact hadm
      constructor
      · rintro ⟨as, rest, rfl, hlen, hoks, hacc⟩
        exact ⟨as, rest, rfl, (pageOk_iff c.T _ hok _).mpr ⟨hadm', hlo.2, l, hl, hlen, hoks⟩, hacc⟩
      · rintro ⟨as, rest, rfl, hok', hacc⟩
        obtain ⟨-, -, l', hl', hlen, hoks⟩ := (pageOk_iff c.T _ hok _).mp hok'
        rw [hl] at hl'; cases hl'
        exact ⟨as, rest, rfl, hlen, hoks, hacc⟩
    cases fs with
    | nil =>
      simp only [accM, hph]
      constructor
      · intro h; exact absurd h (by decide)
      · rintro ⟨qs, he, hl, -⟩
        cases qs with
        | nil => simp at hl
        | cons q qs => simp [laterFrames, pageFrames] at he
    | cons f fs =>
      rw [accM_cons]
      constructor
      · rintro ⟨ha, m', hs, hacc⟩
        obtain ⟨hl, hs⟩ := (ctrl_step c m f hr ha m').mp hs
        obtain ⟨pg, rfl, hlo, rfl⟩ := (header_later_step c m f ⟨hph, hl⟩ hp0 m').mp hs
        obtain ⟨as, rest, rfl, hpok, hacc⟩ := (hpage pg hlo fs).mp hacc
        obtain ⟨-, hbt, hcnt⟩ := hnext pg hlo
        obtain ⟨qs, rfl, hql, hqs⟩ := (ih _ rest hbt hcnt).mp hacc
        refine ⟨{ pg with frames := as } :: qs, ?_, by simp [hql], ?_⟩
        · simp [laterFrames, pageFrames, headerFrame]
        · intro q hq
          simp only [List.mem_cons] at hq
          rcases hq with rfl | hq
          · exact ⟨hpok, by rw [hlo.1, hm.layout]⟩
          · exact hqs q hq
      · rintro ⟨qs, he, hl, hqs⟩
        cases qs with
        | nil => simp at hl
        | cons q qs =>
          simp only [laterFrames, pageFrames, List.map_cons, List.flatten_cons, List.cons_append,
            List.nil_append, List.cons.injEq, List.append_assoc] at he
          obtain ⟨rfl, rfl⟩ := he
          obtain ⟨hqok, hql⟩ := hqs q (by simp)
          obtain ⟨-, hqf, -⟩ := (pageOk_iff c.T _ hok _).mp hqok
          have hlo : headerLaterOk c.T (paramsOfV c.p) m.layout.toNat q := ⟨by rw [hql, hm.layout], hqf⟩
          obtain ⟨had, hwin⟩ := header_admitted q 0 0
          refine ⟨had, headerState m q 0 0 false, ?_, ?_⟩
          · rw [ctrl_step c m _ hr had]
            exact ⟨hwin, (header_later_step c m _ ⟨hph, hwin⟩ hp0 _).mpr ⟨q, rfl, hlo, rfl⟩⟩
          · obtain ⟨-, hbt, hcnt⟩ := hnext q hlo
            refine (hpage q hlo _).mpr ⟨q.frames, laterFrames qs, rfl, hqok, ?_⟩
            exact (ih _ _ hbt hcnt).mpr ⟨qs, rfl, by simpa using hl, fun x hx => hqs x (by simp [hx])⟩

end OpenCDR.IR.Proofs.Sim
