import OpenCDR.IR.Proofs.Sim.TextLookups
import OpenCDR.IR.Proofs.Sim.TextUtf8

/-!
# The text rules, one position at a time (#87, slice B, the text bridge, step 2)

The pieces of `Verifier.okAt` and `Verifier.maybeOk`, each equal to its `Text.lean` counterpart under `LookupsAgree`
(`TextLookups.lean`): the word tests, the context rules (virama, RFC 5892 A.1 joining, the isolate and bidi
controls), the hard-deny set, Hangul and table composition, and the carried state of the fold.

* `CarryInv` relates the verifier's `Carry` to the reversed prefix: `ls` is the spec's `lastStarter` (the sentinel
  `0x110000` for none), `pk` the class of the prefix's last code point, and every mark since the last starter has a
  class at most `pk`. `carry_step` moves it one code point along.
* The blocking test (S2): where the order check passes, "some mark since the starter has the class `k` of `c`"
  holds exactly when `pk = k` (`marks_any_iff_head`). Where it fails, the fold (`TextBridge.lean`) makes both sides
  false, whatever the test says.
* Code points need no bound: a value at or above `0x110000` is hard-denied on both sides, and `okAt_small` gives the
  bound for every code point the spec admits.

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier
open OpenCDR.IR.Text (Tables inRanges JoiningType lastStarter marksSince)

/-- The code points of a word list, as naturals. -/
abbrev nats (l : List UInt64) : List Nat := l.map UInt64.toNat

/-! ## The context set and the hard-deny set -/

/-- The isolate initiators are the spec's. Rules out an initiator missed by the isolate count or by the context set. -/
theorem isIsolateOpen_eq (c : UInt64) : Verifier.isIsolateOpen c = Text.isIsolateOpen c.toNat := by
  simp only [Verifier.isIsolateOpen, Text.isIsolateOpen, decide_eq_toNat]; rfl

theorem isBidiMark_eq (c : UInt64) : Verifier.isBidiMark c = Text.isBidiMark c.toNat := by
  simp only [Verifier.isBidiMark, Text.isBidiMark, decide_eq_toNat]; rfl

/-- The hard-deny test is the spec's: the fixed ranges, surrogates, noncharacters and every value at or above
`0x110000`. Rules out a format, bidi-control or out-of-range code point that passes the verifier. -/
theorem hardDeny_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (c : UInt64) :
    Verifier.hardDeny L c = Text.hardDeny c.toNat := by
  simp only [Verifier.hardDeny, Text.hardDeny, Verifier.isNoncharacter, Text.isNoncharacter, hA.hardDeny,
    leW_eq, UInt64.toNat_mod]
  simp only [UInt64.reduceToNat, ge_iff_le]

/-! ## The context rules -/

theorem viramaBefore_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (rev : List UInt64) :
    Verifier.viramaBefore L rev = Text.viramaBefore T (nats rev) := by
  cases rev with
  | nil => rfl
  | cons p _ =>
    simp only [Verifier.viramaBefore, Text.viramaBefore, List.map_cons, List.head?_cons, decide_eq_toNat,
      hA.ccc]
    rfl

theorem joinCode_T (j : JoiningType) : decide (joinCode j = transparent) = (j == .T) := by
  cases j <;> rfl

/-- The nearest non-transparent code point, as the spec's `dropWhile` finds it. -/
theorem nearestNonT_agree (T : Tables) (L : Lookups) (hA : LookupsAgree T L) : ∀ cs : List UInt64,
    nearestNonT L.joining cs
      = (((nats cs).dropWhile fun c => T.joiningOf c == .T).head?).map fun c => joinCode (T.joiningOf c)
  | [] => rfl
  | c :: rest => by
    have ih := nearestNonT_agree T L hA rest
    simp only [nearestNonT, hA.joining, joinCode_T, List.map_cons, List.dropWhile_cons]
    cases h : T.joiningOf c.toNat == .T
    · simp
    · simpa using ih

