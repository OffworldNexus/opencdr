//! Channel conversions in encoded values (ADR-0002 decision 3): gray to RGB by replication, RGB to gray by the
//! colour row's integer luma weights, and alpha added at its maximum. The weights are data the caller passes,
//! so the colour row that owns them (`opencdr-colour`, when it lands) is the only place they are chosen.

/// The luma weights of the sRGB row: the BT.709 primaries rounded to Q16, `0.2126`, `0.7152` and `0.0722`.
/// They sum to `65 536`, so the luma of a sample never leaves its range.
pub const SRGB_LUMA_Q16: [u64; 3] = [13_933, 46_871, 4_732];

/// The luma of `[red, green, blue]` under `weights` (Q16, summing to `65 536`), rounded half up.
///
/// With in-range samples the result is in range; the caller passes samples no larger than the depth's maximum.
#[must_use]
pub fn luma(weights: [u64; 3], rgb: [u64; 3]) -> u64 {
    let [wr, wg, wb] = weights;
    let [r, g, b] = rgb;
    let sum = wr
        .saturating_mul(r)
        .saturating_add(wg.saturating_mul(g))
        .saturating_add(wb.saturating_mul(b))
        .saturating_add(32_768);
    sum / 65_536
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_weights_sum_to_one() {
        assert_eq!(SRGB_LUMA_Q16.iter().sum::<u64>(), 65_536);
    }

    #[test]
    fn luma_of_white_is_white_and_of_black_is_black() {
        assert_eq!(luma(SRGB_LUMA_Q16, [255, 255, 255]), 255);
        assert_eq!(luma(SRGB_LUMA_Q16, [0, 0, 0]), 0);
        assert_eq!(luma(SRGB_LUMA_Q16, [65_535, 65_535, 65_535]), 65_535);
    }
}
