import OpenCDR.IR.Text

/-! Proof of T5 (`text_bidi_contained`): induction over the field with the stack of states saved
before each isolate it opened. Uses only the spec; no verifier. -/

namespace OpenCDR.IR.Text.Proofs
open OpenCDR.IR.Text
open Bidi

theorem popIsolate_pushIsolate (s : XState) (r : Bool) : popIsolate (pushIsolate s r) = s := by
  obtain ⟨stk, oi, oe, vi⟩ := s
  unfold pushIsolate
  split
  · rename_i h
    simp only [Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq] at h
    obtain ⟨⟨_, h1⟩, h2⟩ := h
    simp [popIsolate, popThroughIsolate, h1, h2]
  · simp [popIsolate]

/-- Code points that leave the explicit-embedding state alone. -/
def Neutral (c : Nat) : Prop :=
  ¬ (0x202A ≤ c ∧ c ≤ 0x202E) ∧ isParagraphSeparator c = false ∧ isIsolateOpen c = false ∧ c ≠ PDI

theorem xStep_neutral (fsi : List Nat → Bool) (s : XState) (c : Nat) (rest : List Nat)
    (h : Neutral c) : xStep fsi s c rest = s := by
  obtain ⟨h1, h2, h3, h4⟩ := h
  simp only [isIsolateOpen, Bool.or_eq_false_iff, beq_eq_false_iff_ne, ne_eq] at h3
  simp only [LRI, RLI, FSI, PDI] at h3 h4
  have : c ≠ 0x202B ∧ c ≠ 0x202A ∧ c ≠ 0x202E ∧ c ≠ 0x202D ∧ c ≠ 0x202C := by omega
  simp [xStep, LRI, RLI, FSI, PDI, this, h3, h4, h2]

/-- An embedding or override control, or a paragraph separator, is refused wherever it stands: each
of these twelve code points is in `hardDeny` and in no branch of the context set. Evaluated per code
point, so the proof does not depend on how `okAt` orders its branches. -/
theorem okAt_bad (T : Tables) (rb : List Nat) (c : Nat) (after : List Nat)
    (hb : (0x202A ≤ c ∧ c ≤ 0x202E) ∨ isParagraphSeparator c = true) : okAt T rb c after = false := by
  have : c = 0x202A ∨ c = 0x202B ∨ c = 0x202C ∨ c = 0x202D ∨ c = 0x202E ∨ c = 0x0A ∨ c = 0x0D ∨
      c = 0x1C ∨ c = 0x1D ∨ c = 0x1E ∨ c = 0x85 ∨ c = 0x2029 := by
    rcases hb with hb | hb
    · omega
    · simp [isParagraphSeparator] at hb; omega
  rcases this with h | h | h | h | h | h | h | h | h | h | h | h <;> subst h <;>
    simp [okAt, hardDeny, hardDenyRanges, inRanges, isNoncharacter, isBidiMark, isIsolateOpen,
      ZWJ, ZWNJ, VS15, VS16, LRM, RLM, ALM, LRI, RLI, FSI, PDI]

theorem okAt_good (T : Tables) (rb : List Nat) (c : Nat) (after : List Nat)
    (h : okAt T rb c after = true) : isIsolateOpen c = true ∨ c = PDI ∨ Neutral c := by
  by_cases hc : isIsolateOpen c = true
  · exact Or.inl hc
  by_cases hp : c = PDI
  · exact Or.inr (Or.inl hp)
  right; right
  have hc' : isIsolateOpen c = false := by simpa using hc
  have hbad : ¬ ((0x202A ≤ c ∧ c ≤ 0x202E) ∨ isParagraphSeparator c = true) := fun hb => by
    rw [okAt_bad T rb c after hb] at h; cases h
  refine ⟨fun h1 => hbad (Or.inl h1), ?_, hc', hp⟩
  cases hs : isParagraphSeparator c
  · rfl
  · exact absurd (Or.inr hs) hbad

