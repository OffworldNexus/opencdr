/-- Toy verifier for the wasm spike: 4-byte LE count, then `count` pairs (tag, value);
canonical value <= 127. Pure and total: no `panic!`, no `!` indexing, no closures, no `deriving Repr`.
Nat values stay below 2^31 (wasm32 small-Nat limit `LEAN_MAX_SMALL_NAT`): a non-zero top byte is rejected
before any arithmetic, so no bignum path is reachable. -/
def maxFrames : Nat := 1024

inductive Reject where
  | truncated | tooManyFrames | badTag | nonCanonical | trailingBytes
  deriving DecidableEq

def tagOk (t : UInt8) : Bool := t == 1 || t == 2

/-- Bounds-checked read: no panic path. -/
def byteAt (input : ByteArray) (i : Nat) : Option UInt8 :=
  if h : i < input.size then some (input[i]'h) else none

/-- Fuel-bounded loop: structural recursion on `fuel`, terminates by construction. -/
def frames (input : ByteArray) : Nat → Nat → Except Reject Nat
  | 0, pos => if pos == input.size then .ok pos else .error .trailingBytes
  | fuel + 1, pos =>
    match byteAt input pos, byteAt input (pos + 1) with
    | some t, some v =>
      if !tagOk t then .error .badTag
      else if v > 127 then .error .nonCanonical
      else frames input fuel (pos + 2)
    | _, _ => .error .truncated

def verify (input : ByteArray) : Except Reject Nat :=
  match byteAt input 0, byteAt input 1, byteAt input 2, byteAt input 3 with
  | some a, some b, some c, some d =>
    if d != 0 then .error .tooManyFrames
    else
      let n := a.toNat + 256 * b.toNat + 65536 * c.toNat
      if n > maxFrames then .error .tooManyFrames
      else match frames input n 4 with
        | .ok _ => .ok n
        | .error e => .error e
  | _, _, _, _ => .error .truncated

/-- Bounded work: an accepted count never exceeds `maxFrames`, so the loop runs at most that many steps. -/
theorem verify_bounded (input : ByteArray) : ∀ n, verify input = .ok n → n ≤ maxFrames := by
  intro n h
  unfold verify at h
  split at h
  · split at h
    · simp at h
    · dsimp only at h
      split at h
      · simp at h
      · split at h
        · simp only [Except.ok.injEq] at h
          subst h
          omega
        · simp at h
  · simp at h

/-- Every Nat built from the four header bytes stays below 2^24, so below the wasm32 small-Nat limit 2^31. -/
theorem count_lt (a b c : UInt8) : a.toNat + 256 * b.toNat + 65536 * c.toNat < 2 ^ 24 := by
  have ha := a.toNat_lt
  have hb := b.toNat_lt
  have hc := c.toNat_lt
  omega