/-- RFC 5892 A.1, left context, as the spec reads it. Rules out a ZWNJ admitted after a non-joining letter. -/
theorem joinsLeft_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (rev : List UInt64) :
    Verifier.joinsLeft L rev = Text.joinsLeft T (nats rev) := by
  simp only [Verifier.joinsLeft, Text.joinsLeft, nearestNonT_agree T L hA]
  cases ((nats rev).dropWhile fun c => T.joiningOf c == .T).head? with
  | none => rfl
  | some x =>
    simp only [Option.map_some]
    generalize T.joiningOf x = j
    cases j <;> rfl

/-- RFC 5892 A.1, right context, as the spec reads it. -/
theorem joinsRight_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (after : List UInt64) :
    Verifier.joinsRight L after = Text.joinsRight T (nats after) := by
  simp only [Verifier.joinsRight, Text.joinsRight, nearestNonT_agree T L hA]
  cases ((nats after).dropWhile fun c => T.joiningOf c == .T).head? with
  | none => rfl
  | some x =>
    simp only [Option.map_some]
    generalize T.joiningOf x = j
    cases j <;> rfl

/-! ## Composition -/

/-- Hangul composition by word arithmetic is the spec's. Rules out a wrapped `a - 0xAC00` deciding an LVT pair. -/
theorem hangulComposes_eq (a b : UInt64) :
    Verifier.hangulComposes a b = Text.hangulComposes a.toNat b.toNat := by
  simp only [Verifier.hangulComposes, Text.hangulComposes, leW_eq, UInt64.reduceToNat]
  by_cases h : 0xAC00 ≤ a.toNat
  · have hs : (a - 0xAC00).toNat = a.toNat - 0xAC00 := toNat_sub_of_le' a 0xAC00 h
    simp only [decide_eq_toNat, UInt64.toNat_mod, hs, UInt64.reduceToNat]
  · simp [h]

/-- `composesW` is `Tables.composes` on code points below `0x110000`. -/
theorem composesW_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (a b : UInt64) :
    a.toNat < 0x110000 → b.toNat < 0x110000 → composesW L a b = T.composes a.toNat b.toNat := by
  intro ha hb
  simp only [composesW, Text.Tables.composes, hangulComposes_eq, hA.composing a b ha hb]

/-! ## The carried state -/

