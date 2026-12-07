import OpenCDR.IR.Spec
import OpenCDR.IR.Proofs.WireFields

/-!
# Proof of T4 (`canonical`): `parse (serialise d) = some d` for every valid document

Uses only the spec. Two facts carry it:

* **Every field `docOk` admits fits its wire width** (`PageFits`, `parseMeta_metaFrame`): widths,
  heights, frame and loop counts and delays below 2³², the layout code at most 256 and the colour
  space below 2¹⁶ (from `Params.ok`), metadata ids below 15, text lengths below 2¹⁶, signed values inside their `i16`/`i32`
  range. A bound missing from `docOk` is exactly where this proof breaks: the field would be written
  truncated and read back as another value.
* **The reader's greedy boundaries are unambiguous**: the frame after the `Meta` run is a
  `FrameStart`, a header or `End`; the frame after a `Rows` run is a `FrameStart`, a header or `End`.

`meta_count` and `page_count` are not read back by `parse`; `serialise` writes them and `safeIRb`
compares them byte for byte.
-/

namespace OpenCDR.IR.Proofs

open OpenCDR.IR

@[scoped simp] theorem tagOf_frame (t : Nat) (b : List UInt8) :
    tagOf (frame t b) = t % 4294967296 := by
  unfold tagOf frame
  rw [List.append_assoc, field_left (by simp), field_u32]

@[scoped simp] theorem body_frame (t : Nat) (b : List UInt8) : body (frame t b) = b := by
  unfold body frame
  exact List.drop_left' (by simp [FRAME_HEADER])

-- Tags, as the reader sees them.
@[scoped simp] theorem tag_header (pg : Page) (m n : Nat) :
    tagOf (headerFrame pg m n) = TAG_HEADER := by
  simp [headerFrame, TAG_HEADER]
@[scoped simp] theorem tag_meta (e : MetaEntry) : tagOf (metaFrame e) = TAG_META := by
  simp [metaFrame, TAG_META]
@[scoped simp] theorem tag_framestart_eq (d : Nat) :
    (tagOf (frame TAG_FRAMESTART (u32 d)) == TAG_FRAMESTART) = true := by simp [TAG_FRAMESTART]
@[scoped simp] theorem tag_end : tagOf endFrame = TAG_END := by simp [endFrame, TAG_END]

theorem takeWhile_stop {p : Frame → Bool} {fs : List Frame}
    (h : ∀ f, fs.head? = some f → p f = false) :
    fs.takeWhile p = [] := by
  cases fs with
  | nil => rfl
  | cons f _ => simp [List.takeWhile, h f rfl]

theorem dropWhile_stop {p : Frame → Bool} {fs : List Frame}
    (h : ∀ f, fs.head? = some f → p f = false) :
    fs.dropWhile p = fs := by
  cases fs with
  | nil => rfl
  | cons f _ => simp [List.dropWhile, h f rfl]

/-! ## Animation frames -/

