import OpenCDR.IR.Proofs.Sim.MetaValues
import OpenCDR.IR.Proofs.Sim.TextUtf8
import OpenCDR.IR.Proofs.Sim.Gcd

/-!
# The verifier's value reads and range checks, on the values (#87, slice B, `Meta`)

The word-level pieces of `Verifier.metaValueOk`, each as the spec reads it; `MetaKinds.lean` assembles them per kind:

* the reads of a `Meta` frame's value bytes are the spec's `field`s (`u16At_meta`, `u32At_meta`, `byteAt_meta`);
* the signed ranges are compared through a bias (`x ^^^ 2ⁿ⁻¹`), which `xor_top` turns into the two's complement
  reading `toInt` (S3: the UTC residue uses `65536 ≡ 1 (mod 15)`);
* the date, count and rational checks are the spec's conditions (`dateOk_eq`, `countOk_eq`, `ratOk_eq` from
  `ratOk_iff` of `Gcd.lean`).

Proof-only: no module of the verifier's closure imports it (`AuditCases.lean` checks that).
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier OpenCDR.IR.Proofs
open OpenCDR.IR.Text (Tables)

/-! ## Reads of the value bytes -/

/-- A value byte of a `Meta` frame, at offset `o ≥ 10`, is the byte `o − 10` of the value bytes. -/
theorem field_metaBody (i : Nat) (vb : List UInt8) (o w : Nat) (ho : 10 ≤ o) :
    field (metaBody i vb) o w = field vb (o - 10) w := by
  have e : o = 8 + (2 + (o - 10)) := by omega
  rw [e, field_frame_body, field_skip (by simp)]
  simp only [u16_length, Nat.add_sub_cancel_left]
  congr 1
  omega

/-- The value reads of a `Meta` frame are the spec's fields of its value bytes. -/
theorem u16At_meta (i : Nat) (vb : List UInt8) (o : UInt64) (ho : 10 ≤ o.toNat) (hw : o.toNat + 2 ≤ 4096) :
    u16At (metaBody i vb) o
      = if o.toNat + 2 ≤ 10 + vb.length then some (UInt64.ofNat (field vb (o.toNat - 10) 2)) else none := by
  rw [u16At_eq _ _ hw, metaBody_length, field_metaBody _ _ _ _ ho]

theorem u32At_meta (i : Nat) (vb : List UInt8) (o : UInt64) (ho : 10 ≤ o.toNat) (hw : o.toNat + 4 ≤ 4096) :
    u32At (metaBody i vb) o
      = if o.toNat + 4 ≤ 10 + vb.length then some (UInt64.ofNat (field vb (o.toNat - 10) 4)) else none := by
  rw [u32At_eq _ _ hw, metaBody_length, field_metaBody _ _ _ _ ho]

theorem byteAt_meta (i : Nat) (vb : List UInt8) (o : UInt64) (ho : 10 ≤ o.toNat) :
    byteAt (metaBody i vb) o
      = if o.toNat + 1 ≤ 10 + vb.length then some (UInt64.ofNat (field vb (o.toNat - 10) 1)) else none := by
  rw [byteAt_field, metaBody_length, field_metaBody _ _ _ _ ho]

/-! ## The bias of the signed ranges -/

/-- The 32-bit bias: `biased32 u` is `u + 2³¹` below `2³¹`, and `u − 2³¹` above (`xor_top`). -/
theorem biased32_toNat (u : UInt64) (hu : u.toNat < 4294967296) :
    (biased32 u).toNat = if u.toNat < 2147483648 then u.toNat + 2147483648 else u.toNat - 2147483648 := by
  unfold biased32
  rw [UInt64.toNat_xor, show (0x80000000 : UInt64).toNat = 2 ^ 31 from rfl,
    xor_top u.toNat 31 (by omega)]