theorem allOkAt_good (T : Tables) :
    ∀ (cps rb : List Nat), allOkAt T rb cps = true →
      ∀ c ∈ cps, isIsolateOpen c = true ∨ c = PDI ∨ Neutral c
  | [], _, _, c, hc => by simp at hc
  | x :: rest, rb, h, c, hc => by
    simp only [allOkAt, Bool.and_eq_true] at h
    rcases List.mem_cons.mp hc with rfl | hc
    · exact okAt_good T rb c rest h.1
    · exact allOkAt_good T rest (x :: rb) h.2 c hc

/-- `saved` holds the state before each isolate the field has opened and not yet closed. -/
def Inv : List XState → XState → XState → Prop
  | [], cur, orig => cur = orig
  | s :: ss, cur, orig => (∃ r, cur = pushIsolate s r) ∧ Inv ss s orig

theorem xStep_open (fsi : List Nat → Bool) (s : XState) (c : Nat) (rest : List Nat)
    (h : isIsolateOpen c = true) : ∃ r, xStep fsi s c rest = pushIsolate s r := by
  simp only [isIsolateOpen, Bool.or_eq_true, beq_iff_eq] at h
  rcases h with (h | h) | h <;> subst h
  · exact ⟨false, by simp [xStep, LRI, RLI]⟩
  · exact ⟨true, by simp [xStep, RLI]⟩
  · exact ⟨fsi rest, by simp [xStep, FSI, RLI, LRI]⟩

theorem xStep_pdi (fsi : List Nat → Bool) (s : XState) (rest : List Nat) :
    xStep fsi s PDI rest = popIsolate s := by
  simp [xStep, PDI, RLI, LRI, FSI]

theorem xRun_balanced (fsi : List Nat → Bool) (orig : XState) :
    ∀ (cps : List Nat) (saved : List XState) (cur : XState),
      (∀ c ∈ cps, isIsolateOpen c = true ∨ c = PDI ∨ Neutral c) →
      isolatesBalanced saved.length cps = true → Inv saved cur orig → xRun fsi cur cps = orig
  | [], saved, cur, _, hb, hi => by
    cases saved with
    | nil => exact hi
    | cons _ _ => simp [isolatesBalanced] at hb
  | c :: rest, saved, cur, hg, hb, hi => by
    have hgr : ∀ c ∈ rest, isIsolateOpen c = true ∨ c = PDI ∨ Neutral c :=
      fun x hx => hg x (List.mem_cons_of_mem _ hx)
    simp only [xRun]
    rcases hg c List.mem_cons_self with ho | hp | hn
    · have hb' : isolatesBalanced (saved.length + 1) rest = true := by
        simp only [isolatesBalanced, ho, ite_true, Bool.and_eq_true] at hb; exact hb.2
      obtain ⟨r, hr⟩ := xStep_open fsi cur c rest ho
      rw [hr]
      exact xRun_balanced fsi orig rest (cur :: saved) _ hgr hb' ⟨⟨r, rfl⟩, hi⟩
    · subst hp
      have hpo : isIsolateOpen PDI = false := by decide
      cases saved with
      | nil => simp [isolatesBalanced, hpo] at hb
      | cons s ss =>
        obtain ⟨⟨r, rfl⟩, hi'⟩ := hi
        have hb' : isolatesBalanced ss.length rest = true := by
          simpa [isolatesBalanced, hpo] using hb
        rw [xStep_pdi, popIsolate_pushIsolate]
        exact xRun_balanced fsi orig rest ss s hgr hb' hi'
    · rw [xStep_neutral fsi cur c rest hn]
      have hb' : isolatesBalanced saved.length rest = true := by
        simpa [isolatesBalanced, hn.2.2.1, hn.2.2.2] using hb
      exact xRun_balanced fsi orig rest saved cur hgr hb' hi

theorem cpsOk_bidi_contained (T : Tables) (cps : List Nat) (h : cpsOk T cps = true)
    (fsiRtl : List Nat → Bool) (st : XState) : xRun fsiRtl st cps = st := by
  simp only [cpsOk, Bool.and_eq_true] at h
  exact xRun_balanced fsiRtl st cps [] st (allOkAt_good T cps [] h.1.1) h.2 rfl

end OpenCDR.IR.Text.Proofs
