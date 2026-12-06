//! The stable rejection codes: the wire vocabulary every surface prints (DX-2). A code names what
//! happened in one word; [`Rejected`](crate::Rejected) adds the detail and the change.

use core::fmt;

use crate::unsupported;

/// A stable rejection code. The strings are the wire vocabulary of every surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Code {
    /// The identified format cannot be read as the alternative's kind.
    KindNotAllowed,
    /// The identified format is not in the alternative's `input_formats`.
    FormatNotAllowed,
    /// The identify guest matched no format it knows.
    UnknownFormat,
    /// Recognised, but OpenCDR has no decoder for it.
    UnsupportedFormat,
    /// A supported format using a feature outside the safe subset.
    UnsupportedInput,
    /// A recognised format with broken structure.
    MalformedInput,
    /// A page over `max_dimensions` under `oversize = reject`.
    DimensionsExceeded,
    /// A page over `max_pixels` under `oversize = reject`.
    PixelsExceeded,
    /// Several pages, and the kind is not `pages`.
    PagesNotAllowed,
    /// Animated input, and the kind is not `animation`.
    AnimationNotAllowed,
    /// The source has alpha, the channels have none, and `background = reject`.
    AlphaNotAllowed,
    /// The input declares a colour description OpenCDR does not convert (decoder status 12). No setting changes it.
    UnsupportedColor,
    /// The input is over `max_input_bytes`.
    InputBytesExceeded,
    /// The decoded IR stream is over `max_ir_bytes`.
    IrBytesExceeded,
    /// The output is over `max_output_bytes`.
    OutputBytesExceeded,
    /// A VM needs more memory than `max_memory`.
    MemoryExceeded,
    /// A VM needs more CPU than `max_fuel`.
    FuelExceeded,
    /// An attempt ran past `max_time`.
    TimeExceeded,
    /// The output cannot hold the request.
    OutputNotAvailable,
    /// Every alternative of a list refused the input.
    NoAlternativeAccepted,
    /// The verifier refused the decoder's output.
    InvalidIr,
    /// A fault inside OpenCDR.
    InternalError,
    /// A policy list that is not valid, given through the Rust API as a slice (a usage error: exit `2`, no input
    /// read). A file or flag list is refused by its own usage error before this exists.
    Usage,
}

impl Code {
    /// Every code, in documentation order.
    pub const ALL: [Self; 23] = [
        Self::KindNotAllowed,
        Self::FormatNotAllowed,
        Self::UnknownFormat,
        Self::UnsupportedFormat,
        Self::UnsupportedInput,
        Self::MalformedInput,
        Self::DimensionsExceeded,
        Self::PixelsExceeded,
        Self::PagesNotAllowed,
        Self::AnimationNotAllowed,
        Self::AlphaNotAllowed,
        Self::UnsupportedColor,
        Self::InputBytesExceeded,
        Self::IrBytesExceeded,
        Self::OutputBytesExceeded,
        Self::MemoryExceeded,
        Self::FuelExceeded,
        Self::TimeExceeded,
        Self::OutputNotAvailable,
        Self::NoAlternativeAccepted,
        Self::InvalidIr,
        Self::InternalError,
        Self::Usage,
    ];

    /// The stable string of this code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::KindNotAllowed => "kind-not-allowed",
            Self::FormatNotAllowed => "format-not-allowed",
            Self::UnknownFormat => "unknown-format",
            Self::UnsupportedFormat => "unsupported-format",
            Self::UnsupportedInput => "unsupported-input",
            Self::UnsupportedColor => "unsupported-color",
            Self::MalformedInput => "malformed-input",
            Self::DimensionsExceeded => "dimensions-exceeded",
            Self::PixelsExceeded => "pixels-exceeded",
            Self::PagesNotAllowed => "pages-not-allowed",
            Self::AnimationNotAllowed => "animation-not-allowed",
            Self::AlphaNotAllowed => "alpha-not-allowed",
            Self::InputBytesExceeded => "input-bytes-exceeded",
            Self::IrBytesExceeded => "ir-bytes-exceeded",
            Self::OutputBytesExceeded => "output-bytes-exceeded",
            Self::MemoryExceeded => "memory-exceeded",
            Self::FuelExceeded => "fuel-exceeded",
            Self::TimeExceeded => "time-exceeded",
            Self::OutputNotAvailable => "output-not-available",
            Self::NoAlternativeAccepted => "no-alternative-accepted",
            Self::InvalidIr => "invalid-ir",
            Self::InternalError => "internal-error",
            Self::Usage => "usage",
        }
    }

    /// The exit status of a rejection with this code: `4` for `internal-error`, else `3`.
    #[must_use]
    pub const fn exit_status(self) -> u8 {
        match self {
            Self::InternalError => 4,
            Self::Usage => 2,
            _ => 3,
        }
    }

    /// What happened, in words that name no value and no file content.
    pub(crate) const fn describe(self) -> &'static str {
        match self {
            Self::KindNotAllowed => "the input cannot be read as this kind",
            Self::FormatNotAllowed => "the input's format is not in input_formats",
            Self::UnknownFormat => "the input matches no format OpenCDR knows",
            Self::UnsupportedFormat => unsupported::GENERIC_WHAT,
            Self::UnsupportedInput => "the input uses a feature outside the supported subset",
            Self::UnsupportedColor => {
                "the input declares a colour description OpenCDR does not convert"
            }
            Self::MalformedInput => "the input is a recognised format with broken structure",
            Self::DimensionsExceeded => "a page is larger than max_dimensions",
            Self::PixelsExceeded => "a page has more pixels than max_pixels",
            Self::PagesNotAllowed => "the input has several pages and the kind is not pages",
            Self::AnimationNotAllowed => "the input is animated and the kind is not animation",
            Self::AlphaNotAllowed => {
                "the input has alpha, the channels have none, and background is reject"
            }
            Self::InputBytesExceeded => "the input is larger than max_input_bytes",
            Self::IrBytesExceeded => "the decoded picture is larger than max_ir_bytes",
            Self::OutputBytesExceeded => "the output is larger than max_output_bytes",
            Self::MemoryExceeded => "a decoder or encoder needs more memory than max_memory",
            Self::FuelExceeded => "a decoder or encoder needs more CPU than max_fuel",
            Self::TimeExceeded => "the attempt ran past max_time",
            Self::OutputNotAvailable => "the output cannot hold the request",
            Self::NoAlternativeAccepted => "no alternative of the list accepts the input",
            Self::InvalidIr => "the decoder's output failed verification",
            Self::InternalError => "a fault inside OpenCDR",
            Self::Usage => "a policy list that is not valid",
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
