//! The plan of one encode: what the verified header fixes, and the guards that must hold before any byte is
//! written. Every value here is derived from the verified header alone; no count from the stream sizes a buffer.

use opencdr_ir::{EncoderOptions, Geometry, ImageHeader, MAX_SIDE};

use super::error::EncodeError;
use super::layout::{PngLayout, png_layout, require_srgb};

/// The encoder's plan for one document (one page, one still or an animation).
pub struct Plan {
    /// The page's band geometry: every `Rows` body length follows from it.
    pub geometry: Geometry,
    /// The PNG form of the layout: IHDR's bit depth and colour type.
    pub png: PngLayout,
    /// Width in pixels, `1..=65_535`.
    pub width: u32,
    /// Height in pixels, `1..=65_535`.
    pub height: u32,
    /// Frames the verified header declares, at least one.
    pub frames: u32,
    /// The animation's loop count, `0` for forever.
    pub loop_count: u32,
    /// Bytes of one row of samples (`width × C`).
    pub row_bytes: usize,
}

impl Plan {
    /// The plan of a verified first header under `options`.
    ///
    /// Checks made here, in order: one page (PNG holds no pages), at least one frame and sides within the IR's
    /// limit (guards: the verifier admits only these); then the two refusals that need the policy's answer:
    /// a colour space PNG cannot describe yet, and metadata that was asked to be written but has no generator
    /// (#247), so no requested metadata is ever dropped silently.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a guard failure; [`EncodeError::OutputNotAvailable`] for the refusals.
    pub fn new(header: &ImageHeader, options: EncoderOptions) -> Result<Self, EncodeError> {
        if header.page_count != 1
            || header.frame_count == 0
            || header.width == 0
            || header.height == 0
            || header.width > MAX_SIDE
            || header.height > MAX_SIDE
        {
            return Err(EncodeError::Internal);
        }
        require_srgb(header.color_space)?;
        if options.write_metadata() && header.meta_count > 0 {
            return Err(EncodeError::OutputNotAvailable);
        }
        let geometry = Geometry::new(header.width, header.height, header.layout)?;
        let png = png_layout(header.layout)?;
        let row_bytes = u64::from(header.width)
            .checked_mul(header.layout.bytes_per_pixel())
            .ok_or(EncodeError::Internal)?;
        Ok(Self {
            geometry,
            png,
            width: header.width,
            height: header.height,
            frames: header.frame_count,
            loop_count: header.loop_count,
            row_bytes: usize::try_from(row_bytes).map_err(|_| EncodeError::Internal)?,
        })
    }

    /// Whether the output is an APNG: more than one frame.
    #[must_use]
    pub const fn apng(&self) -> bool {
        self.frames > 1
    }

    /// The largest `Rows` body of the page: the band the frame buffer must hold.
    #[must_use]
    pub fn max_body(&self) -> usize {
        let largest = self.geometry.bands().max().unwrap_or(0);
        usize::try_from(largest).unwrap_or(usize::MAX)
    }

    /// The IHDR body: width, height, bit depth, colour type, compression 0, filter method 0, interlace 0.
    #[must_use]
    pub fn ihdr(&self) -> Vec<u8> {
        let mut body = Vec::with_capacity(13);
        body.extend_from_slice(&self.width.to_be_bytes());
        body.extend_from_slice(&self.height.to_be_bytes());
        body.push(self.png.bit_depth);
        body.push(self.png.colour_type);
        body.extend_from_slice(&[0, 0, 0]);
        body
    }

    /// The acTL body: the frame count and the play count (APNG 1.0, section 3.1).
    #[must_use]
    pub fn actl(&self) -> Vec<u8> {
        let mut body = Vec::with_capacity(8);
        body.extend_from_slice(&self.frames.to_be_bytes());
        body.extend_from_slice(&self.loop_count.to_be_bytes());
        body
    }
}
