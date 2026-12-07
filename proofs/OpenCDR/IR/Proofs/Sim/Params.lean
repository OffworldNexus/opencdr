import OpenCDR.IR.Spec
import OpenCDR.IR.Verifier.Layout
import OpenCDR.IR.Proofs.Sim.Words

/-!
# The 32 parameter bytes: `decodeParams` accepts exactly the spec's `Params.ok` (#87, T1/T2 layer 1b)

`Layout.decodeParams` reads the 32 parameter bytes as four little-endian words and refuses unless the
checks of ADR-0002 decision 8 and #181 hold. This module proves that it accepts a byte string exactly
when the spec's parameters are valid and serialise to those bytes (`Params.bytes`):

* `decodeParams_eq`: the decoder is `if decCond then some decVP else none` (its own test and value,
  copied from `Layout.lean` and checked by unfolding).
* `decCond_iff_words`: the decoder's test on the four words is the arithmetic reading of its checks.
* the field lemmas (`le_field`, `bytes_split`, `bytes_encode`, `raw_words`), the mask facts (`and224_iff`,
  `and16_iff`, `and1_iff`, `and8_iff`) and the spec's colour-space and alpha-twin tests (`colourFits_iff`,
  `spec_colorFits`, `spec_alphaTwin`).

The byte-block iffs (`decCond_iff_bytes`, `ok_paramsOf`, `NCf_of_params`, `decodeParams_iff`,
`decodeParams_sound`) are in `ParamsBytes.lean`. Rules out a block the decoder accepts that the spec refuses,
and a valid block it refuses, once the bytes are read.
-/

namespace OpenCDR.IR.Proofs.Sim

open OpenCDR.IR OpenCDR.IR.Verifier

/-! ## The decoder, as the proofs see it -/

/-- The decoder's acceptance test, as written in `Layout.decodeParams` (the `need` of that function). -/
def decCond (raw : RawParams) : Bool :=
  let flags := (raw.w1 >>> 48) &&& 0xFFFF
  decide ((raw.w0 &&& 0xFFFF) = 1) && decide (((raw.w0 >>> 16) &&& 0xFFFF) = 1)
    && decide ((flags &&& 0xE0) = 0) && leW ((flags >>> 1) &&& 3) 2
    && leW (raw.w0 >>> 32) 65535 && leW (raw.w1 &&& 0xFFFFFFFF) 65535
    && colourFits ((raw.w1 >>> 32) &&& 0xFFFF) (flags >>> 8)
    && (!decide ((flags &&& 16) = 16) || isRGB (flags >>> 8))
    && decide ((raw.w3 >>> 14) = 0)
    && (!decide (((flags >>> 1) &&& 3) = 0) || decide (raw.w3 = 0))
    && (!decide (raw.w3 = 0) || decide (((flags >>> 1) &&& 3) = 0))

/-- The decoder's value, as written in `Layout.decodeParams`. -/
def decVP (raw : RawParams) : VParams :=
  let flags := (raw.w1 >>> 48) &&& 0xFFFF
  { maxWidth := raw.w0 >>> 32
    maxHeight := raw.w1 &&& 0xFFFFFFFF
    colour := (raw.w1 >>> 32) &&& 0xFFFF
    layout := flags >>> 8
    animation := decide ((flags &&& 1) = 1)
    metaMode := (flags >>> 1) &&& 3
    pages := decide ((flags &&& 8) = 8)
    alphaTwin := decide ((flags &&& 16) = 16)
    maxPixels := raw.w2
    metaMask := raw.w3 }

/-- The decoder is its test followed by its value. Rules out a decoder whose `need` differs from the test
the statements below are about. -/
theorem decodeParams_eq (raw : RawParams) :
    decodeParams raw = if decCond raw = true then some (decVP raw) else none := by
  unfold decodeParams decCond decVP
  simp only [need]
  split <;> simp_all

/-! ## `UInt64` tests against plain bounds -/

theorem pixelBytes_ne_zero (c : UInt64) : pixelBytes c ≠ 0 ↔ (1 ≤ c.toNat ∧ c.toNat ≤ 8) := by
  unfold pixelBytes
  simp only [decide_eq_true_eq, ← UInt64.toNat_inj, UInt64.toNat_ofNat, Nat.reducePow, Nat.reduceMod]
  generalize c.toNat = n
  repeat' split
  all_goals (constructor <;> intro h <;> simp_all <;> omega)

