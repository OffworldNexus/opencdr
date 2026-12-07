//! The plan of one encode: what the verified header fixes, and the guards that must hold before the crate is called (C3).
//! Every value here comes from the verified header and the request; no count from the stream sizes a buffer.

use opencdr_ir::{ColorSpace, EncoderOptions, Geometry, ImageHeader, Layout};

use crate::error::EncodeError;

/// The encoder's plan for one document: one still page, in one of the two layouts JPEG holds.
pub struct Plan {
    /// The page's band geometry: every `Rows` body length follows from it.
    pub geometry: Geometry,
    /// The layout: `Gray8` (Luma) or `Rgb8` (converted to YCbCr).
    pub layout: Layout,
    /// Width in pixels, `1..=65_535`, as the crate takes it.
    pub width: u16,
    /// Height in pixels, `1..=65_535`, as the crate takes it.
    pub height: u16,
    /// Bytes of one row of samples (`width × C`).
    pub row_bytes: usize,
    /// The quality the crate takes, `1..=100` (C3).
    pub quality: u8,
}

impl Plan {
    /// The plan of a verified first header under `options` and `quality`.
    ///
    /// The guards (C3) come first: one page and one frame, a layout JPEG holds, and a quality in `1..=100`. Sides are not
    /// tested here: a zero side is refused by the geometry and a side above `65_535` by the conversion to `u16`, both as
    /// internal. Each is a refusal the verifier and the policy should already have made, so each is internal. The two
    /// refusals that answer the request come next: a colour space the output cannot describe (Display P3, C12 and ADR-0002
    /// decision 6), and metadata that was asked to be written but has no generator yet.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a guard; [`EncodeError::OutputNotAvailable`] for the two refusals.
    pub fn new(
        header: &ImageHeader,
        options: EncoderOptions,
        quality: i32,
    ) -> Result<Self, EncodeError> {
        if header.page_count != 1 || header.frame_count != 1 {
            return Err(EncodeError::Internal);
        }
        let layout = match header.layout {
            Layout::Gray8 | Layout::Rgb8 => header.layout,
            _ => return Err(EncodeError::Internal),
        };
        let quality = u8::try_from(quality)
            .ok()
            .filter(|quality| (1..=100).contains(quality))
            .ok_or(EncodeError::Internal)?;
        match header.color_space {
            ColorSpace::Srgb => {}
            ColorSpace::DisplayP3 => return Err(EncodeError::OutputNotAvailable),
        }
        if options.write_metadata() && header.meta_count > 0 {
            return Err(EncodeError::OutputNotAvailable);
        }
        let width = u16::try_from(header.width).map_err(|_| EncodeError::Internal)?;
        let height = u16::try_from(header.height).map_err(|_| EncodeError::Internal)?;
        let geometry = Geometry::new(header.width, header.height, layout)?;
        let row_bytes = u64::from(header.width)
            .checked_mul(layout.bytes_per_pixel())
            .ok_or(EncodeError::Internal)?;
        Ok(Self {
            geometry,
            layout,
            width,
            height,
            row_bytes: usize::try_from(row_bytes).map_err(|_| EncodeError::Internal)?,
            quality,
        })
    }
}
