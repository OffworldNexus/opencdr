//! The decoder's refusals and how each becomes a decoder status (ADR-0001 decision 3, design section 4.2). Carries no input
//! bytes: a status is all the host learns. The set is the closed decoder set of `opencdr-core`.
//!
//! This file is a copy of the PNG decoder's (`opencdr-guest-png`, `decode/error.rs`). Sharing it is tracked by #340, a shared
//! decoder-support crate; until that lands the two copies must change together.

use opencdr_core::status::decoder;

/// Why a decode stopped before it finished. Each variant is one status of the closed decoder set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The input is JPEG with broken structure, or a read ends early (status `1`, `malformed-input`).
    Malformed,
    /// A feature outside the decoder's safe subset, or a size the exact arithmetic does not cover (status `2`).
    Unsupported,
    /// A page over `max_dimensions` under `oversize = reject` (status `3`).
    Dimensions,
    /// A page over `max_pixels` under `oversize = reject` (status `4`).
    Pixels,
    /// An animated input the alternative's `kind` does not accept (status `5`).
    Animated,
    /// A fault in the decoder, or a host refusal the decoder cannot explain (status `6`).
    Internal,
    /// The source declares alpha, the layout has none, and `background = reject` (status `8`).
    Alpha,
    /// A colour description the decoder does not convert (status `12`, `unsupported-color`).
    Colour,
}

impl DecodeError {
    /// The decoder status this refusal returns.
    #[must_use]
    pub const fn status(self) -> i32 {
        match self {
            Self::Malformed => decoder::MALFORMED_INPUT,
            Self::Unsupported => decoder::UNSUPPORTED_INPUT,
            Self::Dimensions => decoder::DIMENSIONS_EXCEEDED,
            Self::Pixels => decoder::PIXELS_EXCEEDED,
            Self::Animated => decoder::ANIMATED_INPUT,
            Self::Internal => decoder::INTERNAL_ERROR,
            Self::Alpha => decoder::ALPHA_REFUSED,
            Self::Colour => decoder::UNSUPPORTED_COLOR,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::DecodeError;

    #[test]
    fn img_6_each_refusal_maps_to_its_stable_decoder_status() {
        // The closed set of statuses the host's rejection codes come from. A change to any number is a contract change.
        let statuses = [
            (DecodeError::Malformed, 1),
            (DecodeError::Unsupported, 2),
            (DecodeError::Dimensions, 3),
            (DecodeError::Pixels, 4),
            (DecodeError::Animated, 5),
            (DecodeError::Internal, 6),
            (DecodeError::Alpha, 8),
            (DecodeError::Colour, 12),
        ];
        for (error, status) in statuses {
            assert_eq!(error.status(), status, "{error:?}");
        }
    }
}
