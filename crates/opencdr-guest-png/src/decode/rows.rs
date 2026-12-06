//! The pixel pipeline of one page (design §4.5, ADR-0002 decision 3), one source row at a time: the row's samples
//! at 16 bits, the area resampler when the page is resized (never a whole-image resize), then per output pixel the
//! target depth, the background composite when alpha is dropped, and the channel conversion. Target bytes go to the
//! band writer.
//!
//! Every conversion is the one `opencdr-pixels` owns, in encoded values, so the decoder and the rest of the pipeline
//! share one arithmetic. Only the sRGB row's luma weights are chosen here, and they come from `opencdr-pixels`.

use opencdr_pixels::channels::{SRGB_LUMA_Q16, luma};
use opencdr_pixels::composite::over;
use opencdr_pixels::depth;
use opencdr_pixels::resample::{AreaResampler, ResampleError};

use super::error::DecodeError;
use super::plan::{Plan, Shape};

/// The conversion of one pixel, fixed by the source and the target shapes and the background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Converter {
    source: Shape,
    target: Shape,
    composite: bool,
    background: [u64; 3],
}

impl Converter {
    /// The conversion from `source` to `target`. `background` is `0xRRGGBB` and applies when `composite` is set.
    #[must_use]
    pub fn new(source: Shape, target: Shape, composite: bool, background: u32) -> Self {
        Self {
            source,
            target,
            composite,
            background: background_at(background, target.depth),
        }
    }

    /// Converts one row of pixels, `values` at 16-bit depth, and appends its target bytes to `out`.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] for a row that is not whole pixels or a sample a target cannot hold.
    pub fn row(&self, values: &[u32], out: &mut Vec<u8>) -> Result<(), DecodeError> {
        let samples = self.source.samples();
        if samples == 0 || !values.len().is_multiple_of(samples) {
            return Err(DecodeError::Internal);
        }
        for pixel in values.chunks_exact(samples) {
            self.pixel(pixel, out)?;
        }
        Ok(())
    }

    /// Converts one pixel of the source shape.
    fn pixel(&self, pixel: &[u32], out: &mut Vec<u8>) -> Result<(), DecodeError> {
        let max = u64::from(depth::max_for(self.target.depth));
        let colour_count = self.source.colour;
        let mut colour = [0_u64; 3];
        for (slot, &value) in colour.iter_mut().zip(pixel.iter().take(colour_count)) {
            *slot = to_depth(value, self.target.depth);
        }
        let mut alpha = max;
        if self.source.alpha {
            let value = pixel
                .get(colour_count)
                .copied()
                .ok_or(DecodeError::Internal)?;
            alpha = to_depth(value, self.target.depth);
        }
        if self.composite {
            let background = if colour_count == 3 {
                self.background
            } else {
                [luma(SRGB_LUMA_Q16, self.background); 3]
            };
            for (slot, &bg) in colour.iter_mut().zip(background.iter()).take(colour_count) {
                *slot = over(*slot, alpha, bg, max);
            }
        }
        let out_colour = match (colour_count, self.target.colour) {
            (1, 3) => [colour[0]; 3],
            (3, 1) => [luma(SRGB_LUMA_Q16, colour), 0, 0],
            _ => colour,
        };
        for &channel in out_colour.iter().take(self.target.colour) {
            push_sample(out, channel, self.target.depth)?;
        }
        if self.target.alpha {
            push_sample(out, alpha, self.target.depth)?;
        }
        Ok(())
    }
}

/// The pixel pipeline of one page: the source row at 16 bits, the optional resampler, and the target bytes of one
/// output row.
pub struct Pipeline {
    converter: Converter,
    resampler: Option<AreaResampler>,
    wide: Vec<u32>,
    pixels: Vec<u8>,
    source_depth: u8,
}

