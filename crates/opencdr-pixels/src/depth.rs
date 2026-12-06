//! Sample depth conversion in encoded values (ADR-0002 decision 3): `8 → 16` as `v × 257`, `16 → 8` as
//! `(v × 255 + 32 767) / 65 535`. Both are exact and round-trip: an 8-bit value widened and narrowed again is
//! unchanged, so a decoder that keeps its source depth loses nothing.

/// The largest 8-bit sample.
pub const MAX_8: u32 = 255;
/// The largest 16-bit sample.
pub const MAX_16: u32 = 65_535;

/// The largest sample of a depth of `bits` (8 or 16). Any other depth is not a sample depth and yields `0`.
#[must_use]
pub const fn max_for(bits: u8) -> u32 {
    match bits {
        8 => MAX_8,
        16 => MAX_16,
        _ => 0,
    }
}

/// Widens an 8-bit sample to 16 bits, `v × 257`: `0` stays `0` and `255` becomes `65 535`.
#[must_use]
pub const fn widen(value: u32) -> u32 {
    value.saturating_mul(257)
}

/// Narrows a 16-bit sample to 8 bits, `(v × 255 + 32 767) / 65 535`, rounded half up.
#[must_use]
pub const fn narrow(value: u32) -> u32 {
    value.saturating_mul(MAX_8).saturating_add(32_767) / MAX_16
}

/// Converts a sample from depth `from` bits to depth `to` bits, both 8 or 16. Any other depth returns
/// `None`, so a caller never converts with a depth the IR does not have.
#[must_use]
pub const fn convert(value: u32, from: u8, to: u8) -> Option<u32> {
    match (from, to) {
        (8, 8) | (16, 16) => Some(value),
        (8, 16) => Some(widen(value)),
        (16, 8) => Some(narrow(value)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widen_and_narrow_are_exact_on_every_8_bit_value() {
        for value in 0..=MAX_8 {
            assert_eq!(narrow(widen(value)), value);
        }
        assert_eq!(widen(MAX_8), MAX_16);
        assert_eq!(narrow(MAX_16), MAX_8);
    }

    #[test]
    fn narrow_rounds_half_up() {
        // 32 767 × 255 + 32 767 = 8 388 352 (= 128 × 65 535 + 32 512): the midpoint between 127 and 128 is at
        // 127.5 × 257 = 32 767.5, so 32 767 rounds down and 32 768 up.
        assert_eq!(narrow(32_767), 127);
        assert_eq!(narrow(32_768), 128);
    }

    #[test]
    fn convert_refuses_depths_the_ir_does_not_have() {
        assert_eq!(convert(7, 8, 16), Some(7 * 257));
        assert_eq!(convert(7, 12, 8), None);
    }
}