/-- The reader's `parseAnims` returns exactly the frames written, and stops at the next non-`Rows`,
non-`FrameStart` frame. -/
theorem parseAnims_serialised (fs : List AnimFrame) (f : Frame) (tl : List Frame) (n : Nat)
    (hn : fs.length ≤ n) (hd : ∀ a ∈ fs, a.delayMs < 4294967296)
    (hfs : tagOf f ≠ TAG_FRAMESTART) (hrows : tagOf f ≠ TAG_ROWS) :
    parseAnims n ((fs.map animFrames).flatten ++ f :: tl) = (fs, f :: tl) := by
  induction fs generalizing n with
  | nil =>
    cases n with
    | zero => rfl
    | succ m => simp [parseAnims, hfs]
  | cons a fs ih =>
    obtain ⟨m, rfl⟩ : ∃ m, n = m + 1 := ⟨n - 1, by simp at hn; omega⟩
    have hrest : ∀ g, ((fs.map animFrames).flatten ++ f :: tl).head? = some g →
        (tagOf g == TAG_ROWS) = false := by
      intro g hg
      cases fs with
      | nil => simp at hg; subst hg; simpa using hrows
      | cons b _ => simp [animFrames] at hg; subst hg; simp [TAG_FRAMESTART, TAG_ROWS]
    have hrowsTag : ∀ r ∈ a.bands.map (frame TAG_ROWS), (tagOf r == TAG_ROWS) = true := by
      intro r hr; simp at hr; obtain ⟨b, _, rfl⟩ := hr; simp [TAG_ROWS]
    simp only [List.map_cons, List.flatten_cons, animFrames, List.cons_append, List.append_assoc]
    simp only [parseAnims, tag_framestart_eq, ↓reduceIte]
    rw [List.takeWhile_append_of_pos hrowsTag, List.dropWhile_append_of_pos hrowsTag,
      takeWhile_stop hrest, dropWhile_stop hrest, List.append_nil,
      ih m (by simp at hn; omega) (fun a h => hd a (by simp [h]))]
    have : a.delayMs % 4294967296 = a.delayMs := Nat.mod_eq_of_lt (hd a (by simp))
    simp [List.map_map, Function.comp_def, this]

/-! ## Metadata -/

theorem metaFields_id {i : Nat} {k : MetaKind} (h : metaFields.lookup i = some k) : i < 15 := by
  refine Classical.byContradiction fun hi => ?_
  have : metaFields.lookup i = none := by
    simp only [metaFields, List.lookup]
    repeat (rw [show (i == _) = false from by simp; omega])
  rw [this] at h; cases h

theorem toInt16 (z : Int) (h1 : -32768 ≤ z) (h2 : z < 32768) :
    toInt 16 (field (i16 z) 0 2) = z := by
  unfold i16 toInt; rw [field_le]; simp only [Nat.reducePow, Nat.reduceSub]; split <;> omega

theorem toInt32 (z : Int) (h1 : -2147483648 ≤ z) (h2 : z < 2147483648) :
    toInt 32 (field (i32 z) 0 4) = z := by
  unfold i32 toInt; rw [field_le]; simp only [Nat.reducePow, Nat.reduceSub]; split <;> omega

/-- `i16` of the two's complement reading of a `u16` is the `u16` (the other half of `toInt16`). Rules out a UTC
offset whose bytes the verifier reads differently from the spec's encoding. -/
theorem i16_toInt (n : Nat) (h : n < 65536) : i16 (toInt 16 n) = u16 n := by
  unfold i16 toInt u16
  congr 1
  simp only [Nat.reducePow, Nat.reduceSub]
  split <;> omega

/-- `i32` of the two's complement reading of a `u32` is the `u32` (the other half of `toInt32`). -/
theorem i32_toInt (n : Nat) (h : n < 4294967296) : i32 (toInt 32 n) = u32 n := by
  unfold i32 toInt u32
  congr 1
  simp only [Nat.reducePow, Nat.reduceSub]
  split <;> omega

theorem daysIn_le {y m d : Nat} (h : d ≤ daysIn y m) : d ≤ 31 := by
  unfold daysIn at h; split at h <;> (try split at h) <;> omega

