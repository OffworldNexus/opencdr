import OpenCDR.IR.Proofs.Sim.TextRules

/-!
# The verifier's text predicate is the spec's (#87, slice B, the text bridge)

`Verifier.textOk` decides the metadata text rules on words, over trees, in one pass that carries the last starter
and the previous combining class. `Text.textOk` states the same rules position by position, over lists, looking back
freely. `textOk_eq` proves the two equal for every table that passes `Tables.WellFormed` and every byte list:

1. the decoders agree (`decodeUtf8_eq`, `TextUtf8.lean`);
2. the trees answer as the tables (`lookupsAgree_ofTables`, `TextLookups.lean`);
3. one position at a time, `okAt` agrees where the order check passes (`okAt_eq`, from `TextRules.lean`);
4. the fold carries `CarryInv` (`cpsOkFrom_eq`): once the order check or `okAt` fails, both sides are false;
5. the isolate count agrees while its depth is at most 4 (`isolatesBalanced_eq`).

The statement is against `Text.lean`'s definitions only. Proof-only: no module of the verifier's closure imports it
(`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier
open OpenCDR.IR.Text (Tables inRanges)

/-- **One position: the verifier's `okAt` is the spec's.** Where the lookups agree, the carried state is the prefix's
and the order check passes at `c`, the verifier admits `c` between the prefix and `after` exactly when the spec does.
Rules out a context character (ZWJ, ZWNJ, a variation selector, a bidi or isolate control), a hard-denied code point
or a `Maybe` code point decided differently from the spec. Relied on by `cpsOkFrom_eq`. -/
theorem okAt_eq (T : Tables) (L : Lookups) (rev : List UInt64) (s : Carry) (c : UInt64)
    (h : StepAt T L rev s c) : ∀ after : List UInt64,
      Verifier.okAt L rev s (L.ccc.find c) c after = Text.okAt T (nats rev) c.toNat (nats after) := by
  intro after
  have hA := h.agree
  have key : (!Verifier.hardDeny L c && (inTree L.allowed c
        || (inTree L.maybe c && Verifier.maybeOk L rev s (L.ccc.find c) c)))
      = (!Text.hardDeny c.toNat && (inRanges T.allowed c.toNat
        || (inRanges T.maybe c.toNat && Text.maybeOk T (nats rev) c.toNat))) := by
    rw [hardDeny_eq T L hA, hA.allowed, hA.maybe]
    by_cases hc : c.toNat < 0x110000
    · rw [maybeOk_eq T L rev s c h hc]
    · have hd : Text.hardDeny c.toNat = true := by simp [Text.hardDeny]; omega
      simp [hd]
  unfold Verifier.okAt Text.okAt
  rw [key]
  cases rev with
  | nil =>
    simp only [decide_eq_toNat, isBidiMark_eq, isIsolateOpen_eq, viramaBefore_eq T L hA, joinsLeft_eq T L hA,
      joinsRight_eq T L hA,
      List.map_nil, List.head?_nil]
    simp only [zwj, zwnj, vs15, vs16, pdi, Text.ZWJ, Text.ZWNJ, Text.VS15, Text.VS16, Text.PDI, UInt64.reduceToNat]
    rfl
  | cons p rest =>
    simp only [decide_eq_toNat, isBidiMark_eq, isIsolateOpen_eq, viramaBefore_eq T L hA, joinsLeft_eq T L hA,
      joinsRight_eq T L hA,
      List.map_cons, List.head?_cons, hA.emoji]
    simp only [zwj, zwnj, vs15, vs16, pdi, Text.ZWJ, Text.ZWNJ, Text.VS15, Text.VS16, Text.PDI, UInt64.reduceToNat]
    rfl

/-- **The fold: the carried-state pass is the spec's position rules plus canonical order.** From a prefix whose
carried state satisfies `CarryInv`, the verifier's `cpsOkFrom` over the rest equals the spec's `allOkAt` and
`canonicallyOrdered` (from the prefix's last class). Rules out a field the verifier admits because its carried
starter or class drifted from the spec's positional reading, and a field it refuses for the same reason. The order
failure is handled first: where it fails, both sides are false, so `okAt` is compared only where `marks_any_iff_head`
applies (S2). Relied on by `textOk_eq`. -/
theorem cpsOkFrom_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) :
    ∀ (cs rev : List UInt64) (s : Carry), CarryInv T rev s →
      cpsOkFrom L rev s cs
        = (Text.allOkAt T (nats rev) (nats cs) && Text.canonicallyOrdered T s.pk.toNat (nats cs))
  | [], _, _, _ => by simp [cpsOkFrom, Text.allOkAt, Text.canonicallyOrdered]
  | c :: after, rev, s, hI => by
    have hk := hA.ccc c
    have hord : (decide (L.ccc.find c = 0) || leW s.pk (L.ccc.find c))
        = (T.cccOf c.toNat == 0 || decide (s.pk.toNat ≤ T.cccOf c.toNat)) := by
      rw [cccZero_eq T L hA c, leW_eq, hk]
      by_cases h0 : T.cccOf c.toNat = 0 <;> simp [h0]
    simp only [cpsOkFrom, Text.allOkAt, Text.canonicallyOrdered, List.map_cons, hord]
    by_cases ho : T.cccOf c.toNat = 0 ∨ s.pk.toNat ≤ T.cccOf c.toNat
    · have hS : StepAt T L rev s c := ⟨hA, hI, ho⟩
      have hob : (T.cccOf c.toNat == 0 || decide (s.pk.toNat ≤ T.cccOf c.toNat)) = true := by
        rcases ho with h0 | h0 <;> simp [h0]
      rw [okAt_eq T L rev s c hS after, hob]
      cases hok : Text.okAt T (nats rev) c.toNat (nats after)
      · simp
      · have hc := okAt_small T _ _ _ hok
        rw [cpsOkFrom_eq T L hA after (c :: rev) _ (carry_step T L rev s c hS hc)]
        simp only [List.map_cons, hk, Bool.true_and]
    · have hob : (T.cccOf c.toNat == 0 || decide (s.pk.toNat ≤ T.cccOf c.toNat)) = false := by
        simp only [Bool.or_eq_false_iff, beq_eq_false_iff_ne, decide_eq_false_iff_not]
        omega
      simp [hob]

/-- **The isolate count is the spec's** while the depth stays within `MAX_ISOLATE_DEPTH`. Rules out an isolate nested
five deep, an unmatched PDI, or an isolate left open at the end of a field, admitted by the verifier. -/
theorem isolatesBalanced_eq : ∀ (cs : List UInt64) (d : UInt64), d.toNat ≤ 4 →
    Verifier.isolatesBalanced d cs = Text.isolatesBalanced d.toNat (nats cs)
  | [], d, _ => by simp [Verifier.isolatesBalanced, Text.isolatesBalanced, decide_eq_toNat]
  | c :: rest, d, hd => by
    simp only [Verifier.isolatesBalanced, Text.isolatesBalanced, isIsolateOpen_eq, decide_eq_toNat, ltW_eq,
      List.map_cons]
    simp only [maxIsolateDepth, pdi, Text.PDI, Text.MAX_ISOLATE_DEPTH, UInt64.reduceToNat]
    by_cases ho : Text.isIsolateOpen c.toNat = true
    · simp only [ho, ↓reduceIte]
      by_cases hlt : d.toNat < 4
      · have hs : (d + 1).toNat = d.toNat + 1 := toNat_add_small d 1 (by simp; omega)
        rw [isolatesBalanced_eq rest (d + 1) (by omega), hs]
        simp [hlt, show d.toNat + 1 ≤ 4 by omega]
      · simp [hlt, show ¬ d.toNat + 1 ≤ 4 by omega]
    · simp only [ho, Bool.false_eq_true, ↓reduceIte]
      by_cases hp : c.toNat = 8297
      · simp only [hp, beq_self_eq_true, ↓reduceIte]
        by_cases hz : 0 < d.toNat
        · have hs : (d - 1).toNat = d.toNat - 1 := toNat_sub_of_le' d 1 (by simp; omega)
          rw [isolatesBalanced_eq rest (d - 1) (by omega), hs, decide_eq_true hz, Bool.true_and]
        · simp [hz]
      · have hpf : (c.toNat == 8297) = false := by simpa using hp
        simp only [hpf, Bool.false_eq_true, ↓reduceIte]
        exact isolatesBalanced_eq rest d hd

/-- The code-point rules over a whole field: the carried-state pass and the isolates are the spec's `cpsOk`. -/
theorem cpsOk_eq (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (cps : List UInt64) :
    Verifier.cpsOk L cps = Text.cpsOk T (nats cps) := by
  unfold Verifier.cpsOk Text.cpsOk
  rw [cpsOkFrom_eq T L hA cps [] ⟨0x110000, 0⟩ (carryInv_nil T), isolatesBalanced_eq cps 0 (by decide)]
  rfl

/-- The text predicate over any lookups that agree with `T` is the spec's. -/
theorem textOk_agree (T : Tables) (L : Lookups) (hA : LookupsAgree T L) (bs : List UInt8) :
    Verifier.textOk L bs = Text.textOk T bs := by
  unfold Verifier.textOk Text.textOk
  have hd := decodeUtf8_eq bs
  cases h : decodeUtf8 bs with
  | none =>
    rw [h] at hd
    simp only [Option.map_none] at hd
    rw [← hd]
  | some cps =>
    rw [h] at hd
    simp only [Option.map_some] at hd
    rw [← hd]
    exact cpsOk_eq T L hA cps

/-- **The verifier's text predicate is the spec's.** For every table `T` that passes `Tables.WellFormed` (sorted,
disjoint, the `Maybe` structure, and `Tables.bounded`) and every byte list, `Verifier.textOk` over the trees
`Lookups.ofTables T` equals `Text.textOk T`: the same UTF-8, the same code-point rules (hard denials, the context set,
RFC 5892 A.1 joining, `NFC_Quick_Check = Maybe` with the carried starter and the `pk = k` blocking test), canonical
order and the isolate nesting. Rules out metadata text the verifier admits and the spec refuses (T1), and text the
spec admits and the verifier refuses (T2). Relied on by the metadata segment of T1 and T2 (slice C); `metaStep_iff`
uses `textOk_agree`, its form for any agreeing lookups. -/
theorem textOk_eq (T : Tables) (hw : T.WellFormed = true) (bs : List UInt8) :
    Verifier.textOk (Lookups.ofTables T) bs = Text.textOk T bs :=
  textOk_agree T (Lookups.ofTables T) (lookupsAgree_ofTables T hw) bs

end OpenCDR.IR.Proofs.Sim
