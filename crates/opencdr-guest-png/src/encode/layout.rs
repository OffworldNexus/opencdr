//! The PNG header of each IR layout (ADR-0002 decision 2 and 7): the bit depth and colour type IHDR carries, and
//! the sizes the row filter needs.

use opencdr_ir::{ColorSpace, Layout};

use super::error::EncodeError;

/// What one IR layout is in PNG: IHDR's bit depth and colour type, and the bytes of one pixel the row filter
/// steps over (`bpp`, which is `C` in the IR).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PngLayout {
    /// IHDR bit depth: 8 or 16.
    pub bit_depth: u8,
    /// IHDR colour type: 0 grey, 2 RGB, 4 grey with alpha, 6 RGBA.
    pub colour_type: u8,
    /// Bytes per complete pixel, the filter's `bpp` (1 to 8).
    pub bytes_per_pixel: usize,
    /// Whether the samples are 16 bits: the writer then swaps each sample to big-endian, as PNG stores it.
    pub sixteen: bool,
}

/// The PNG form of `layout`. Every IR layout has one; the table is total.
pub fn png_layout(layout: Layout) -> Result<PngLayout, EncodeError> {
    // The depth and the pixel size are the IR's own; only the colour type is PNG's naming.
    let colour_type = match layout {
        Layout::Gray8 | Layout::Gray16 => 0,
        Layout::GrayAlpha8 | Layout::GrayAlpha16 => 4,
        Layout::Rgb8 | Layout::Rgb16 => 2,
        Layout::Rgba8 | Layout::Rgba16 => 6,
    };
    let bit_depth = layout.sample_bits();
    Ok(PngLayout {
        bit_depth,
        colour_type,
        bytes_per_pixel: usize::try_from(layout.bytes_per_pixel())
            .map_err(|_| EncodeError::Internal)?,
        sixteen: bit_depth == 16,
    })
}

/// The colour description PNG can carry without a colour epic: sRGB only. Display P3 needs `cICP` and a
/// generated `iCCP` (ADR-0002 decision 6), which arrive with the colour work (#189); until then the encoder
/// answers `output-not-available` rather than write an untagged file for a tagged request.
///
/// # Errors
///
/// [`EncodeError::OutputNotAvailable`] for any colour space but sRGB.
pub const fn require_srgb(colour: ColorSpace) -> Result<(), EncodeError> {
    match colour {
        ColorSpace::Srgb => Ok(()),
        ColorSpace::DisplayP3 => Err(EncodeError::OutputNotAvailable),
    }
}