/-- A colour space is enabled exactly for the codes 1 and 2 (`colourMinDepth` is nonzero there). Rules out
an enabled colour space that the spec's `ColorSpace` table does not enable. -/
theorem colourMinDepth_ne_zero (cs : UInt64) :
    colourMinDepth cs ≠ 0 ↔ (cs.toNat = 1 ∨ cs.toNat = 2) := by
  unfold colourMinDepth
  simp only [Bool.or_eq_true, decide_eq_true_eq, ← UInt64.toNat_inj, UInt64.toNat_ofNat,
    Nat.reducePow, Nat.reduceMod]
  generalize cs.toNat = n
  repeat' split
  all_goals (constructor <;> intro h <;> simp_all <;> omega)

theorem depthBytes_pos (l : UInt64) : 1 ≤ (depthBytes l).toNat := by
  unfold depthBytes
  split <;> decide

/-- **`colourFits` is the spec's colour-space test.** Rules out a colour space enabled with a layout the
table does not carry, and a layout of any depth that a colour space refuses. -/
theorem colourFits_iff (cs l : UInt64) :
    colourFits cs l = true ↔ ((cs.toNat = 1 ∨ cs.toNat = 2) ∧ 1 ≤ l.toNat ∧ l.toNat ≤ 8) := by
  unfold colourFits
  have hc := colourMinDepth_ne_zero cs
  have hp := pixelBytes_ne_zero l
  have hle : (cs.toNat = 1 ∨ cs.toNat = 2) → (colourMinDepth cs).toNat ≤ (depthBytes l).toNat := by
    intro h
    have hone : colourMinDepth cs = 1 := by
      unfold colourMinDepth
      rcases h with h | h
      · have e : cs = 1 := UInt64.toNat_inj.mp (by rw [h]; rfl)
        simp [e]
      · have e : cs = 2 := UInt64.toNat_inj.mp (by rw [h]; rfl)
        simp [e]
    have hd := depthBytes_pos l
    have h1 : (1 : UInt64).toNat = 1 := rfl
    rw [hone, h1]; exact hd
  simp only [Bool.and_eq_true, decide_eq_true_eq, leW_iff, ne_eq]
  constructor
  · rintro ⟨⟨h1, h2⟩, h3⟩
    exact ⟨hc.mp h1, (hp.mp h2)⟩
  · rintro ⟨h1, h2⟩
    exact ⟨⟨hc.mpr h1, fun h => hp.mpr h2 h⟩, hle h1⟩

/-- **`isRGB` is the RGB layouts of v1** (codes 1 and 5). -/
theorem isRGB_iff (c : UInt64) : isRGB c = true ↔ (c.toNat = 1 ∨ c.toNat = 5) := by
  unfold isRGB
  simp only [Bool.or_eq_true, decide_eq_true_eq, ← UInt64.toNat_inj, UInt64.toNat_ofNat,
    Nat.reducePow, Nat.reduceMod]

/-! ## Masks and flags as arithmetic -/

/-- A mask below 256 reads only the low byte of its operand. Rules out a flag test that looks at bits above
the byte, which the parameter flags (a 16-bit word) would otherwise change. -/
theorem and_mod_byte (x m : Nat) (hm : m < 256) : x &&& m = (x % 256) &&& m := by
  have hlt : x &&& m < 2 ^ 8 := Nat.and_lt_two_pow x (by simpa using hm)
  have h1 : (x &&& m) % 2 ^ 8 = (x % 2 ^ 8) &&& (m % 2 ^ 8) := Nat.and_mod_two_pow
  have h2 : m % 2 ^ 8 = m := Nat.mod_eq_of_lt (by simpa using hm)
  have h3 : (x &&& m) % 2 ^ 8 = x &&& m := Nat.mod_eq_of_lt hlt
  rw [h3, h2] at h1
  exact h1

/-- The flag bits of one byte `L`: each test of the decoder (reserved bits 5-7, the alpha twin, the pages,
the animation) is the arithmetic reading of its bit, and the byte is the sum of its bits. Rules out a misread
flag for any byte value. -/
theorem flag_bits : ∀ L, L < 256 →
    (L &&& 224 = 0 ↔ L / 32 % 8 = 0) ∧ (L &&& 16 = 16 ↔ L / 16 % 2 = 1)
    ∧ (L &&& 8 = 8 ↔ L / 8 % 2 = 1) ∧ (L &&& 1 = 1 ↔ L % 2 = 1)
    ∧ L = L % 2 + 2 * ((L / 2) % 4) + 8 * (L / 8 % 2) + 16 * (L / 16 % 2) + 32 * (L / 32 % 8) := by
  decide +kernel