impl Pipeline {
    /// A pipeline from a source of `source` shape and `source_width × source_height` pixels to `plan`.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Unsupported`] for an area the exact resampler does not cover, and [`DecodeError::Internal`]
    /// for a buffer that cannot be reserved.
    pub fn new(
        source: Shape,
        plan: &Plan,
        (source_width, source_height): (u32, u32),
        background: u32,
    ) -> Result<Self, DecodeError> {
        let target = Shape::of(plan.target);
        let (stored_width, stored_height) = plan.stored_out;
        let resampler = if (source_width, source_height) == (stored_width, stored_height) {
            None
        } else {
            let resampler = AreaResampler::new(
                (source_width, source_height),
                (stored_width, stored_height),
                source.samples(),
                source.alpha,
            )
            .map_err(|error| match error {
                ResampleError::TooLarge => DecodeError::Unsupported,
                _ => DecodeError::Internal,
            })?;
            Some(resampler)
        };
        let wide_len = usize::try_from(source_width)
            .ok()
            .and_then(|w| w.checked_mul(source.samples()))
            .ok_or(DecodeError::Internal)?;
        let mut wide = Vec::new();
        wide.try_reserve_exact(wide_len)
            .map_err(|_| DecodeError::Internal)?;
        let pixel_bytes = usize::try_from(stored_width)
            .ok()
            .and_then(|w| w.checked_mul(target.samples()))
            .and_then(|n| n.checked_mul(usize::from(target.depth / 8)))
            .ok_or(DecodeError::Internal)?;
        let mut pixels = Vec::new();
        pixels
            .try_reserve_exact(pixel_bytes)
            .map_err(|_| DecodeError::Internal)?;
        Ok(Self {
            converter: Converter::new(source, target, plan.composite, background),
            resampler,
            wide,
            pixels,
            source_depth: source.depth,
        })
    }

    /// Takes one source row of bytes, as the decoder emits it, and hands every output row it completes to `sink`, in
    /// the stored picture's order. A row handed over is the target bytes of one row of `stored_out` pixels.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] for a row of the wrong shape; a resampler refusal is internal too; and any error of
    /// `sink`.
    pub fn push_source_row(
        &mut self,
        bytes: &[u8],
        sink: &mut impl FnMut(&[u8]) -> Result<(), DecodeError>,
    ) -> Result<(), DecodeError> {
        widen_row(bytes, self.source_depth, &mut self.wide)?;
        if let Some(resampler) = self.resampler.as_mut() {
            resampler
                .push_row(&self.wide)
                .map_err(|_| DecodeError::Internal)?;
            while let Some(row) = resampler.pop_ready() {
                self.pixels.clear();
                self.converter.row(&row, &mut self.pixels)?;
                sink(&self.pixels)?;
            }
        } else {
            self.pixels.clear();
            self.converter.row(&self.wide, &mut self.pixels)?;
            sink(&self.pixels)?;
        }
        Ok(())
    }

    /// Checks that the resampler saw every input row and produced every output row.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] when a row is missing.
    pub fn finish(&mut self) -> Result<(), DecodeError> {
        match self.resampler.as_mut() {
            Some(resampler) => resampler.finish().map_err(|_| DecodeError::Internal),
            None => Ok(()),
        }
    }
}

/// Widens one source row of `depth`-bit samples to 16 bits: an 8-bit sample `v` becomes `v × 257`, a 16-bit one
/// is read big-endian as PNG stores it.
fn widen_row(bytes: &[u8], depth: u8, wide: &mut Vec<u32>) -> Result<(), DecodeError> {
    wide.clear();
    match depth {
        8 => {
            for &byte in bytes {
                wide.push(depth::widen(u32::from(byte)));
            }
        }
        16 => {
            let (pairs, _) = bytes.as_chunks::<2>();
            for &pair in pairs {
                wide.push(u32::from(u16::from_be_bytes(pair)));
            }
        }
        _ => return Err(DecodeError::Internal),
    }
    Ok(())
}

/// A 16-bit sample at `depth` bits.
fn to_depth(value: u32, depth: u8) -> u64 {
    u64::from(match depth {
        8 => depth::narrow(value),
        _ => value,
    })
}

/// Appends one sample at `depth` bits, little-endian for 16 bits as the IR stores it.
fn push_sample(out: &mut Vec<u8>, value: u64, depth: u8) -> Result<(), DecodeError> {
    match depth {
        8 => out.push(u8::try_from(value).map_err(|_| DecodeError::Internal)?),
        16 => out.extend_from_slice(
            &u16::try_from(value)
                .map_err(|_| DecodeError::Internal)?
                .to_le_bytes(),
        ),
        _ => return Err(DecodeError::Internal),
    }
    Ok(())
}

/// The background colour `0xRRGGBB`, an 8-bit colour, at `depth` bits as `[red, green, blue]`: 16-bit output
/// widens each channel by `× 257`, as every 16-bit sample is.
fn background_at(rgb: u32, depth: u8) -> [u64; 3] {
    let channel = |shift: u32| {
        let value = (rgb >> shift) & 0xFF;
        u64::from(match depth {
            16 => depth::widen(value),
            _ => value,
        })
    };
    [channel(16), channel(8), channel(0)]
}
