import OpenCDR.IR.Verifier.Predicate

/-!
# Bridges for the Init-free helpers of the verifier (#185)

The verifier defines the few list operations it needs itself (`sameBytes`, `dropW`, `firstByte`, `nearestNonT`),
because the compiled closure links no `Init` list function (ADR-0004 decision 6, the link check). Four of those
definitions are proved here equal to their stdlib meanings, so the proofs of T1 and T2 (#87) can reason about them in
the stdlib's terms. The Euclid fuel of `gcdFuel` (`Fuel`) is not bridged here: its completeness is #87's (T2).

This module is proof-only: no module of the verifier's closure imports it (`AuditCases` checks the closure's imports),
it uses no `native_decide` and no `sorry`, and each theorem depends only on the standard axioms.
-/

namespace OpenCDR.IR.Verifier

/-- Byte equality is list equality. Rules out a `Begin` accepted with a prefix or an extension of the magic and
version: `Machine.beginStep` compares the frame with `beginFrame` through `sameBytes`. That `beginFrame` is the spec's
`Begin` is the part of T1 and T2 (#87) that this lemma does not state. -/
theorem sameBytes_iff (a b : List UInt8) : sameBytes a b = true ↔ a = b := by
  induction a generalizing b with
  | nil => cases b <;> simp [sameBytes]
  | cons x xs ih =>
    cases b with
    | nil => simp [sameBytes]
    | cons y ys =>
      have hbyte : x.toUInt64 = y.toUInt64 ↔ x = y := by
        constructor
        · intro h
          exact UInt8.toUInt64_inj.mp h
        · intro h
          rw [h]
      simp only [sameBytes, Bool.and_eq_true, decide_eq_true_eq, hbyte, ih, List.cons.injEq]

/-- `dropW` is `List.drop` on the word's value. Rules out a field read from the wrong offset: the text of a `Meta`
frame is `dropW fr 12`, so a shifted origin would check the wrong bytes with `textOk`. -/
theorem dropW_eq (bs : List UInt8) (n : UInt64) : dropW bs n = bs.drop n.toNat := by
  induction bs generalizing n with
  | nil => simp [dropW]
  | cons b bs ih =>
    by_cases h : n = 0
    · subst h
      simp [dropW]
    · have hpos : 1 ≤ n.toNat := by
        have hne : n.toNat ≠ 0 := fun h0 => h (UInt64.toNat_inj.mp (by simpa using h0))
        omega
      have hsub : (n - 1).toNat = n.toNat - 1 := by
        rw [UInt64.toNat_sub_of_le]
        · rfl
        · exact UInt64.le_iff_toNat_le.mpr (by simpa using hpos)
      have hdrop : dropW (b :: bs) n = dropW bs (n - 1) := by simp [dropW, h]
      have hdec : n.toNat = (n.toNat - 1) + 1 := by omega
      have hrhs : List.drop n.toNat (b :: bs) = List.drop (n.toNat - 1) bs := by
        rw [show List.drop n.toNat (b :: bs) = List.drop (n.toNat - 1 + 1) (b :: bs) from
          congrArg (fun k => List.drop k (b :: bs)) hdec]
        rfl
      rw [hdrop, ih, hsub, hrhs]

/-- `byteAt bs i` is the `i`-th element of the list, widened to a word. Rules out a misread `byteAt` field: the
frame's fixed-width fields (`u16At`, `u32At` and the dates) are built from `byteAt`, so each one reads the bytes its
offset names. -/
theorem byteAt_eq (bs : List UInt8) (i : UInt64) : byteAt bs i = bs[i.toNat]?.map UInt8.toUInt64 := by
  have hfirst : ∀ l : List UInt8, firstByte l = l.head? := by
    intro l
    cases l <;> rfl
  unfold byteAt
  rw [hfirst, dropW_eq, List.head?_drop]
  generalize bs[i.toNat]? = o
  cases o <;> rfl

/-- `nearestNonT` is the first code point of the list that is not transparent, looked up in the table. Rules out a
joining context that stops at a non-transparent code point, or that fails to look through a `T` run: RFC 5892 A.1
(ZWNJ) turns on this lookup, and `joinsLeft` and `joinsRight` read the joining type it returns. -/
theorem nearestNonT_eq (tbl : RangeTree) (l : List UInt64) :
    nearestNonT tbl l = ((l.dropWhile fun c => decide (tbl.find c = transparent)).head?).map tbl.find := by
  induction l with
  | nil => simp [nearestNonT]
  | cons c rest ih =>
    by_cases h : tbl.find c = transparent
    · simp [nearestNonT, h, ih]
    · simp [nearestNonT, h]

end OpenCDR.IR.Verifier
