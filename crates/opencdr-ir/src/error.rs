//! The typed refusals of the canonical reader and writer.
//!
//! No variant carries input bytes. A variant holds at most a frame tag, a declared or derived length
//! or a limit, so its `Display` text can be logged without echoing the file.

use core::fmt;

/// Why a stream is not the canonical form of an IR v1 document, or why a document cannot be written
/// in that form. The variants are stable; `Display` never contains input bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum IrError {
    /// The stream or a frame body ends before the bytes its frame or count declares.
    Truncated,
    /// A frame tag that IR v1 does not define. The tag is input bytes, so it is not carried.
    UnknownTag,
    /// A defined frame where the grammar does not allow it at this point.
    UnexpectedFrame {
        /// The tag as read.
        tag: u32,
    },
    /// `Begin` does not carry the `OCIR` magic.
    BadMagic,
    /// `Begin` names an IR version other than 1.
    UnsupportedVersion,
    /// `Begin` names a kind other than the image IR.
    UnsupportedKind,
    /// A frame body whose length is not the one its tag and page geometry fix.
    BodyLength {
        /// The frame's tag.
        tag: u32,
        /// The body length that the tag and the page geometry fix.
        expected: u64,
        /// The body length that the prefix declares.
        found: u64,
    },
    /// A `layout` code outside the layout table.
    UnknownLayout,
    /// A `color_space` code that IR v1 reserves but does not enable.
    ReservedColourSpace,
    /// A `color_space` code outside the colour-space table.
    UnknownColourSpace,
    /// A `Meta` field id outside the closed field table.
    UnknownMetaField,
    /// A text field whose declared byte length is not the length of its body.
    TextLength,
    /// `Meta` fields that are not in strictly ascending id order, duplicates included.
    MetaOrder,
    /// A metadata value whose type does not match its field.
    MetaKindMismatch,
    /// A later page header that declares a metadata or page count; only the first header does.
    NonCanonicalCount,
    /// A document with no pages, or a first header that declares none.
    NoPages,
    /// A page with a zero width or height, which fixes no band geometry.
    ZeroGeometry,
    /// A page's row or band size does not fit in 64 bits.
    GeometryOverflow,
    /// Bytes follow `End`.
    TrailingBytes,
    /// A page's samples do not match its geometry.
    SamplesLength,
    /// A length or count that does not fit its wire field.
    TooLarge,
    /// Memory for a frame could not be reserved.
    Allocation,
    /// The verifier parameters are not exactly `VERIFIER_PARAMS_BYTES` long.
    ParamsLength,
    /// A side of the verifier parameters is zero or above `MAX_SIDE`.
    SideOutOfRange,
    /// `max_pixels` of the verifier parameters is zero, so no page can ever fit.
    PixelsOutOfRange,
    /// A flags bit the verifier parameters do not define (bits 5 to 7) is set.
    UnknownFlags,
    /// The metadata mode of the flags is not `none`, `keep` or `external`.
    UnknownMetaMode,
    /// The alpha-optional flag is set on a layout without an alpha twin (only RGB8 and RGB16 have one).
    AlphaTwinLayout,
    /// The layout's sample depth is below the minimum depth of the colour space.
    ColourTooShallow,
    /// A reserved bit of an options word is set.
    ReservedOptionBits,
    /// The background colour has bits above `0xRRGGBB`.
    BackgroundOutOfRange,
    /// A metadata field mask has a bit outside ids 1 to 14: bits 14 and 15 of the parameters' word, or
    /// any bit of the decoder's argument above 13, or a negative argument.
    ReservedMetaFieldBits,
    /// Bytes 26 to 31 of the verifier parameters are reserved and must be zero.
    ReservedParamsBytes,
    /// The metadata mode and the field mask disagree: the mask is zero exactly when the mode is `none`.
    MetaModeMaskMismatch,
}

impl fmt::Display for IrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => {
                f.write_str("the stream ends before a frame or a declared count is complete")
            }
            Self::UnknownTag => f.write_str("a frame tag that IR v1 does not define"),
            Self::UnexpectedFrame { tag } => {
                write!(
                    f,
                    "frame tag {tag:#06x} is not allowed at this point of the stream"
                )
            }
            Self::BadMagic => f.write_str("Begin does not carry the OCIR magic"),
            Self::UnsupportedVersion => f.write_str("the IR version is not 1"),
            Self::UnsupportedKind => f.write_str("the IR kind is not the image kind"),
            Self::BodyLength {
                tag,
                expected,
                found,
            } => write!(
                f,
                "frame tag {tag:#06x} has a body of {found} bytes where {expected} are expected"
            ),
            Self::UnknownLayout => f.write_str("the layout code is not in the layout table"),
            Self::ReservedColourSpace => {
                f.write_str("the colour space is reserved and not enabled in IR v1")
            }
            Self::UnknownColourSpace => {
                f.write_str("the colour space code is not in the colour space table")
            }
            Self::UnknownMetaField => {
                f.write_str("the metadata field id is not in the closed field table")
            }
            Self::TextLength => {
                f.write_str("a text metadata field's length does not match its body")
            }
            Self::MetaOrder => {
                f.write_str("metadata fields are not in strictly ascending id order")
            }
            Self::MetaKindMismatch => {
                f.write_str("a metadata value does not have the type of its field")
            }
            Self::NonCanonicalCount => {
                f.write_str("a later page header declares a metadata or page count")
            }
            Self::NoPages => f.write_str("the document has no pages"),
            Self::ZeroGeometry => f.write_str("a page has a zero width or height"),
            Self::GeometryOverflow => {
                f.write_str("a page's row or band size does not fit in 64 bits")
            }
            Self::TrailingBytes => f.write_str("bytes follow End"),
            Self::SamplesLength => f.write_str("a frame's samples do not match its page geometry"),
            Self::TooLarge => f.write_str("a length or count does not fit its wire field"),
            Self::Allocation => f.write_str("memory for a frame could not be reserved"),
            Self::ParamsLength => f.write_str("the verifier parameters are not 32 bytes long"),
            Self::ReservedMetaFieldBits => {
                f.write_str("the metadata field mask has a bit outside ids 1 to 14")
            }
            Self::ReservedParamsBytes => {
                f.write_str("bytes 26 to 31 of the verifier parameters are not zero")
            }
            Self::MetaModeMaskMismatch => f.write_str(
                "the metadata mode and the field mask disagree: a mask is zero exactly under mode none",
            ),
            Self::SideOutOfRange => {
                f.write_str("a side of the verifier parameters is 0 or above 65,535")
            }
            Self::PixelsOutOfRange => f.write_str("max_pixels of the verifier parameters is 0"),
            Self::UnknownFlags => {
                f.write_str("a verifier flags bit that IR v1 does not define is set")
            }
            Self::UnknownMetaMode => {
                f.write_str("the metadata mode of the flags is not none, keep or external")
            }
            Self::AlphaTwinLayout => {
                f.write_str("the alpha-optional flag needs an RGB layout, RGB8 or RGB16")
            }
            Self::ColourTooShallow => {
                f.write_str("the layout's sample depth is below the colour space's minimum")
            }
            Self::ReservedOptionBits => f.write_str("a reserved bit of an options word is set"),
            Self::BackgroundOutOfRange => {
                f.write_str("the background colour has bits above 0xRRGGBB")
            }
        }
    }
}

impl std::error::Error for IrError {}