/-- What the carried state `s` says about the reversed prefix `rev` (`Maybe.lean`'s `Carry`): every code point of the
prefix is below `0x110000`; `ls` is the spec's `lastStarter` (`0x110000` for none); `pk` is the class of the prefix's
last code point (`0` for none); and no mark since the last starter has a class above `pk` (the order check has
held so far). Rules out a carried starter or class that disagrees with the spec's positional reading. -/
structure CarryInv (T : Tables) (rev : List UInt64) (s : Carry) : Prop where
  small : ∀ x ∈ nats rev, x < 0x110000
  ls : s.ls.toNat = (lastStarter T (nats rev)).getD 0x110000
  pk : s.pk.toNat = ((nats rev).head?.map T.cccOf).getD 0
  marks : ∀ m ∈ marksSince T (nats rev), T.cccOf m ≤ s.pk.toNat

/-- One position of the fold: the lookups agree, the carried state is the prefix's, and the order check passes at `c`
(its class is `0` or at least `pk`). -/
structure StepAt (T : Tables) (L : Lookups) (rev : List UInt64) (s : Carry) (c : UInt64) : Prop where
  agree : LookupsAgree T L
  carry : CarryInv T rev s
  order : T.cccOf c.toNat = 0 ∨ s.pk.toNat ≤ T.cccOf c.toNat

theorem lastStarter_cons (T : Tables) (x : Nat) (l : List Nat) :
    lastStarter T (x :: l) = if T.cccOf x = 0 then some x else lastStarter T l := by
  by_cases h : T.cccOf x = 0 <;> simp [lastStarter, h]

theorem marksSince_cons (T : Tables) (x : Nat) (l : List Nat) :
    marksSince T (x :: l) = if T.cccOf x = 0 then [] else x :: marksSince T l := by
  by_cases h : T.cccOf x = 0 <;> simp [marksSince, h]

theorem lastStarter_mem (T : Tables) : ∀ (l : List Nat) (x : Nat), lastStarter T l = some x → x ∈ l
  | [], x, h => by simp [lastStarter] at h
  | y :: l, x, h => by
    rw [lastStarter_cons] at h
    split at h
    · simp only [Option.some.injEq] at h; subst h; exact List.mem_cons_self ..
    · exact List.mem_cons_of_mem _ (lastStarter_mem T l x h)

/-- A class test on the tree is the class test on the table. -/
theorem cccZero_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (c : UInt64) :
    decide (L.ccc.find c = 0) = decide (T.cccOf c.toNat = 0) := by
  rw [decide_eq_toNat, hA.ccc]
  by_cases h : T.cccOf c.toNat = 0 <;> simp [h]

/-- The empty prefix: no starter (the sentinel), class `0`. -/
theorem carryInv_nil (T : Tables) : CarryInv T [] ⟨0x110000, 0⟩ :=
  ⟨by simp, rfl, rfl, by simp [marksSince]⟩

/-- **The blocking test under canonical order (S2).** Where the order check passes at a mark of class `k`
(`pk ≤ k`), some mark since the last starter has class `k` exactly when `pk = k`: the marks since the starter have
classes at most `pk`, and the prefix's last code point is one of them unless `pk = 0`. Rules out a `Maybe` mark
admitted because the verifier missed a blocking mark, or refused because it saw one the spec does not. -/
theorem marks_any_iff_head (T : Tables) (rev : List UInt64) (s : Carry) (h : CarryInv T rev s) (k : Nat) :
    k ≠ 0 → s.pk.toNat ≤ k →
      ((marksSince T (nats rev)).any fun m => T.cccOf m == k) = (s.pk.toNat == k) := by
  intro hk hle
  have hpk := h.pk
  have hm := h.marks
  cases rev with
  | nil =>
    simp only [List.map_nil, List.head?_nil, Option.map_none, Option.getD_none] at hpk
    simp [marksSince, hpk, Ne.symm hk]
  | cons p rest =>
    simp only [List.map_cons, List.head?_cons, Option.map_some, Option.getD_some] at hpk hm
    simp only [nats, List.map_cons]
    rw [marksSince_cons] at hm ⊢
    by_cases h0 : T.cccOf p.toNat = 0
    · simp [h0, hpk, Ne.symm hk]
    · simp only [h0, ↓reduceIte, List.any_cons] at hm ⊢
      by_cases he : T.cccOf p.toNat = k
      · simp [he, hpk]
      · have hlt : s.pk.toNat < k := by omega
        have hno : ((marksSince T (nats rest)).any fun m => T.cccOf m == k) = false := by
          rw [List.any_eq_false]
          intro m hmem
          have := hm m (List.mem_cons_of_mem _ hmem)
          simp only [beq_iff_eq]
          omega
        simp [hno, hpk]

/-- **The carried state moves as the prefix does.** After a code point `c` that passed the order check, the new
state (`c` as the starter if its class is `0`, its class as `pk`) is the invariant of the longer prefix. Rules out a
starter or class that drifts from the spec's positional reading along the field. Relied on by `cpsOkFrom_eq`. -/
theorem carry_step (T : Tables) (L : Lookups) (rev : List UInt64) (s : Carry) (c : UInt64)
    (h : StepAt T L rev s c) : c.toNat < 0x110000 →
      CarryInv T (c :: rev) ⟨if decide (L.ccc.find c = 0) then c else s.ls, L.ccc.find c⟩ := by
  intro hc
  obtain ⟨hA, ⟨hsm, hls, hpk, hm⟩, ho⟩ := h
  have hk := hA.ccc c
  have hk0 := cccZero_eq T L hA c
  refine ⟨?_, ?_, ?_, ?_⟩
  · intro x hx
    simp only [List.map_cons, List.mem_cons] at hx
    rcases hx with rfl | hx
    · exact hc
    · exact hsm x hx
  · simp only [hk0, List.map_cons, lastStarter_cons]
    by_cases h0 : T.cccOf c.toNat = 0 <;> simp [h0, hls]
  · simp [hk]
  · simp only [List.map_cons, marksSince_cons]
    by_cases h0 : T.cccOf c.toNat = 0
    · simp [h0]
    · simp only [h0, ↓reduceIte, List.mem_cons, hk]
      rintro m (rfl | hmem)
      · exact Nat.le_refl _
      · have := hm m hmem
        omega

/-! ## One position -/

/-- **The `Maybe` rule on the carried state is the spec's.** Rules out a `Maybe` code point admitted where NFC
would compose it, or refused where it cannot. -/
theorem maybeOk_eq (T : Tables) (L : Lookups) (rev : List UInt64) (s : Carry) (c : UInt64)
    (h : StepAt T L rev s c) : c.toNat < 0x110000 →
      Verifier.maybeOk L rev s (L.ccc.find c) c = Text.maybeOk T (nats rev) c.toNat := by
  intro hc
  obtain ⟨hA, hI, ho⟩ := h
  have hk := hA.ccc c
  unfold Verifier.maybeOk Text.maybeOk
  rw [cccZero_eq T L hA c]
  by_cases h0 : T.cccOf c.toNat = 0
  · simp only [h0, beq_self_eq_true, decide_true, ↓reduceIte]
    cases rev with
    | nil => rfl
    | cons p _ =>
      have hp : p.toNat < 0x110000 := hI.small _ (List.mem_cons_self ..)
      simp [composesW_eq T L hA p c hp hc]
  · have hne : (T.cccOf c.toNat == 0) = false := by simpa using h0
    have hle : s.pk.toNat ≤ T.cccOf c.toNat := ho.resolve_left h0
    simp only [hne, h0, decide_false, Bool.false_eq_true, ↓reduceIte]
    have hls := hI.ls
    cases hst : lastStarter T (nats rev) with
    | none =>
      rw [hst] at hls
      have : s.ls = 0x110000 := UInt64.toNat_inj.mp hls
      simp [this]
    | some x =>
      rw [hst] at hls
      have hx : x < 0x110000 := hI.small x (lastStarter_mem T _ x hst)
      have hne' : ¬ s.ls = 0x110000 := fun e => by rw [e] at hls; simp at hls; omega
      have hlsc : s.ls.toNat < 0x110000 := by simp only [Option.getD_some] at hls; omega
      simp only [Option.getD_some] at hls
      simp only [hne', decide_false, Bool.false_eq_true, ↓reduceIte, hA.decomposable,
        composesW_eq T L hA s.ls c hlsc hc, hls, decide_eq_toNat, hk]
      rw [marks_any_iff_head T rev s hI _ h0 hle]

/-- A code point the spec admits is below `0x110000`: the context set is, and `hardDeny` refuses the rest above. -/
theorem okAt_small (T : Tables) (rev : List Nat) (c : Nat) (after : List Nat) :
    Text.okAt T rev c after = true → c < 0x110000 := by
  intro h
  unfold Text.okAt at h
  by_cases hz : c < 0x110000
  · exact hz
  · have hd : Text.hardDeny c = true := by simp [Text.hardDeny]; omega
    have e1 : (c == Text.ZWJ) = false := by simp [Text.ZWJ]; omega
    have e2 : (c == Text.ZWNJ) = false := by simp [Text.ZWNJ]; omega
    have e3 : (c == Text.VS15 || c == Text.VS16) = false := by simp [Text.VS15, Text.VS16]; omega
    have e4 : (Text.isBidiMark c || Text.isIsolateOpen c || c == Text.PDI) = false := by
      simp [Text.isBidiMark, Text.isIsolateOpen, Text.LRM, Text.RLM, Text.ALM, Text.LRI, Text.RLI, Text.FSI,
        Text.PDI]
      omega
    simp [e1, e2, e3, e4, hd] at h

end OpenCDR.IR.Proofs.Sim
