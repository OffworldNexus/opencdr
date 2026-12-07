//! The encoder's guards (C3): every limit a WebP stream can break, checked before a codec is called. The codecs assert on
//! some of them (`image-webp` on the buffer length; `image-webp` writes the VP8L width modulo 2^14 without an error above
//! its limit) or write a wrong size, so a refusal here is the only defence. Every guard refuses with `Internal`, and every
//! guard that depends only on the request runs before the stream is read.

use opencdr_core::{WEBP_LOSSLESS_MAX_SIDE, WEBP_LOSSY_MAX_SIDE};
use opencdr_ir::{ColorSpace, EncoderOptions, ImageHeader, Layout};

use crate::error::EncodeError;

/// The lossy quality range, inclusive (the codec's own range is 0 to 100; the writer admits 1 to 100).
const QUALITY_MIN: i32 = 1;
const QUALITY_MAX: i32 = 100;
/// The most metadata entries a header may declare: one per field of the closed field table. A table that cannot be
/// counted in `u32` admits none (the safe default).
fn meta_max() -> u32 {
    u32::try_from(opencdr_ir::META_FIELD_COUNT).unwrap_or(0)
}

/// The codec the request selects, with the lossy quality already checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// VP8L through `image-webp`. The quality is ignored.
    Lossless,
    /// VP8 through `webp-lossy` at this quality, `1..=100`.
    Lossy {
        /// The quality, as the codec's `u8`.
        quality: u8,
    },
}

/// The picture's shape, from the verified header: sides in the codec's range, the alpha bit, and the exact sample count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shape {
    /// Width in pixels.
    pub(crate) width: u32,
    /// Height in pixels.
    pub(crate) height: u32,
    /// Whether the samples carry alpha (RGBA8) or not (RGB8).
    pub(crate) alpha: bool,
    /// The sample count in bytes: `width × height × C`, computed with checked arithmetic.
    pub(crate) len: usize,
}

/// The mode of a request: lossless when the options say so, otherwise lossy at `quality`, which must be `1..=100`.
/// Called before any byte is read, so a refused quality reads nothing from the stream.
///
/// # Errors
///
/// [`EncodeError::Internal`] for a lossy quality outside `1..=100` (including `i32::MIN` and `i32::MAX`).
pub(crate) fn mode(quality: i32, options: EncoderOptions) -> Result<Mode, EncodeError> {
    if options.lossless() {
        return Ok(Mode::Lossless);
    }
    if !(QUALITY_MIN..=QUALITY_MAX).contains(&quality) {
        return Err(EncodeError::Internal);
    }
    let quality = u8::try_from(quality).map_err(|_| EncodeError::Internal)?;
    Ok(Mode::Lossy { quality })
}

/// The first header's refusals: a colour space WebP cannot describe yet, and metadata the writer cannot write (both
/// `output-not-available`), then the counts a still holds, one page and one frame (`Internal` otherwise: animation is
/// slice 3, and a multi-page document is an encoder fault here).
///
/// # Errors
///
/// [`EncodeError::OutputNotAvailable`] for Display P3, or metadata that was asked to be written; [`EncodeError::Internal`]
/// for a page or frame count other than one, or a declared metadata count above the field table.
pub(crate) fn check_first(
    header: &ImageHeader,
    options: EncoderOptions,
) -> Result<(), EncodeError> {
    if header.color_space != ColorSpace::Srgb {
        return Err(EncodeError::OutputNotAvailable);
    }
    if options.write_metadata() && header.meta_count > 0 {
        return Err(EncodeError::OutputNotAvailable);
    }
    if header.page_count != 1 || header.frame_count != 1 || header.meta_count > meta_max() {
        return Err(EncodeError::Internal);
    }
    Ok(())
}

/// The shape of the still under `mode`: an 8-bit RGB or RGBA layout, each side in the mode's range, and the sample count
/// `width × height × C`. Checked before the first `Rows` frame is read.
///
/// # Errors
///
/// [`EncodeError::Internal`] for any other layout, a side of zero or above the mode's maximum, or a count that overflows.
pub(crate) fn shape(header: &ImageHeader, mode: Mode) -> Result<Shape, EncodeError> {
    let (alpha, channels) = match header.layout {
        Layout::Rgb8 => (false, 3_u64),
        Layout::Rgba8 => (true, 4_u64),
        _ => return Err(EncodeError::Internal),
    };
    let max = match mode {
        Mode::Lossless => WEBP_LOSSLESS_MAX_SIDE,
        Mode::Lossy { .. } => WEBP_LOSSY_MAX_SIDE,
    };
    if !(1..=max).contains(&header.width) || !(1..=max).contains(&header.height) {
        return Err(EncodeError::Internal);
    }
    let len = u64::from(header.width)
        .checked_mul(u64::from(header.height))
        .and_then(|pixels| pixels.checked_mul(channels))
        .and_then(|bytes| usize::try_from(bytes).ok())
        .ok_or(EncodeError::Internal)?;
    Ok(Shape {
        width: header.width,
        height: header.height,
        alpha,
        len,
    })
}
