import OpenCDR.IR.Verifier.Bytes
import OpenCDR.IR.Verifier.Predicate

set_option compiler.extract_closed false

/-!
# Typed metadata: the 14 fields of the closed table (design §4.6, ADR-0002 decision 5)

A `Meta` frame is `tag u32, len u32, id u16, value`. Its exact frame bytes and length are checked
here, field by field: text by its declared length, every other kind by a fixed length. Ranges are
checked on `UInt64` words; signed fields are compared through a bias (`x ^^^ 2^(n-1)`), so no
signed `Int` or `Nat` appears.
-/

namespace OpenCDR.IR.Verifier


inductive MetaKind where
  | text (cap : UInt64)
  | dateTime
  | utcOffset
  | rational
  | count
  | gps
  | altitude

/-- The kind and cap of field `id`; `none` for any id outside 1-14. -/
def metaKind (id : UInt64) : Option MetaKind :=
  if decide (id = 1) then some (.text 64)
  else if decide (id = 2) then some (.text 64)
  else if decide (id = 3) then some (.text 64)
  else if decide (id = 4) then some (.text 256)
  else if decide (id = 5) then some (.text 256)
  else if decide (id = 6) then some (.text 1024)
  else if decide (id = 7) then some .dateTime
  else if decide (id = 8) then some .utcOffset
  else if decide (id = 9) || decide (id = 10) || decide (id = 12) then some .rational
  else if decide (id = 11) then some .count
  else if decide (id = 13) then some .gps
  else if decide (id = 14) then some .altitude
  else none

def leapYear (y : UInt64) : Bool :=
  decide (y % 4 = 0) && (!decide (y % 100 = 0) || decide (y % 400 = 0))

def daysIn (y mo : UInt64) : UInt64 :=
  if decide (mo = 2) then (if leapYear y then 29 else 28)
  else if decide (mo = 4) || decide (mo = 6) || decide (mo = 9) || decide (mo = 11) then 30
  else 31

def dateOk (y mo d h mi s : UInt64) : Bool :=
  leW 1 y && leW y 9999 && leW 1 mo && leW mo 12 && leW 1 d && leW d (daysIn y mo)
    && leW h 23 && leW mi 59 && leW s 59

/-- A UTC offset in minutes, `-720..=840` and a multiple of 15, from its 16-bit two's complement.
The bias `z ^^^ 0x8000` maps `-720..840` to `32048..33608`; `65536 ≡ 1 (mod 15)` gives the residue. -/
def utcOk (z : UInt64) : Bool :=
  let b := z ^^^ 0x8000
  leW 32048 b && leW b 33608
    && (if leW 32768 z then decide ((z - 1) % 15 = 0) else decide (z % 15 = 0))

/-- A unary counter, the fuel of `gcdFuel`. Built from the verifier's own constructor and function,
so the compiled closure links no `Init` list function (`List.replicate` is refused). -/
inductive Fuel where
  | z
  | s (f : Fuel)

def Fuel.plus : Fuel → Fuel → Fuel
  | .z, g => g
  | .s f, g => .s (Fuel.plus f g)

/-- 64 steps of fuel: Euclid's algorithm on 32-bit inputs takes at most 47. Doubling six times. -/
def fuel64 : Fuel :=
  let f1 := Fuel.s .z
  let f2 := Fuel.plus f1 f1
  let f4 := Fuel.plus f2 f2
  let f8 := Fuel.plus f4 f4
  let f16 := Fuel.plus f8 f8
  let f32 := Fuel.plus f16 f16
  Fuel.plus f32 f32

/-- Euclid's algorithm within the fuel. Running out of fuel yields `0`, which refuses. -/
def gcdFuel : Fuel → UInt64 → UInt64 → UInt64
  | .z, _, _ => 0
  | .s fs, a, b => if decide (b = 0) then a else gcdFuel fs b (a % b)

/-- A reduced rational: both terms at least 1 and `gcd = 1`. -/
def ratOk (n d : UInt64) : Bool :=
  leW 1 n && leW 1 d && decide (gcdFuel fuel64 n d = 1)

def countOk (n : UInt64) : Bool := leW 1 n && leW n 16777215

/-- A 32-bit two's complement word, biased by `2^31` so that signed order becomes unsigned order. -/
def biased32 (u : UInt64) : UInt64 := u ^^^ 0x80000000

/-- `lat` in ±900,000,000 and `lon` in ±1,800,000,000 (e7 microdegrees). -/
def gpsOk (lat lon : UInt64) : Bool :=
  leW 1247483648 (biased32 lat) && leW (biased32 lat) 3047483648
    && leW 347483648 (biased32 lon) && leW (biased32 lon) 3947483648

/-- An altitude in millimetres, ±1,000,000,000. -/
def altitudeOk (z : UInt64) : Bool :=
  leW 1147483648 (biased32 z) && leW (biased32 z) 3147483648

/-- The value of a `Meta` frame `fr` (`len` bytes, id at 8) against its field's kind. -/
def metaValueOk (L : Lookups) (fr : List UInt8) (len : UInt64) : MetaKind → Option Unit
  | .text cap => do
      let n ← u16At fr 10
      need (leW 1 n && leW n cap && decide (len = 12 + n) && textOk L (dropW fr 12))
  | .dateTime => do
      need (decide (len = 17))
      let y ← u16At fr 10
      let mo ← byteAt fr 12
      let d ← byteAt fr 13
      let h ← byteAt fr 14
      let mi ← byteAt fr 15
      let s ← byteAt fr 16
      need (dateOk y mo d h mi s)
  | .utcOffset => do
      need (decide (len = 12))
      let z ← u16At fr 10
      need (utcOk z)
  | .rational => do
      need (decide (len = 18))
      let n ← u32At fr 10
      let d ← u32At fr 14
      need (ratOk n d)
  | .count => do
      need (decide (len = 14))
      let n ← u32At fr 10
      need (countOk n)
  | .gps => do
      need (decide (len = 18))
      let lat ← u32At fr 10
      let lon ← u32At fr 14
      need (gpsOk lat lon)
  | .altitude => do
      need (decide (len = 14))
      let z ← u32At fr 10
      need (altitudeOk z)

/-- One `Meta` frame, given the previous field id (`last`): ids strictly ascend and each is a known
field whose value is valid. Returns the field id. -/
def metaFrameOk (L : Lookups) (fr : List UInt8) (len last : UInt64) : Option UInt64 := do
  let id ← u16At fr 8
  need (ltW last id)
  let kind ← metaKind id
  metaValueOk L fr len kind
  pure id

end OpenCDR.IR.Verifier
