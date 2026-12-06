import OpenCDR.IR.Wire

/-! Little-endian fields read back: `field` at the offset of a value written by `le` returns the
value modulo its width. The `scoped` simp set stays inside `OpenCDR.IR.Proofs`: a proof elsewhere
(#87's T1 and T2) gets it with `open OpenCDR.IR.Proofs`. -/

namespace OpenCDR.IR.Proofs

open OpenCDR.IR

theorem le_length : ∀ (k n : Nat), (le n k).length = k
  | 0, _ => rfl
  | k + 1, n => by simp [le, le_length k]

theorem leNat_le : ∀ (k n : Nat), leNat (le n k) = n % 256 ^ k
  | 0, n => by simp [le, leNat, Nat.mod_one]
  | k + 1, n => by
    simp only [le, leNat, leNat_le k, UInt8.toNat_ofNat', Nat.reducePow, Nat.mod_mod]
    rw [Nat.pow_succ', Nat.mod_mul]

@[scoped simp] theorem u8_length (n : Nat) : (u8 n).length = 1 := le_length 1 n
@[scoped simp] theorem u16_length (n : Nat) : (u16 n).length = 2 := le_length 2 n
@[scoped simp] theorem u32_length (n : Nat) : (u32 n).length = 4 := le_length 4 n
@[scoped simp] theorem u64_length (n : Nat) : (u64 n).length = 8 := le_length 8 n
@[scoped simp] theorem i16_length (z : Int) : (i16 z).length = 2 := le_length 2 _
@[scoped simp] theorem i32_length (z : Int) : (i32 z).length = 4 := le_length 4 _

theorem field_left {xs ys : List UInt8} {off w : Nat} (h : off + w ≤ xs.length) :
    field (xs ++ ys) off w = field xs off w := by
  unfold field
  rw [List.drop_append_of_le_length (by omega), List.take_append_of_le_length (by simp; omega)]

theorem field_skip {xs ys : List UInt8} {off w : Nat} (h : xs.length ≤ off) :
    field (xs ++ ys) off w = field ys (off - xs.length) w := by
  unfold field
  rw [List.drop_append, List.drop_eq_nil_of_le h, List.nil_append]

theorem field_le (n k : Nat) : field (le n k) 0 k = n % 256 ^ k := by
  unfold field
  rw [List.drop_zero, List.take_of_length_le (by simp [le_length]), leNat_le]

@[scoped simp] theorem field_u8 (n : Nat) : field (u8 n) 0 1 = n % 256 := field_le n 1
@[scoped simp] theorem field_u16 (n : Nat) : field (u16 n) 0 2 = n % 65536 := field_le n 2
@[scoped simp] theorem field_u32 (n : Nat) : field (u32 n) 0 4 = n % 4294967296 :=
  field_le n 4

end OpenCDR.IR.Proofs
