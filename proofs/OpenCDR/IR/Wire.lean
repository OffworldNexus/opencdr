set_option compiler.extract_closed false

/-!
# Wire constants and little-endian fields (IR v1)

Shared by the spec and by the ABI model; contains no rule about what is accepted.
The verifier may import this module and `Abi.lean`, never `Spec.lean` or `Text.lean`.
-/

namespace OpenCDR.IR

/-! ## Constants of IR v1 -/

def IR_VERSION : Nat := 1
def KIND_IMAGE : Nat := 1
/-- Largest `Rows` body: 2^19, the smallest power of two holding one row of the widest, deepest
layout (65,535 × 8 = 524,280 bytes). Fixed by the strategist at ADR-0004 acceptance for the
#125/#128 amendment (ADR-0002 pinned 262,144). -/
def BAND_BYTES : Nat := 524288
/-- Every frame other than `Rows` is at most this long and is seen whole by the verifier. -/
def CONTROL_WINDOW : Nat := 4096
def FRAME_HEADER : Nat := 8
def MAX_FRAME_BYTES : Nat := FRAME_HEADER + BAND_BYTES
def MAX_SIDE : Nat := 65535
def MAX_DELAY_MS : Nat := 655350
def MAX_LOOP : Nat := 65535

def TAG_BEGIN : Nat := 0x0001
def TAG_END : Nat := 0x0002
def TAG_HEADER : Nat := 0x0101
def TAG_META : Nat := 0x0102
def TAG_FRAMESTART : Nat := 0x0103
def TAG_ROWS : Nat := 0x0104

/-- `"OCIR"`, written as these four bytes in this order. -/
def MAGIC : List UInt8 := [0x4F, 0x43, 0x49, 0x52]

/-! ## Little-endian fields and frames -/

def le (n : Nat) : Nat → List UInt8
  | 0 => []
  | k + 1 => UInt8.ofNat (n % 256) :: le (n / 256) k

def u8 (n : Nat) : List UInt8 := le n 1
def u16 (n : Nat) : List UInt8 := le n 2
def u32 (n : Nat) : List UInt8 := le n 4
def u64 (n : Nat) : List UInt8 := le n 8
def i16 (z : Int) : List UInt8 := le (z % 65536).toNat 2
def i32 (z : Int) : List UInt8 := le (z % 4294967296).toNat 4

abbrev Frame := List UInt8

def frame (tag : Nat) (body : List UInt8) : Frame := u32 tag ++ u32 body.length ++ body

def leNat : List UInt8 → Nat
  | [] => 0
  | b :: rest => b.toNat + 256 * leNat rest

def field (bs : List UInt8) (offset width : Nat) : Nat := leNat ((bs.drop offset).take width)

end OpenCDR.IR
