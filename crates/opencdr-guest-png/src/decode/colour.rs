//! The colour description a PNG declares, accepted or refused (ADR-0002 decision 3, the PNG rows that need no ICC
//! parser). The carriers are read in the PNG 3rd-edition priority, `cICP` > `iCCP` > `sRGB` > `cHRM`/`gAMA`, and
//! a lower one is never read once a higher one decides.
//!
//! This slice converts no colour: the target is sRGB and the decoder only accepts sources that are sRGB already.
//! A description that would need a conversion (Display P3, Rec.2020, a profile) is `unsupported-color` (status
//! `12`) until the colour epic lands the conversion (FOLLOWUPS). Accepted descriptions are reported as in ADR-0002
//! decision 3: no description is `None` (assumed sRGB), every other accepted one is `Srgb`.

use opencdr_core::report::SourceColour;

use super::error::DecodeError;
use super::prescan::Carriers;

/// The sRGB chromaticities, `× 100 000`: white `(0.31270, 0.32900)`, red `(0.64000, 0.33000)`, green
/// `(0.30000, 0.60000)`, blue `(0.15000, 0.06000)`, in the `cHRM` order.
const SRGB_CHROMATICITY: [u32; 8] = [
    31_270, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000,
];
/// The tolerance of each `cHRM` value against the sRGB one, `× 100 000` (`±0.005`).
const CHROMATICITY_TOLERANCE: u32 = 500;
/// The `gAMA` range that reads as sRGB: `1 / 2.2` is `45 455` and the curve is accepted from `0.45 000` to
/// `0.46 000`, `× 100 000`.
const GAMMA_SRGB: std::ops::RangeInclusive<u32> = 45_000..=46_000;

/// The `cICP` tuple of sRGB: primaries `1`, transfer `13`, matrix `0`, full range `1`.
const CICP_SRGB: [u8; 4] = [1, 13, 0, 1];
/// The `cICP` tuple that names nothing: primaries `2`, transfer `2`, matrix `0`, full range `1`, read as no
/// description (assumed sRGB).
const CICP_UNSPECIFIED: [u8; 4] = [2, 2, 0, 1];

/// Accepts or refuses a PNG's colour description, returning the source colour the report names.
///
/// # Errors
///
/// [`DecodeError::Colour`] for an `iCCP` profile, a `cICP` tuple other than sRGB or unspecified, and a `gAMA` or
/// `cHRM` that is not sRGB. Every other description is accepted.
pub fn accept(carriers: &Carriers) -> Result<SourceColour, DecodeError> {
    if let Some(cicp) = carriers.cicp {
        return match cicp {
            CICP_SRGB => Ok(SourceColour::Srgb),
            CICP_UNSPECIFIED => Ok(SourceColour::None),
            _ => Err(DecodeError::Colour),
        };
    }
    if carriers.icc {
        return Err(DecodeError::Colour);
    }
    if carriers.srgb {
        return Ok(SourceColour::Srgb);
    }
    match (carriers.gamma, carriers.chrm) {
        (None, None) => Ok(SourceColour::None),
        (Some(gamma), chrm) if GAMMA_SRGB.contains(&gamma) && chrm.is_none_or(near_srgb) => {
            Ok(SourceColour::Srgb)
        }
        _ => Err(DecodeError::Colour),
    }
}

/// Whether every `cHRM` value is within the tolerance of its sRGB value.
fn near_srgb(chrm: [u32; 8]) -> bool {
    chrm.iter()
        .zip(SRGB_CHROMATICITY.iter())
        .all(|(&value, &reference)| value.abs_diff(reference) <= CHROMATICITY_TOLERANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_description_is_assumed_srgb() {
        assert_eq!(accept(&Carriers::default()), Ok(SourceColour::None));
    }

    #[test]
    fn an_iccp_profile_is_refused_even_under_an_srgb_chunk() {
        let carriers = Carriers {
            icc: true,
            srgb: true,
            ..Carriers::default()
        };
        assert_eq!(accept(&carriers), Err(DecodeError::Colour));
    }

    #[test]
    fn cicp_decides_over_the_lower_carriers() {
        let carriers = Carriers {
            cicp: Some([9, 16, 0, 1]),
            srgb: true,
            ..Carriers::default()
        };
        assert_eq!(accept(&carriers), Err(DecodeError::Colour));
    }

    #[test]
    fn gamma_and_chromaticities_within_tolerance_read_as_srgb() {
        let carriers = Carriers {
            gamma: Some(45_455),
            chrm: Some(SRGB_CHROMATICITY),
            ..Carriers::default()
        };
        assert_eq!(accept(&carriers), Ok(SourceColour::Srgb));
        let off = Carriers {
            gamma: Some(45_455),
            chrm: Some([
                31_270, 32_900, 64_600, 33_000, 30_000, 60_000, 15_000, 6_000,
            ]),
            ..Carriers::default()
        };
        assert_eq!(accept(&off), Err(DecodeError::Colour));
    }
}
