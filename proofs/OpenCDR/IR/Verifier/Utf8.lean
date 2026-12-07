import OpenCDR.IR.Verifier.Bytes

set_option compiler.extract_closed false

/-!
# UTF-8 decoding of metadata text (Unicode Table 3-7)

Shortest form only: no overlong sequence, no surrogate, nothing above U+10FFFF, no truncated or
stray continuation byte. Each row of the table is one branch below. Code points are `UInt64`
words (a scalar value fits in 21 bits).

The matches name every constructor and carry no catch-all `_` alternative: the audit's
`Nat.land` finding comes from compiled wildcard list matches (`AuditCases` pins the shape).
-/

namespace OpenCDR.IR.Verifier

/-- `lo ≤ b ≤ hi` for one byte. -/
def inByte (b : UInt8) (lo hi : UInt64) : Bool :=
  leW lo b.toUInt64 && leW b.toUInt64 hi

/-- The code points of a well-formed UTF-8 byte list, or `none`. -/
def decodeUtf8 : List UInt8 → Option (List UInt64)
  | [] => some []
  | b0 :: rest =>
    let x := b0.toUInt64
    if leW x 0x7F then (decodeUtf8 rest).map (x :: ·)
    else if leW 0xC2 x && leW x 0xDF then
      match rest with
      | [] => none
      | b1 :: r =>
        if inByte b1 0x80 0xBF then
          (decodeUtf8 r).map (((x - 0xC0) * 64 + (b1.toUInt64 - 0x80)) :: ·)
        else none
    else if leW 0xE0 x && leW x 0xEF then
      match rest with
      | [] => none
      | b1 :: rest1 =>
        match rest1 with
        | [] => none
        | b2 :: r =>
          let lo : UInt64 := if decide (x = 0xE0) then 0xA0 else 0x80
          let hi : UInt64 := if decide (x = 0xED) then 0x9F else 0xBF
          if inByte b1 lo hi && inByte b2 0x80 0xBF then
            (decodeUtf8 r).map
              (((x - 0xE0) * 4096 + (b1.toUInt64 - 0x80) * 64 + (b2.toUInt64 - 0x80)) :: ·)
          else none
    else if leW 0xF0 x && leW x 0xF4 then
      match rest with
      | [] => none
      | b1 :: rest1 =>
        match rest1 with
        | [] => none
        | b2 :: rest2 =>
          match rest2 with
          | [] => none
          | b3 :: r =>
            let lo : UInt64 := if decide (x = 0xF0) then 0x90 else 0x80
            let hi : UInt64 := if decide (x = 0xF4) then 0x8F else 0xBF
            if inByte b1 lo hi && inByte b2 0x80 0xBF && inByte b3 0x80 0xBF then
              (decodeUtf8 r).map
                (((x - 0xF0) * 262144 + (b1.toUInt64 - 0x80) * 4096 + (b2.toUInt64 - 0x80) * 64
                  + (b3.toUInt64 - 0x80)) :: ·)
            else none
    else none

end OpenCDR.IR.Verifier