/-- **The UTC offset check is the spec's (S3).** For a 16-bit word, the bias `z ^^^ 0x8000` keeps
`−720..840`, and the residue test is `z % 15` below `2¹⁵` and `(z − 1) % 15` above (`65536 ≡ 1 (mod 15)`). Rules out an
offset accepted outside the range or off the quarter hour. -/
theorem utcOk_eq (z : UInt64) (hz : z.toNat < 65536) :
    utcOk z = (intIn (toInt 16 z.toNat) (-720) 840 && toInt 16 z.toNat % 15 == 0) := by
  unfold utcOk intIn toInt
  have hx : (z ^^^ 0x8000).toNat = if z.toNat < 32768 then z.toNat + 32768 else z.toNat - 32768 := by
    rw [UInt64.toNat_xor, show (0x8000 : UInt64).toNat = 2 ^ 15 from rfl, xor_top z.toNat 15 (by omega)]
  simp only [leW_eq, hx, decide_eq_toNat, UInt64.toNat_mod, UInt64.reduceToNat, Nat.reducePow,
    Nat.reduceSub]
  by_cases h : z.toNat < 32768
  · have h2 : ¬ 32768 ≤ z.toNat := by omega
    simp only [h, h2, ↓reduceIte, decide_false, Bool.false_eq_true]
    rw [Bool.eq_iff_iff]
    simp only [Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
    omega
  · have h2 : 32768 ≤ z.toNat := by omega
    have hs : (z - 1).toNat = z.toNat - 1 := toNat_sub_of_le' z 1 (by simp; omega)
    simp only [h, h2, ↓reduceIte, decide_true, hs]
    rw [Bool.eq_iff_iff]
    simp only [Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
    omega

/-- The 32-bit signed range check through the bias: `−m ≤ toInt 32 u ≤ m`. Rules out a GPS or altitude bound off by
the bias. -/
theorem biased_range (u : UInt64) (hu : u.toNat < 4294967296) (m : Nat) (hm : m < 2147483648) :
    (leW (UInt64.ofNat (2147483648 - m)) (biased32 u) && leW (biased32 u) (UInt64.ofNat (2147483648 + m)))
      = intIn (toInt 32 u.toNat) (-(m : Int)) m := by
  simp only [leW_eq, biased32_toNat u hu, toNat_ofNat_lt' _ (show 2147483648 - m < 2 ^ 64 by omega),
    toNat_ofNat_lt' _ (show 2147483648 + m < 2 ^ 64 by omega), intIn, toInt, Nat.reducePow, Nat.reduceSub]
  rw [Bool.eq_iff_iff]
  simp only [Bool.and_eq_true, decide_eq_true_eq]
  split <;> simp only [decide_eq_true_eq, Int.reducePow] <;> omega

/-- The GPS check, as the spec's ranges on the two's complement readings. -/
theorem gpsOk_eq (lat lon : UInt64) (ha : lat.toNat < 4294967296) (hb : lon.toNat < 4294967296) :
    gpsOk lat lon
      = (intIn (toInt 32 lat.toNat) (-900000000) 900000000 && intIn (toInt 32 lon.toNat) (-1800000000) 1800000000) := by
  have e1 : (leW 1247483648 (biased32 lat) && leW (biased32 lat) 3047483648)
      = intIn (toInt 32 lat.toNat) (-900000000) 900000000 := biased_range lat ha 900000000 (by decide)
  have e2 : (leW 347483648 (biased32 lon) && leW (biased32 lon) 3947483648)
      = intIn (toInt 32 lon.toNat) (-1800000000) 1800000000 := biased_range lon hb 1800000000 (by decide)
  unfold gpsOk
  rw [← e1, ← e2]
  simp only [Bool.and_assoc]

/-- The altitude check, as the spec's range on the two's complement reading. -/
theorem altitudeOk_eq (z : UInt64) (hz : z.toNat < 4294967296) :
    altitudeOk z = intIn (toInt 32 z.toNat) (-1000000000) 1000000000 := by
  have e : (leW 1147483648 (biased32 z) && leW (biased32 z) 3147483648)
      = intIn (toInt 32 z.toNat) (-1000000000) 1000000000 := biased_range z hz 1000000000 (by decide)
  unfold altitudeOk
  rw [← e]

/-- The count check, as the spec's range. -/
theorem countOk_eq (n : UInt64) : countOk n = (1 ≤ n.toNat && n.toNat ≤ 16777215) := by
  simp only [countOk, leW_eq, UInt64.reduceToNat]

/-- The rational check, as the spec's condition (`ratOk_iff`, the Lamé bound of `Gcd.lean`). -/
theorem ratOk_eq (n d : UInt64) (hn : n.toNat < 2 ^ 32) (hd : d.toNat < 2 ^ 32) :
    ratOk n d = (1 ≤ n.toNat && n.toNat < 2 ^ 32 && 1 ≤ d.toNat && d.toNat < 2 ^ 32
      && Nat.gcd n.toNat d.toNat == 1) := by
  rw [Bool.eq_iff_iff, ratOk_iff n d hn hd]
  simp only [Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
  omega

/-- The days of a month, as the spec's `daysIn` (leap years included). Rules out 29 February of a common year. -/
theorem daysIn_toNat (y mo : UInt64) : (Verifier.daysIn y mo).toNat = OpenCDR.IR.daysIn y.toNat mo.toNat := by
  unfold Verifier.daysIn OpenCDR.IR.daysIn Verifier.leapYear OpenCDR.IR.isLeap
  simp only [decide_eq_toNat, UInt64.toNat_mod]
  simp only [UInt64.reduceToNat]
  by_cases h2 : mo.toNat = 2
  · simp only [h2, beq_self_eq_true, ↓reduceIte]
    split <;> (try split) <;> simp_all
  · have h2' : (mo.toNat == 2) = false := by simpa using h2
    simp only [h2', Bool.false_eq_true, ↓reduceIte]
    split <;> (try split) <;> simp_all

/-- The date check, as the spec's conjunction. -/
theorem dateOk_eq (y mo d h mi s : UInt64) :
    dateOk y mo d h mi s = (1 ≤ y.toNat && y.toNat ≤ 9999 && 1 ≤ mo.toNat && mo.toNat ≤ 12 && 1 ≤ d.toNat
      && d.toNat ≤ OpenCDR.IR.daysIn y.toNat mo.toNat && h.toNat ≤ 23 && mi.toNat ≤ 59 && s.toNat ≤ 59) := by
  simp only [dateOk, leW_eq, daysIn_toNat, UInt64.reduceToNat]
end OpenCDR.IR.Proofs.Sim
