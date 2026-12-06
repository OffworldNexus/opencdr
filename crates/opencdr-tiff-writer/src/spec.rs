//! The page as the writer takes it, its compression, and the checked shape every write depends on.

use opencdr_ir::{Geometry, Layout, MAX_SIDE};

use crate::error::WriteError;

/// One page's sides and samples, as the caller states them. `begin_page` checks every value before a byte is written:
/// sides `1..=65_535`, 1 to 4 channels, 8 or 16 bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageSpec {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Samples per pixel, 1 to 4.
    pub channels: u8,
    /// Bits per sample, 8 or 16. The rows the caller pushes hold little-endian samples.
    pub bits: u8,
}

impl PageSpec {
    /// The spec of one page of `layout` at `width × height`, from the IR's closed layout table.
    #[must_use]
    pub const fn from_layout(layout: Layout, width: u32, height: u32) -> Self {
        let (channels, bits) = match layout {
            Layout::Gray8 => (1, 8),
            Layout::GrayAlpha8 => (2, 8),
            Layout::Rgb8 => (3, 8),
            Layout::Rgba8 => (4, 8),
            Layout::Gray16 => (1, 16),
            Layout::GrayAlpha16 => (2, 16),
            Layout::Rgb16 => (3, 16),
            Layout::Rgba16 => (4, 16),
        };
        Self {
            width,
            height,
            channels,
            bits,
        }
    }

    /// The checked shape of this page.
    pub(crate) fn shape(self) -> Result<Shape, WriteError> {
        let layout = layout_of(self.channels, self.bits)?;
        if self.width == 0 || self.height == 0 || self.width > MAX_SIDE || self.height > MAX_SIDE {
            return Err(WriteError::Spec);
        }
        let geometry =
            Geometry::new(self.width, self.height, layout).map_err(|_| WriteError::Spec)?;
        let row_bytes = u64::from(self.width)
            .checked_mul(layout.bytes_per_pixel())
            .ok_or(WriteError::Spec)?;
        Ok(Shape {
            width: self.width,
            height: self.height,
            channels: u16::from(self.channels),
            bits: u16::from(self.bits),
            geometry,
            row_bytes,
        })
    }
}

/// The IR's layout of `channels` samples of `bits` bits, or a spec refusal for a pair outside the table.
fn layout_of(channels: u8, bits: u8) -> Result<Layout, WriteError> {
    Ok(match (channels, bits) {
        (1, 8) => Layout::Gray8,
        (2, 8) => Layout::GrayAlpha8,
        (3, 8) => Layout::Rgb8,
        (4, 8) => Layout::Rgba8,
        (1, 16) => Layout::Gray16,
        (2, 16) => Layout::GrayAlpha16,
        (3, 16) => Layout::Rgb16,
        (4, 16) => Layout::Rgba16,
        _ => return Err(WriteError::Spec),
    })
}

/// How a page's strips are stored: raw (`1`) or Adobe Deflate (`8`, tag 259).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compression {
    /// Each strip is its raw rows.
    None,
    /// Each strip is its own zlib stream at level 6 (Adobe Deflate).
    Deflate,
}

impl Compression {
    /// The value of tag 259.
    pub(crate) const fn code(self) -> u16 {
        match self {
            Self::None => 1,
            Self::Deflate => 8,
        }
    }
}

/// A checked page: its sides, its samples, its band geometry and its row size. Built only by [`PageSpec::shape`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shape {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) channels: u16,
    pub(crate) bits: u16,
    pub(crate) geometry: Geometry,
    pub(crate) row_bytes: u64,
}

impl Shape {
    /// Tag 262: `1` (min-is-black) for one or two channels, `2` (RGB) for three or four.
    pub(crate) const fn photometric(self) -> u16 {
        if self.channels <= 2 { 1 } else { 2 }
    }

    /// Whether the last channel is alpha (unassociated, tag 338 = 2): gray-alpha and RGBA.
    pub(crate) const fn alpha(self) -> bool {
        self.channels == 2 || self.channels == 4
    }

    /// The rows of a full strip (tag 278): the first band's rows, which is every band's but the last's.
    pub(crate) fn rows_per_strip(self) -> Result<u64, WriteError> {
        self.geometry
            .band_len(0)
            .and_then(|bytes| bytes.checked_div(self.row_bytes))
            .filter(|rows| *rows > 0)
            .ok_or(WriteError::Internal)
    }
}
