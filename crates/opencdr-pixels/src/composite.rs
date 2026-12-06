//! Compositing a straight-alpha sample onto a background sample, in encoded values (ADR-0002 decision 3):
//! `(a × v + (max − a) × bg + max / 2) / max`, rounded half up. Fully opaque keeps `v`, fully transparent
//! gives `bg`, and the result never leaves `0..=max`.

/// One straight-alpha sample composited onto `background`. `alpha` is clamped to `max`, so an out-of-range
/// alpha reads as opaque; `max` is the depth's largest sample (255 or 65 535).
#[must_use]
pub fn over(value: u64, alpha: u64, background: u64, max: u64) -> u64 {
    if max == 0 {
        return 0;
    }
    let alpha = alpha.min(max);
    let inverse = max.saturating_sub(alpha);
    let weighted = alpha
        .saturating_mul(value)
        .saturating_add(inverse.saturating_mul(background))
        .saturating_add(max / 2);
    weighted.checked_div(max).unwrap_or(0).min(max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opaque_keeps_the_sample_and_transparent_gives_the_background() {
        assert_eq!(over(200, 255, 10, 255), 200);
        assert_eq!(over(200, 0, 10, 255), 10);
    }

    #[test]
    fn half_alpha_rounds_half_up() {
        // (128 × 255 + 127 × 0 + 127) / 255 = 128
        assert_eq!(over(255, 128, 0, 255), 128);
        // (1 × 0 + 254 × 255 + 127) / 255 = 254.5 → 254 since 254 × 255 + 127 = 64 897 and 64 897 / 255 = 254.5
        assert_eq!(over(0, 1, 255, 255), 254);
    }
}