/-- A metadata value the spec accepts reads back as itself. -/
theorem parseMeta_metaFrame (T : Text.Tables) (e : MetaEntry) (h : metaEntryOk T e = true) :
    parseMeta (body (metaFrame e)) = some e := by
  obtain ⟨i, v⟩ := e
  unfold metaEntryOk at h
  dsimp only at h
  split at h
  · rename_i k hk
    have hi := metaFields_id hk
    simp only [metaFrame, body_frame, parseMeta]
    rw [field_left (by simp), field_u16, Nat.mod_eq_of_lt (by omega), hk,
      List.drop_left' (by simp)]
    cases k <;> cases v <;> simp [metaValueOk, intIn] at h ⊢
    all_goals simp (disch := simp) only [MetaValue.bytes, field_left, field_skip, List.length_append,
      u8_length, u16_length, u32_length, i32_length, Nat.reduceAdd, Nat.reduceSub, field_u8, field_u16,
      field_u32]
    · exact List.drop_left' (by simp)
    · have := daysIn_le h.1.1.1.2; omega
    · exact toInt16 _ (by omega) (by omega)
    · omega
    · omega
    · exact ⟨toInt32 _ (by omega) (by omega), toInt32 _ (by omega) (by omega)⟩
    · exact toInt32 _ (by omega) (by omega)
  · cases h

theorem mapM_metas (T : Text.Tables) (es : List MetaEntry)
    (h : ∀ e ∈ es, metaEntryOk T e = true) :
    (es.map metaFrame).mapM (parseMeta ∘ body) = some es := by
  induction es with
  | nil => rfl
  | cons e es ih =>
    simp only [List.map_cons, List.mapM_cons, Function.comp_apply,
      parseMeta_metaFrame T e (h e (by simp)), ih (fun e he => h e (by simp [he]))]
    rfl

/-- The entries of accepted metadata are each accepted (named, not positional, so the proof does not
depend on the order of `metaOk`'s conjuncts). -/
theorem metaOk_entries {P : Profile} {p : Params} {m : List MetaEntry} (h : metaOk P p m = true) :
    ∀ e ∈ m, metaEntryOk P.text e = true := by
  intro e he
  simp only [metaOk, Bool.and_eq_true, List.all_eq_true] at h
  simp_all

/-! ## Pages -/

/-- Every header field of the page fits its wire width, and so does every delay. -/
structure PageFits (pg : Page) : Prop where
  width : pg.width < 4294967296
  height : pg.height < 4294967296
  layout : pg.layout < 65536
  colorSpace : pg.colorSpace < 65536
  frameCount : pg.frameCount < 4294967296
  loopCount : pg.loopCount < 4294967296
  delays : ∀ a ∈ pg.frames, a.delayMs < 4294967296

theorem pageFits_of_ok (P : Profile) (p : Params) (pg : Page) (hp : p.ok P = true)
    (h : pageOk P p pg = true) : PageFits pg := by
  unfold Params.ok at hp
  simp only [Bool.and_eq_true, decide_eq_true_eq] at hp
  unfold pageOk at h
  split at h
  · cases h
  · rename_i l _
    simp only [layoutAdmitted, Bool.and_eq_true, Bool.or_eq_true, beq_iff_eq, decide_eq_true_eq,
      List.all_eq_true, and_assoc] at h
    simp only [MAX_SIDE] at hp
    have hfc : pg.frameCount < 4294967296 := by omega
    refine ⟨by omega, by omega, by omega, by omega, hfc, ?_, ?_⟩
    · have hlc : (if pg.frameCount = 1 then pg.loopCount == 0
          else decide (pg.loopCount ≤ MAX_LOOP)) = true := by simp_all
      by_cases hc : pg.frameCount = 1 <;> simp [hc, MAX_LOOP] at hlc <;>
        first | omega | (have := of_decide_eq_true hlc; omega)
    · intro a ha
      have hfr : ∀ x ∈ pg.frames, animFrameOk (pg.frameCount == 1) pg.width pg.height l x = true :=
        by simp_all
      have := hfr a ha
      simp only [animFrameOk, Bool.and_eq_true] at this
      by_cases hc : pg.frameCount = 1 <;> simp [hc, MAX_DELAY_MS] at this <;>
        first | omega | (have := of_decide_eq_true this.1; omega)

/-- Frames the metadata reader stops at: anything but `Meta`. -/
theorem notMeta_of_anims (fs : List AnimFrame) (f : Frame) (tl : List Frame)
    (hf : (tagOf f == TAG_META) = false) :
    ∀ g, ((fs.map animFrames).flatten ++ f :: tl).head? = some g →
      (tagOf g == TAG_META) = false := by
  intro g hg
  cases fs with
  | nil => simp at hg; subst hg; exact hf
  | cons b _ => simp [animFrames] at hg; subst hg; simp [TAG_FRAMESTART, TAG_META]

theorem length_anims (fs : List AnimFrame) : fs.length ≤ ((fs.map animFrames).flatten).length := by
  induction fs with
  | nil => simp
  | cons a fs ih =>
    simp only [List.map_cons, List.flatten_cons, List.length_append, List.length_cons, animFrames]
    omega

/-- One page read back: its header, (on the first page) the metadata, its frames, and then whatever
the rest of the stream reads as. -/
theorem parsePages_page (n : Nat) (first : Bool) (pg : Page) (mc pc : Nat) (es : List MetaEntry)
    (rest : List Frame) {f : Frame} {tl : List Frame} {ms : List MetaEntry} {qs : List Page}
    (hrest : rest = f :: tl) (hfirst : first = false → es = [])
    (hes : (es.map metaFrame).mapM (parseMeta ∘ body) = some es) (hpg : PageFits pg)
    (hf : tagOf f = TAG_HEADER ∨ tagOf f = TAG_END)
    (htail : parsePages n false rest = some (ms, qs)) :
    parsePages (n + 1) first
      (headerFrame pg mc pc :: (es.map metaFrame ++ ((pg.frames.map animFrames).flatten ++ rest)))
      = some (es, pg :: qs) := by
  subst hrest
  have hfm : (tagOf f == TAG_META) = false := by
    rcases hf with h | h <;> simp [h, TAG_HEADER, TAG_END, TAG_META]
  have hstop := notMeta_of_anims pg.frames f tl hfm
  have hmeta : ∀ m ∈ es.map metaFrame, (tagOf m == TAG_META) = true := by
    intro m hm; simp at hm; obtain ⟨e, _, rfl⟩ := hm; simp
  have hanims : parseAnims ((pg.frames.map animFrames).flatten ++ f :: tl).length
      ((pg.frames.map animFrames).flatten ++ f :: tl) = (pg.frames, f :: tl) :=
    parseAnims_serialised pg.frames f tl _
      (by simp only [List.length_append, List.length_cons]; have := length_anims pg.frames; omega)
      hpg.delays
      (by rcases hf with h | h <;> simp [h, TAG_HEADER, TAG_END, TAG_FRAMESTART])
      (by rcases hf with h | h <;> simp [h, TAG_HEADER, TAG_END, TAG_ROWS])
  have hpage : (⟨field (body (headerFrame pg mc pc)) 0 4, field (body (headerFrame pg mc pc)) 4 4,
      field (body (headerFrame pg mc pc)) 8 2, field (body (headerFrame pg mc pc)) 10 2,
      field (body (headerFrame pg mc pc)) 12 4, field (body (headerFrame pg mc pc)) 16 4,
      pg.frames⟩ : Page) = pg := by
    obtain ⟨w, h, l, cs, fc, lc, frs⟩ := pg
    have := hpg.width; have := hpg.height; have := hpg.layout; have := hpg.colorSpace
    have := hpg.frameCount; have := hpg.loopCount
    simp only at *
    simp (disch := simp) only [headerFrame, body_frame, field_left, field_skip, List.length_append,
      u16_length, u32_length, Nat.reduceAdd, Nat.reduceSub, field_u16, field_u32]
    simp only [Page.mk.injEq, and_true]
    exact ⟨by omega, by omega, by omega, by omega, by omega, by omega⟩
  have hHE : (TAG_HEADER == TAG_END) = false := by decide
  cases first with
  | true =>
    simp only [parsePages, hHE, tag_header, BEq.rfl, Bool.false_eq_true, ↓reduceIte,
      List.takeWhile_append_of_pos hmeta, List.dropWhile_append_of_pos hmeta, takeWhile_stop hstop,
      dropWhile_stop hstop, List.append_nil, hes, hanims, htail, hpage]
  | false =>
    obtain rfl := hfirst rfl
    simp only [parsePages, hHE, tag_header, BEq.rfl, Bool.false_eq_true, ↓reduceIte,
      List.map_nil, List.nil_append, hanims, htail, hpage]
    rfl

/-! ## The stream after the first page -/

/-- What follows the first page: the later pages (counts written as `0`), then `End`. -/
def laterFrames (qs : List Page) : List Frame :=
  (qs.map fun q => pageFrames q 0 0 []).flatten ++ [endFrame]

theorem laterFrames_head (qs : List Page) :
    ∃ f tl, laterFrames qs = f :: tl ∧ (tagOf f = TAG_HEADER ∨ tagOf f = TAG_END) := by
  cases qs with
  | nil => exact ⟨endFrame, [], rfl, Or.inr tag_end⟩
  | cons q _ =>
    exact ⟨headerFrame q 0 0, _, by simp [laterFrames, pageFrames]; rfl, Or.inl (tag_header q 0 0)⟩

theorem laterFrames_length (qs : List Page) : qs.length + 1 ≤ (laterFrames qs).length := by
  induction qs with
  | nil => simp [laterFrames]
  | cons q qs ih =>
    simp only [laterFrames, List.map_cons, List.flatten_cons, List.length_append, List.length_cons,
      pageFrames, List.length_nil] at ih ⊢
    omega

theorem parsePages_later (qs : List Page) (n : Nat) (hn : qs.length + 1 ≤ n)
    (hq : ∀ q ∈ qs, PageFits q) : parsePages n false (laterFrames qs) = some ([], qs) := by
  induction qs generalizing n with
  | nil =>
    obtain ⟨m, rfl⟩ : ∃ m, n = m + 1 := ⟨n - 1, by omega⟩
    simp [laterFrames, parsePages]
  | cons q qs ih =>
    obtain ⟨m, rfl⟩ : ∃ m, n = m + 1 := ⟨n - 1, by omega⟩
    obtain ⟨f, tl, hft, htag⟩ := laterFrames_head qs
    have := parsePages_page m false q 0 0 [] (laterFrames qs) hft (fun _ => rfl) rfl
      (hq q (by simp)) htag (ih m (by simp at hn; omega) (fun q h => hq q (by simp [h])))
    simpa [laterFrames, pageFrames, List.append_assoc] using this

/-! ## T4 -/

/-- T4, proved here and restated as `canonical` in `Theorems.lean`. -/
theorem parse_serialise (P : Profile) (p : Params) (d : Doc) (h : docOk P p d = true) :
    parse (serialise d) = some d := by
  obtain ⟨m, pages⟩ := d
  unfold docOk at h
  simp only [Bool.and_eq_true, List.all_eq_true] at h
  obtain ⟨⟨⟨⟨⟨⟨hp, hne⟩, _⟩, _⟩, hm⟩, hpages⟩, _⟩ := h
  cases pages with
  | nil => simp at hne
  | cons pg rest =>
    have hmeta : ∀ e ∈ m, metaEntryOk P.text e = true := metaOk_entries hm
    have hfits : ∀ q ∈ pg :: rest, PageFits q := fun q hq => pageFits_of_ok P p q hp (hpages q hq)
    obtain ⟨f, tl, hft, htag⟩ := laterFrames_head rest
    let X := headerFrame pg m.length (rest.length + 1) ::
      (m.map metaFrame ++ ((pg.frames.map animFrames).flatten ++ laterFrames rest))
    have hlen : (laterFrames rest).length ≤ X.length := by simp [X]; omega
    have htail := parsePages_later rest X.length
      (Nat.le_trans (laterFrames_length rest) hlen) (fun q h => hfits q (by simp [h]))
    have hpage : parsePages (X.length + 1) true X = some (m, pg :: rest) :=
      parsePages_page X.length true pg m.length (rest.length + 1) m (laterFrames rest) hft (fun h => by cases h) (mapM_metas P.text m hmeta) (hfits pg (by simp))
      htag htail
    have hser : serialise ⟨m, pg :: rest⟩ = beginFrame :: X := by
      simp [serialise, pageFrames, laterFrames, X]
    rw [hser]
    simp only [parse, hpage]
    rfl

end OpenCDR.IR.Proofs