theorem and65535 (x : Nat) : x &&& 65535 = x % 65536 := Nat.and_two_pow_sub_one_eq_mod x 16

theorem and4294967295 (x : Nat) : x &&& 4294967295 = x % 4294967296 :=
  Nat.and_two_pow_sub_one_eq_mod x 32

theorem and3 (x : Nat) : x &&& 3 = x % 4 := Nat.and_two_pow_sub_one_eq_mod x 2

/-- The reserved flag bits (5-7) of a 16-bit flags word are zero exactly when the bits of its low byte say so.
Rules out a flags word with a reserved bit set being accepted. -/
theorem and224_iff (x : Nat) : x &&& 224 = 0 ↔ (x / 32) % 8 = 0 := by
  rw [and_mod_byte x 224 (by decide)]
  have := (flag_bits (x % 256) (Nat.mod_lt _ (by decide))).1
  have e : (x % 256) / 32 % 8 = x / 32 % 8 := by omega
  rw [this, e]

/-- The alpha-twin bit of a 16-bit flags word, read from its low byte. -/
theorem and16_iff (x : Nat) : x &&& 16 = 16 ↔ (x / 16) % 2 = 1 := by
  rw [and_mod_byte x 16 (by decide)]
  have := (flag_bits (x % 256) (Nat.mod_lt _ (by decide))).2.1
  have e : (x % 256) / 16 % 2 = x / 16 % 2 := by omega
  rw [this, e]

/-! ## The byte fields of the parameter block -/

/-- A field read back as the little-endian encoding of its own value. -/
theorem le_field (bs : List UInt8) (i k : Nat) (h : i + k ≤ bs.length) :
    le (OpenCDR.IR.field bs i k) k = (bs.drop i).take k := by
  have hl : ((bs.drop i).take k).length = k := by
    simp only [List.length_take, List.length_drop]; omega
  have := le_leNat ((bs.drop i).take k)
  rw [hl] at this
  exact this

/-- The bytes from `o` on are the little-endian field of the next `a` bytes, then the rest: a frame cut into its
fields. Rules out a value whose bytes the fields the verifier reads do not determine (`value_spec`). -/
theorem drop_split (vb : List UInt8) (o a : Nat) (h : o + a ≤ vb.length) :
    vb.drop o = le (field vb o a) a ++ vb.drop (o + a) := by
  rw [le_field vb o a h, ← List.drop_drop, List.take_append_drop]

