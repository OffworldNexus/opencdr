//! The decoder's refusals and how each becomes a decoder status (ADR-0001 decision 3, design §4.2). Carries no input
//! bytes: a status is all the host learns.

use opencdr_core::ReadError;
use opencdr_core::status::decoder;

/// Why a decode stopped before it finished. Each variant is one status of the closed decoder set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The input is PNG with broken structure, or a read ends early (status `1`, `malformed-input`).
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

impl From<ReadError> for DecodeError {
    /// A positional read the host refused is the host's fault to report: the attempt is already fixed.
    fn from(_: ReadError) -> Self {
        Self::Internal
    }
}
