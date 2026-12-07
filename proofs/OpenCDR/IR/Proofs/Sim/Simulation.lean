import OpenCDR.IR.Proofs.Sim.Pages

/-!
# The document equivalence (#87, T1/T2 layer 3)

`doc_iff`: under parameters the spec accepts, the shipped verifier's run accepts a stream from the zero state iff the
stream is the serialisation of a document `docOk` accepts. T1 (`Sound`) is its forward direction and T2
(`Complete`) its backward one (`Certified.lean`).

The proof is a chain of segment iffs, each in continuation style: `Begin` (`begin_step`), the first header
(`header_first_step`), the metadata run (`metas_iff`), the first page's pictures (`page_anims`), and the later pages
with `End` (`laterPages_iff`).

Proof-only: the verifier's closure does not import this module.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier OpenCDR.IR.Proofs

/-- The zero machine (the host's initial state, unpacked) is in phase `Begin` with no page done, and fits. -/
theorem zero_facts : (unpack State.zero).phase = phaseBegin ∧ (unpack State.zero).pagesDone = 0 ∧
    Fits (unpack State.zero) :=
  ⟨by decide, by decide, ⟨by decide, by decide, by decide, by decide, by decide, by decide, by decide, by decide,
    by decide, by decide, by decide, by decide⟩⟩

/-- The machine after `Begin`. -/
def afterBegin : Machine := { unpack State.zero with phase := phaseHeader }

/-- The spec's metadata check, as the machine's: the mode admits metadata (or there is none), the fields ascend from
`0`, and each entry is accepted and kept. -/
theorem metaOk_iff (T : Text.Tables) (p : Params) (es : List MetaEntry) :
    metaOk (Profile.v1 T) p es = true ↔ (p.metaMode ≠ .none ∨ es = []) ∧ ascFrom 0 (es.map (·.field)) ∧
      ∀ e ∈ es, metaEntryOk T e = true ∧ fieldKept p e.field = true := by
  unfold metaOk
  simp only [Bool.and_eq_true, Bool.or_eq_true, bne_iff_ne, ne_eq, List.isEmpty_iff, List.all_eq_true]
  constructor
  · rintro ⟨⟨⟨hm, hasc⟩, hok⟩, hkept⟩
    have hpos : ∀ x ∈ es.map (·.field), 1 ≤ x := fun x hx => (entry_fields T es hok x hx).1
    exact ⟨hm, (strictlyAscending_iff _ hpos).mp hasc, fun e he => ⟨hok e he, hkept e he⟩⟩
  · rintro ⟨hm, hasc, hoks⟩
    have hpos : ∀ x ∈ es.map (·.field), 1 ≤ x :=
      fun x hx => (entry_fields T es (fun e he => (hoks e he).1) x hx).1
    exact ⟨⟨⟨hm, (strictlyAscending_iff _ hpos).mpr hasc⟩, fun e he => (hoks e he).1⟩, fun e he => (hoks e he).2⟩

/-- What the first page's header leaves, and what the rest of the document must be. -/
structure FirstIn (T : Text.Tables) (p : Params) (pg : Page) (mc pc : Nat) : Prop where
  ok : p.ok (Profile.v1 T) = true
  hdr : headerFirstOk T p pg mc pc

/-- **The first page's pictures and the later pages.** From the first picture of the first page, the run accepts iff
the stream is the page's pictures, then `laterFrames qs` for the `pc − 1` later pages. -/
theorem firstAnims_iff (c : StepCtx) (pg : Page) (mc pc : Nat) (hf : FirstIn c.T (paramsOfV c.p) pg mc pc)
    (m : Machine) (hin : PageIn m pg) (hm : m.pagesDone.toNat = 1 ∧ m.pageCount.toNat = pc ∧ m.layout.toNat = pg.layout)
    (fs : List Frame) :
    accM c.L c.p m fs ↔ ∃ (as : List AnimFrame) (qs : List Page), fs = (as.map animFrames).flatten ++ laterFrames qs ∧
      pageOk (Profile.v1 c.T) (paramsOfV c.p) { pg with frames := as } = true ∧ qs.length + 1 = pc ∧
      ∀ q ∈ qs, pageOk (Profile.v1 c.T) (paramsOfV c.p) q = true ∧ q.layout = pg.layout := by
  obtain ⟨hpc, -, -, -, hadm, hfields⟩ := hf.hdr
  have hpc' : 1 ≤ pc ∧ pc < 2 ^ 32 := by
    simp only [Profile.v1, Bool.and_eq_true, decide_eq_true_eq] at hpc; exact hpc
  obtain ⟨l, hl⟩ := lookup_of_fields c.T _ pg hfields
  have hbt : Between (pageEnd m) pg.layout :=
    between_pageEnd m pg.layout hin.fits (by omega) (by omega) hm.2.2
  rw [page_anims c m pg l hl hin]
  have hlater := fun rest => laterPages_iff c hf.ok pg.layout hadm (pc - 1) (pageEnd m) rest hbt
    (by show m.pageCount.toNat - m.pagesDone.toNat = _; omega)
  constructor
  · rintro ⟨as, rest, rfl, hlen, hoks, hacc⟩
    obtain ⟨qs, rfl, hql, hqs⟩ := (hlater rest).mp hacc
    exact ⟨as, qs, rfl, (pageOk_iff c.T _ hf.ok _).mpr ⟨hadm, hfields, l, hl, hlen, hoks⟩, by omega, hqs⟩
  · rintro ⟨as, qs, rfl, hpok, hql, hqs⟩
    obtain ⟨-, -, l', hl', hlen, hoks⟩ := (pageOk_iff c.T _ hf.ok _).mp hpok
    rw [hl] at hl'; cases hl'
    exact ⟨as, laterFrames qs, rfl, hlen, hoks, (hlater _).mpr ⟨qs, rfl, by omega, hqs⟩⟩

/-- **The first page.** After the first header of the declared counts `mc` and `pc`, the run accepts iff the stream
is the metadata (`mc` entries that `metaOk` accepts), the first page's pictures, then the later pages. -/
theorem firstPage_iff (c : MetaCtx) (pg : Page) (mc pc : Nat) (hf : FirstIn c.T (paramsOfV c.p) pg mc pc)
    (fs : List Frame) :
    accM c.L c.p (unpack (pack (headerState afterBegin pg mc pc true))) fs ↔
      ∃ (es : List MetaEntry) (as : List AnimFrame) (qs : List Page),
        fs = es.map metaFrame ++ ((as.map animFrames).flatten ++ laterFrames qs) ∧ es.length = mc ∧
        metaOk (Profile.v1 c.T) (paramsOfV c.p) es = true ∧
        pageOk (Profile.v1 c.T) (paramsOfV c.p) { pg with frames := as } = true ∧ qs.length + 1 = pc ∧
        ∀ q ∈ qs, pageOk (Profile.v1 c.T) (paramsOfV c.p) q = true ∧ q.layout = pg.layout := by
  obtain ⟨hpc, -, hmc, hmode, -, hfields⟩ := hf.hdr
  have hpc' : 1 ≤ pc ∧ pc < 2 ^ 32 := by
    simp only [Profile.v1, Bool.and_eq_true, decide_eq_true_eq] at hpc; exact hpc
  obtain ⟨hz0, hz1, hz2⟩ := zero_facts
  have hfa : Fits afterBegin := ⟨hz2.1, hz2.2, hz2.3, hz2.4, hz2.5, hz2.6, hz2.7, hz2.8, hz2.9, hz2.10, hz2.11, hz2.12⟩
  have hb := pageBounds_of c.T _ hf.ok pg hfields
  have hpd : afterBegin.pagesDone.toNat + 1 < 2 ^ 32 := by show (unpack State.zero).pagesDone.toNat + 1 < _; rw [hz1]; decide
  have hfit := headerState_fits afterBegin pg mc pc true hfa hb hpd hpc'.2 hmc
  have hgeo : (headerState afterBegin pg mc pc true).pagesDone.toNat = 1 ∧
      (headerState afterBegin pg mc pc true).pageCount.toNat = pc ∧
      (headerState afterBegin pg mc pc true).layout.toNat = pg.layout := by
    refine ⟨by show ((unpack State.zero).pagesDone + 1).toNat = 1; rw [hz1]; decide,
      toNat_ofNat_lt' _ (by omega), toNat_ofNat_lt' _ (by have := hb.layout.2; omega)⟩
  rw [unpack_pack _ hfit]
  by_cases h0 : mc = 0
  · subst h0
    have hin := pageIn_of _ pg hb (by simp [headerState]) hfit ⟨rfl, rfl, rfl, rfl, rfl⟩
    rw [firstAnims_iff c.toStepCtx pg 0 pc hf _ hin hgeo]
    constructor
    · rintro ⟨as, qs, rfl, hpok, hql, hqs⟩
      exact ⟨[], as, qs, rfl, rfl, by simp [metaOk, strictlyAscending], hpok, hql, hqs⟩
    · rintro ⟨es, as, qs, rfl, hl, -, hpok, hql, hqs⟩
      rw [List.length_eq_zero_iff] at hl; subst hl
      exact ⟨as, qs, rfl, hpok, hql, hqs⟩
  · have hmode' : (paramsOfV c.p).metaMode ≠ .none := hmode.resolve_left h0
    have hph : (headerState afterBegin pg mc pc true).phase = phaseMeta := by simp [headerState, h0]
    have hmcw : (UInt64.ofNat mc).toNat = mc := toNat_ofNat_lt' _ (by omega)
    have hrun : MetaRun (headerState afterBegin pg mc pc true) :=
      ⟨hph, hfit, by show (UInt64.ofNat mc).toNat ≤ 14; rw [hmcw]; exact hmc⟩
    have hcnt : (headerState afterBegin pg mc pc true).metaCount.toNat -
        (headerState afterBegin pg mc pc true).metaDone.toNat = (mc - 1) + 1 := by
      show (UInt64.ofNat mc).toNat - (0 : UInt64).toNat = _; rw [hmcw]; simp only [UInt64.reduceToNat]; omega
    have hlm : (headerState afterBegin pg mc pc true).lastMeta.toNat = 0 := rfl
    have hm3 : ∀ x, x < 15 → PageIn (metaEnd (headerState afterBegin pg mc pc true) x) pg := fun x hx => by
      refine pageIn_of _ pg hb rfl ⟨hfit.1, hfit.2, hfit.3, hfit.4, hfit.5, hfit.6, hfit.7, hfit.8, hfit.9, hfit.10,
        hfit.10, ?_⟩ ⟨rfl, rfl, rfl, rfl, rfl⟩
      show (UInt64.ofNat x).toNat < _; rw [toNat_ofNat_lt' _ (by omega)]; omega
    have hx : ∀ es : List MetaEntry, (∀ e ∈ es, metaEntryOk c.T e = true ∧ fieldKept (paramsOfV c.p) e.field = true) →
        lastField 0 es < 15 := fun es hoks =>
      lastField_lt 0 es (by decide) (fun e he => (metaEntryOk_field c.T e (hoks e he).1).2)
    rw [metas_iff c (mc - 1) _ fs hrun hcnt, hlm]
    constructor
    · rintro ⟨es, rest, rfl, hl, hasc, hoks, hacc⟩
      obtain ⟨as, qs, rfl, hpok, hql, hqs⟩ :=
        (firstAnims_iff c.toStepCtx pg mc pc hf _ (hm3 _ (hx es hoks)) hgeo rest).mp hacc
      exact ⟨es, as, qs, rfl, by omega, (metaOk_iff c.T _ es).mpr ⟨Or.inl hmode', hasc, hoks⟩, hpok, hql, hqs⟩
    · rintro ⟨es, as, qs, rfl, hl, hmo, hpok, hql, hqs⟩
      obtain ⟨-, hasc, hoks⟩ := (metaOk_iff c.T _ es).mp hmo
      exact ⟨es, _, rfl, by omega, hasc, hoks,
        (firstAnims_iff c.toStepCtx pg mc pc hf _ (hm3 _ (hx es hoks)) hgeo _).mpr ⟨as, qs, rfl, hpok, hql, hqs⟩⟩

/-- The serialisation of a document with a first page `pg` and later pages `qs`. -/
theorem serialise_cons (md : List MetaEntry) (pg : Page) (qs : List Page) :
    serialise ⟨md, pg :: qs⟩ = beginFrame :: headerFrame pg md.length (qs.length + 1) ::
      (md.map metaFrame ++ ((pg.frames.map animFrames).flatten ++ laterFrames qs)) := by
  simp [serialise, pageFrames, laterFrames]

/-- A document `docOk` accepts has valid parameters. -/
theorem docOk_ok (P : Profile) (p : Params) (d : Doc) (h : docOk P p d = true) : p.ok P = true := by
  unfold docOk at h
  simp only [Bool.and_eq_true] at h
  exact h.1.1.1.1.1.1

/-- `docOk` of a document with a first page, as its conjuncts. -/
theorem docOk_cons_iff (T : Text.Tables) (p : Params) (md : List MetaEntry) (pg : Page) (qs : List Page) :
    docOk (Profile.v1 T) p ⟨md, pg :: qs⟩ = true ↔ p.ok (Profile.v1 T) = true ∧
      (Profile.v1 T).pagesOk (qs.length + 1) = true ∧ (qs.length + 1 = 1 ∨ p.pages = true) ∧
      metaOk (Profile.v1 T) p md = true ∧ pageOk (Profile.v1 T) p pg = true ∧
      ∀ q ∈ qs, pageOk (Profile.v1 T) p q = true ∧ q.layout = pg.layout := by
  unfold docOk oneLayout
  simp only [List.isEmpty_cons, Bool.not_false, Bool.and_true, List.length_cons, Bool.and_eq_true,
    Bool.or_eq_true, beq_iff_eq, List.all_cons, List.all_eq_true]
  constructor
  · rintro ⟨⟨⟨⟨⟨hok, hpc⟩, hpg⟩, hmo⟩, hpk, hqk⟩, hly⟩
    exact ⟨hok, hpc, hpg, hmo, hpk, fun q hq => ⟨hqk q hq, by simpa using hly q hq⟩⟩
  · rintro ⟨hok, hpc, hpg, hmo, hpk, hqs⟩
    exact ⟨⟨⟨⟨⟨hok, hpc⟩, hpg⟩, hmo⟩, hpk, fun q hq => (hqs q hq).1⟩, fun q hq => by simpa using (hqs q hq).2⟩

/-- **The document equivalence.** Under parameters the spec accepts, the run from the zero machine accepts `fs` iff
`fs` is `serialise d` for a document `d` that `docOk` accepts. T1 and T2 are its two directions. Rules out every
stream the spec refuses (T1) and a verifier that refuses a stream the spec accepts (T2). -/
theorem doc_iff (c : MetaCtx) (hok : (paramsOfV c.p).ok (Profile.v1 c.T) = true) (fs : List Frame) :
    accM c.L c.p (unpack State.zero) fs ↔
      ∃ d, docOk (Profile.v1 c.T) (paramsOfV c.p) d = true ∧ serialise d = fs := by
  obtain ⟨hz0, hz1, hz2⟩ := zero_facts
  have hfa : Fits afterBegin := ⟨hz2.1, hz2.2, hz2.3, hz2.4, hz2.5, hz2.6, hz2.7, hz2.8, hz2.9, hz2.10, hz2.11, hz2.12⟩
  have hr0 : (unpack State.zero).phase ≠ phaseRows := by rw [hz0]; decide
  have hrB : afterBegin.phase ≠ phaseRows := by decide
  have hbeg : hostAdmits beginFrame = true ∧ beginFrame.length ≤ CONTROL_WINDOW :=
    ⟨admitted_of_window _ (by decide) (by decide), by decide⟩
  constructor
  · intro hacc
    cases fs with
    | nil => exact absurd (show (unpack State.zero).phase = phaseDone from hacc) (by rw [hz0]; decide)
    | cons f0 fs1 =>
      obtain ⟨ha, m', hs, hacc⟩ := (accM_cons _ _ _ _ _).mp hacc
      obtain ⟨hl, hs⟩ := (ctrl_step c.toStepCtx _ f0 hr0 ha m').mp hs
      obtain ⟨rfl, rfl⟩ := (begin_step c.toStepCtx _ f0 hz0 hl m').mp hs
      rw [show ({ unpack State.zero with phase := phaseHeader } : Machine) = afterBegin from rfl,
        unpack_pack _ hfa] at hacc
      cases fs1 with
      | nil => exact absurd (show afterBegin.phase = phaseDone from hacc) (by decide)
      | cons f1 fs2 =>
        obtain ⟨ha, m', hs, hacc⟩ := (accM_cons _ _ _ _ _).mp hacc
        obtain ⟨hl, hs⟩ := (ctrl_step c.toStepCtx _ f1 hrB ha m').mp hs
        obtain ⟨pg, mc, pc, rfl, hfo, rfl⟩ := (header_first_step c.toStepCtx afterBegin f1 ⟨rfl, hl⟩ hz1 m').mp hs
        obtain ⟨es, as, qs, rfl, hel, hmo, hpok, hql, hqs⟩ := (firstPage_iff c pg mc pc ⟨hok, hfo⟩ fs2).mp hacc
        obtain ⟨hpc, hpg, -⟩ := hfo
        refine ⟨⟨es, { pg with frames := as } :: qs⟩, (docOk_cons_iff c.T _ es _ qs).mpr
          ⟨hok, by rw [hql]; exact hpc, by rw [hql]; exact hpg, hmo, hpok, hqs⟩, ?_⟩
        rw [serialise_cons, hel, hql]
        rfl
  · rintro ⟨⟨md, pages⟩, hd, rfl⟩
    cases pages with
    | nil => simp [docOk] at hd
    | cons pg qs =>
      obtain ⟨-, hpc, hpg, hmo, hpok, hqs⟩ := (docOk_cons_iff c.T _ md pg qs).mp hd
      obtain ⟨hmode, hasc, hoks⟩ := (metaOk_iff c.T _ md).mp hmo
      obtain ⟨hadm, hfields, -⟩ := (pageOk_iff c.T _ hok pg).mp hpok
      have hlen : md.length ≤ 14 := by
        have := ascFrom_length 0 _ (by decide) hasc
          (fun x hx => (entry_fields c.T md (fun e he => (hoks e he).1) x hx).2)
        simpa using this
      have hfo : headerFirstOk c.T (paramsOfV c.p) pg md.length (qs.length + 1) :=
        ⟨hpc, hpg, hlen, by rcases hmode with h | h; exact Or.inr h; exact Or.inl (by simp [h]), hadm, hfields⟩
      obtain ⟨hha, hhw⟩ := header_admitted pg md.length (qs.length + 1)
      rw [serialise_cons, accM_cons]
      refine ⟨hbeg.1, afterBegin, (ctrl_step c.toStepCtx _ _ hr0 hbeg.1 _).mpr
        ⟨hbeg.2, (begin_step c.toStepCtx _ _ hz0 hbeg.2 _).mpr ⟨rfl, rfl⟩⟩, ?_⟩
      rw [unpack_pack _ hfa, accM_cons]
      refine ⟨hha, headerState afterBegin pg md.length (qs.length + 1) true, (ctrl_step c.toStepCtx _ _ hrB hha _).mpr
        ⟨hhw, (header_first_step c.toStepCtx afterBegin _ ⟨rfl, hhw⟩ hz1 _).mpr ⟨pg, _, _, rfl, hfo, rfl⟩⟩, ?_⟩
      exact (firstPage_iff c pg md.length (qs.length + 1) ⟨hok, hfo⟩ _).mpr
        ⟨md, pg.frames, qs, rfl, rfl, hmo, hpok, rfl, hqs⟩

end OpenCDR.IR.Proofs.Sim