/-- The 32 bytes are the ten little-endian fields of the parameter block (the segments of `bytes_split`). -/
theorem bytes_split (b : List UInt8) (hb : b.length = 32) :
    b = b.take 2 ++ (b.drop 2).take 2 ++ (b.drop 4).take 4 ++ (b.drop 8).take 4 ++ (b.drop 12).take 2
      ++ (b.drop 14).take 2 ++ (b.drop 16).take 8 ++ (b.drop 24).take 2 ++ (b.drop 26).take 2
      ++ (b.drop 28).take 4 := by
  have s1 : (b.drop 0).take 2 ++ b.drop (0 + 2) = b.drop 0 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s2 : (b.drop 2).take 2 ++ b.drop (2 + 2) = b.drop 2 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s3 : (b.drop 4).take 4 ++ b.drop (4 + 4) = b.drop 4 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s4 : (b.drop 8).take 4 ++ b.drop (8 + 4) = b.drop 8 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s5 : (b.drop 12).take 2 ++ b.drop (12 + 2) = b.drop 12 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s6 : (b.drop 14).take 2 ++ b.drop (14 + 2) = b.drop 14 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s7 : (b.drop 16).take 8 ++ b.drop (16 + 8) = b.drop 16 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s8 : (b.drop 24).take 2 ++ b.drop (24 + 2) = b.drop 24 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s9 : (b.drop 26).take 2 ++ b.drop (26 + 2) = b.drop 26 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  have s10 : (b.drop 28).take 4 ++ b.drop (28 + 4) = b.drop 28 := by
    rw [← List.drop_drop]; exact List.take_append_drop _ _
  simp only [Nat.zero_add, List.drop_zero] at s1
  have e : b.drop 32 = [] := List.drop_of_length_le (by omega)
  simp only [show (2:Nat) + 2 = 4 from rfl, show (4:Nat) + 4 = 8 from rfl, show (8:Nat) + 4 = 12 from rfl,
    show (12:Nat) + 2 = 14 from rfl, show (14:Nat) + 2 = 16 from rfl, show (16:Nat) + 8 = 24 from rfl,
    show (24:Nat) + 2 = 26 from rfl, show (26:Nat) + 2 = 28 from rfl, show (28:Nat) + 4 = 32 from rfl,
    e] at s2 s3 s4 s5 s6 s7 s8 s9 s10
  have s10' : (b.drop 28).take 4 = b.drop 28 := by simpa using s10
  simp only [List.append_assoc, s10', s9, s8, s7, s6, s5, s4, s3, s2, s1]

theorem bytes_encode (b : List UInt8) (hb : b.length = 32) :
    b = le (OpenCDR.IR.field b 0 2) 2 ++ le (OpenCDR.IR.field b 2 2) 2
      ++ le (OpenCDR.IR.field b 4 4) 4 ++ le (OpenCDR.IR.field b 8 4) 4
      ++ le (OpenCDR.IR.field b 12 2) 2 ++ le (OpenCDR.IR.field b 14 2) 2
      ++ le (OpenCDR.IR.field b 16 8) 8 ++ le (OpenCDR.IR.field b 24 2) 2
      ++ le (OpenCDR.IR.field b 26 2) 2 ++ le (OpenCDR.IR.field b 28 4) 4 := by
  rw [le_field b 0 2 (by omega), le_field b 2 2 (by omega), le_field b 4 4 (by omega),
    le_field b 8 4 (by omega), le_field b 12 2 (by omega), le_field b 14 2 (by omega),
    le_field b 16 8 (by omega), le_field b 24 2 (by omega), le_field b 26 2 (by omega),
    le_field b 28 4 (by omega), List.drop_zero]
  exact bytes_split b hb

/-- A field of eight bytes is its `UInt64` word. Rules out a word that wraps: `field_lt` gives the bound. -/
theorem toNat_word8 (b : List UInt8) (i : Nat) :
    (UInt64.ofNat (OpenCDR.IR.field b i 8)).toNat = OpenCDR.IR.field b i 8 := by
  rw [UInt64.toNat_ofNat']
  apply Nat.mod_eq_of_lt
  have h := field_lt b i 8
  have e : (256 : Nat) ^ 8 = 2 ^ 64 := rfl
  rw [e] at h; exact h

/-- The four `UInt64` words of the parameter bytes, as their fields. Rules out a word read from a shifted
offset: each is the split of its fields (`field_split`). -/
theorem raw_words (b : List UInt8) (hb : b.length = 32) :
    (RawParams.ofBytes b).w0.toNat = OpenCDR.IR.field b 0 2 + 65536 * OpenCDR.IR.field b 2 2
        + 4294967296 * OpenCDR.IR.field b 4 4 ∧
    (RawParams.ofBytes b).w1.toNat = OpenCDR.IR.field b 8 4 + 4294967296 * OpenCDR.IR.field b 12 2
        + 281474976710656 * OpenCDR.IR.field b 14 2 ∧
    (RawParams.ofBytes b).w2.toNat = OpenCDR.IR.field b 16 8 ∧
    (RawParams.ofBytes b).w3.toNat = OpenCDR.IR.field b 24 2 + 65536 * OpenCDR.IR.field b 26 2
        + 4294967296 * OpenCDR.IR.field b 28 4 := by
  have p4 : (256 : Nat) ^ 4 = 4294967296 := rfl
  have p2 : (256 : Nat) ^ 2 = 65536 := rfl
  have e0 : OpenCDR.IR.field b 0 8 = OpenCDR.IR.field b 0 2 + 65536 * OpenCDR.IR.field b 2 2
      + 4294967296 * OpenCDR.IR.field b 4 4 := by
    have e1 : OpenCDR.IR.field b 0 8 = OpenCDR.IR.field b 0 4 + 256 ^ 4 * OpenCDR.IR.field b 4 4 :=
      field_split b 0 4 4 (by omega)
    have e2 : OpenCDR.IR.field b 0 4 = OpenCDR.IR.field b 0 2 + 256 ^ 2 * OpenCDR.IR.field b 2 2 :=
      field_split b 0 2 2 (by omega)
    rw [e1, e2, p4, p2]
  have e1' : OpenCDR.IR.field b 8 8 = OpenCDR.IR.field b 8 4 + 4294967296 * OpenCDR.IR.field b 12 2
      + 281474976710656 * OpenCDR.IR.field b 14 2 := by
    have e1 : OpenCDR.IR.field b 8 8 = OpenCDR.IR.field b 8 4 + 256 ^ 4 * OpenCDR.IR.field b 12 4 :=
      field_split b 8 4 4 (by omega)
    have e2 : OpenCDR.IR.field b 12 4 = OpenCDR.IR.field b 12 2 + 256 ^ 2 * OpenCDR.IR.field b 14 2 :=
      field_split b 12 2 2 (by omega)
    rw [e1, e2, p4, p2]; omega
  have e3 : OpenCDR.IR.field b 24 8 = OpenCDR.IR.field b 24 2 + 65536 * OpenCDR.IR.field b 26 2
      + 4294967296 * OpenCDR.IR.field b 28 4 := by
    have e1 : OpenCDR.IR.field b 24 8 = OpenCDR.IR.field b 24 2 + 256 ^ 2 * OpenCDR.IR.field b 26 6 :=
      field_split b 24 2 6 (by omega)
    have e2 : OpenCDR.IR.field b 26 6 = OpenCDR.IR.field b 26 2 + 256 ^ 2 * OpenCDR.IR.field b 28 4 :=
      field_split b 26 2 4 (by omega)
    rw [e1, e2, p2]; omega
  unfold RawParams.ofBytes
  refine ⟨?_, ?_, ?_, ?_⟩
  · rw [toNat_word8, e0]
  · rw [toNat_word8, e1']
  · rw [toNat_word8]
  · rw [toNat_word8, e3]

/-! ## The decoder's test on the four words -/

/-- The nine fields of a parameter block as naturals (`V0 … Z1`: the byte fields, bounded by their widths), with the
four word equations of `raw_words`. Bundled so that `decCond_iff_words` takes the block, not nineteen binders. Rules
out a word the bytes do not split into: the equations are the only link between the decoder's words and the fields. -/
structure ParamWords (r : RawParams) where
  V0 : Nat
  V1 : Nat
  W : Nat
  H : Nat
  CS : Nat
  FL : Nat
  MK : Nat
  Z0 : Nat
  Z1 : Nat
  h0 : r.w0.toNat = V0 + 65536 * V1 + 4294967296 * W
  h1 : r.w1.toNat = H + 4294967296 * CS + 281474976710656 * FL
  h3 : r.w3.toNat = MK + 65536 * Z0 + 4294967296 * Z1
  bV0 : V0 < 65536
  bV1 : V1 < 65536
  bW : W < 4294967296
  bH : H < 4294967296
  bCS : CS < 65536
  bFL : FL < 65536

/-- **The decoder's test is arithmetic on the words.** Given the nine fields of the parameter block (`ParamWords`),
`decCond` holds exactly when the ADR-0002 and #181 checks do. Rules out a check that reads a word at the wrong shift
or mask: each word is split by its own shifts in the statement. -/
theorem decCond_iff_words (r : RawParams) (pw : ParamWords r) :
    decCond r = true ↔
      (pw.V0 = 1 ∧ pw.V1 = 1 ∧ (pw.FL / 32) % 8 = 0 ∧ (pw.FL / 2) % 4 ≤ 2 ∧ pw.W ≤ 65535 ∧ pw.H ≤ 65535
        ∧ ((pw.CS = 1 ∨ pw.CS = 2) ∧ 1 ≤ pw.FL / 256 ∧ pw.FL / 256 ≤ 8)
        ∧ ((pw.FL / 16) % 2 = 1 → (pw.FL / 256 = 1 ∨ pw.FL / 256 = 5))
        ∧ pw.MK + 65536 * pw.Z0 + 4294967296 * pw.Z1 < 16384
        ∧ ((pw.FL / 2) % 4 = 0 ↔ pw.MK + 65536 * pw.Z0 + 4294967296 * pw.Z1 = 0)) := by
  obtain ⟨V0, V1, W, H, CS, FL, MK, Z0, Z1, h0, h1, h3, bV0, bV1, bW, bH, bCS, bFL⟩ := pw
  unfold decCond
  simp only [Bool.and_eq_true, Bool.or_eq_true, Bool.not_eq_true', decide_eq_true_eq,
    decide_eq_false_iff_not, ← UInt64.toNat_inj, UInt64.toNat_and, UInt64.toNat_shiftRight,
    UInt64.toNat_ofNat, Nat.reducePow, Nat.reduceMod, leW_iff, colourFits_iff, isRGB_iff,
    Nat.shiftRight_eq_div_pow, h0, h1, h3, and65535, and4294967295, and3, and224_iff, and16_iff]
  omega

/-! ## The spec's colour-space and alpha-twin tests, over `Profile.v1` -/

/-- The spec's colour-space test over IR v1: colour spaces 1 and 2, and a layout code 1 to 8. Rules out a
spec test that enables a colour space or a layout the table does not carry. -/
theorem layouts_isSome (l : Nat) : (layoutsV1.lookup l).isSome = true ↔ (1 ≤ l ∧ l ≤ 8) := by
  by_cases h : 1 ≤ l ∧ l ≤ 8
  · have hc : l = 1 ∨ l = 2 ∨ l = 3 ∨ l = 4 ∨ l = 5 ∨ l = 6 ∨ l = 7 ∨ l = 8 := by omega
    rcases hc with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> decide
  · have n1 : l ≠ 1 := by omega
    have n2 : l ≠ 2 := by omega
    have n3 : l ≠ 3 := by omega
    have n4 : l ≠ 4 := by omega
    have n5 : l ≠ 5 := by omega
    have n6 : l ≠ 6 := by omega
    have n7 : l ≠ 7 := by omega
    have n8 : l ≠ 8 := by omega
    have b1 : (l == 1) = false := by simp [n1]
    have b2 : (l == 2) = false := by simp [n2]
    have b3 : (l == 3) = false := by simp [n3]
    have b4 : (l == 4) = false := by simp [n4]
    have b5 : (l == 5) = false := by simp [n5]
    have b6 : (l == 6) = false := by simp [n6]
    have b7 : (l == 7) = false := by simp [n7]
    have b8 : (l == 8) = false := by simp [n8]
    have none : layoutsV1.lookup l = none := by
      simp [layoutsV1, List.lookup, b1, b2, b3, b4, b5, b6, b7, b8]
    rw [none]; simp [h]

/-- **The spec's colour-space test over IR v1**: colour spaces 1 and 2, and a layout code 1 to 8 (every
layout's depth is at least the enabled spaces' 8 bits). Rules out a spec test that enables a colour space
or a layout the table does not carry. -/
theorem spec_colorFits (T : Text.Tables) (cs l : Nat) :
    (Profile.v1 T).colorFits cs l = true ↔ ((cs = 1 ∨ cs = 2) ∧ 1 ≤ l ∧ l ≤ 8) := by
  have hL := layouts_isSome l
  unfold Profile.colorFits Profile.v1
  by_cases h2 : 1 ≤ l ∧ l ≤ 8
  · obtain ⟨x, hx⟩ : ∃ x, layoutsV1.lookup l = some x := Option.isSome_iff_exists.mp (hL.mpr h2)
    rw [hx]
    by_cases h1 : cs = 1 ∨ cs = 2
    · rcases h1 with rfl | rfl <;> simp [colorSpacesV1, List.lookup, h2] <;>
        (rcases x with ⟨c, d⟩; cases d <;> simp [Depth.bytes])
    · have hn1 : cs ≠ 1 := by omega
      have hn2 : cs ≠ 2 := by omega
      have b1 : (cs == 1) = false := by simp [hn1]
      have b2 : (cs == 2) = false := by simp [hn2]
      simp [colorSpacesV1, List.lookup, b1, b2, h1]
  · have hn : layoutsV1.lookup l = none := by
      cases hx : layoutsV1.lookup l with
      | none => rfl
      | some x => exact absurd (hL.mp (by rw [hx]; rfl)) h2
    rw [hn]
    simp [h2]

/-- The spec's alpha-twin test over IR v1 (codes 1 and 5 have a twin), for every layout code of a flags byte. -/
theorem spec_alphaTwin (T : Text.Tables) (m : Nat) (hm : m < 256) :
    (Profile.v1 T).hasAlphaTwin m = true ↔ (m = 1 ∨ m = 5) := by
  have key : ∀ k, k < 256 → (alphaTwinIn layoutsV1 k = true ↔ (k = 1 ∨ k = 5)) := by
    decide +kernel
  exact key m hm

end OpenCDR.IR.Proofs.Sim
