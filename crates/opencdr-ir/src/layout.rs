//! The closed `Layout` and `ColorSpace` tables, and the band geometry that a page's layout and
//! size fix (ADR-0002 §2 and §3, design §4.4).

use core::num::NonZeroU64;

use crate::constants::BAND_BYTES;
use crate::error::IrError;

/// A pixel layout: channels times sample depth. Wire codes 1 to 8 are final.
///
/// Each row mirrors a row of `layoutsV1` in `proofs/OpenCDR/IR/Spec.lean`; a change to either is a
/// new IR version by ADR, made in both places together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Code 1: red, green, blue, 8 bits each.
    Rgb8,
    /// Code 2: red, green, blue, alpha, 8 bits each.
    Rgba8,
    /// Code 3: one grey channel, 8 bits.
    Gray8,
    /// Code 4: grey and alpha, 8 bits each.
    GrayAlpha8,
    /// Code 5: red, green, blue, 16 bits each, little-endian.
    Rgb16,
    /// Code 6: red, green, blue, alpha, 16 bits each, little-endian.
    Rgba16,
    /// Code 7: one grey channel, 16 bits, little-endian.
    Gray16,
    /// Code 8: grey and alpha, 16 bits each, little-endian.
    GrayAlpha16,
}

impl Layout {
    /// The `layout` wire code, 1 to 8.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::Rgb8 => 1,
            Self::Rgba8 => 2,
            Self::Gray8 => 3,
            Self::GrayAlpha8 => 4,
            Self::Rgb16 => 5,
            Self::Rgba16 => 6,
            Self::Gray16 => 7,
            Self::GrayAlpha16 => 8,
        }
    }

    /// Reads a `layout` wire code. Any other value is `UnknownLayout`.
    pub const fn from_code(code: u16) -> Result<Self, IrError> {
        Ok(match code {
            1 => Self::Rgb8,
            2 => Self::Rgba8,
            3 => Self::Gray8,
            4 => Self::GrayAlpha8,
            5 => Self::Rgb16,
            6 => Self::Rgba16,
            7 => Self::Gray16,
            8 => Self::GrayAlpha16,
            _ => return Err(IrError::UnknownLayout),
        })
    }

    /// The bits of one sample: 8 for the 8-bit layouts, 16 for the 16-bit ones.
    #[must_use]
    pub const fn sample_bits(self) -> u8 {
        match self {
            Self::Rgb8 | Self::Rgba8 | Self::Gray8 | Self::GrayAlpha8 => 8,
            Self::Rgb16 | Self::Rgba16 | Self::Gray16 | Self::GrayAlpha16 => 16,
        }
    }

    /// `C`, the bytes per pixel of this layout.
    #[must_use]
    pub const fn bytes_per_pixel(self) -> u64 {
        match self {
            Self::Rgb8 => 3,
            Self::Rgba8 => 4,
            Self::Gray8 => 1,
            Self::GrayAlpha8 => 2,
            Self::Rgb16 => 6,
            Self::Rgba16 => 8,
            Self::Gray16 => 2,
            Self::GrayAlpha16 => 4,
        }
    }
}

/// A colour space the IR enables. Codes 3 to 8 are reserved until an ADR enables them.
///
/// Mirrors `colorSpacesV1` in `proofs/OpenCDR/IR/Spec.lean`; a new row is an ADR and a new IR
/// version, made in both places together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    /// Code 1: sRGB.
    Srgb,
    /// Code 2: Display P3.
    DisplayP3,
}

impl ColorSpace {
    /// The `color_space` wire code.
    #[must_use]
    pub const fn code(self) -> u16 {
        match self {
            Self::Srgb => 1,
            Self::DisplayP3 => 2,
        }
    }

    /// The smallest sample depth, in bits, this colour space needs (ADR-0002 decision 3). Both
    /// enabled rows need 8.
    #[must_use]
    pub const fn min_bit_depth(self) -> u8 {
        match self {
            Self::Srgb | Self::DisplayP3 => 8,
        }
    }

    /// Checks that `layout` carries this colour space: its sample depth must reach
    /// [`ColorSpace::min_bit_depth`]. The one rule every params and options constructor shares.
    ///
    /// # Errors
    ///
    /// `ColourTooShallow` when the layout's samples are narrower than the minimum.
    pub const fn check_fits(self, layout: Layout) -> Result<(), IrError> {
        if self.min_bit_depth() > layout.sample_bits() {
            Err(IrError::ColourTooShallow)
        } else {
            Ok(())
        }
    }

    /// Reads a `color_space` wire code. Codes 3 to 8 are `ReservedColourSpace`; any other value is
    /// `UnknownColourSpace`.
    pub const fn from_code(code: u16) -> Result<Self, IrError> {
        Ok(match code {
            1 => Self::Srgb,
            2 => Self::DisplayP3,
            3..=8 => return Err(IrError::ReservedColourSpace),
            _ => return Err(IrError::UnknownColourSpace),
        })
    }
}

/// The band geometry of one page: every `Rows` body length of the page follows from it.
///
/// A band holds `max(1, BAND_BYTES / (width × C))` rows; the last band holds the remainder. Every
/// `Rows` body of a page is therefore `band rows × width × C` bytes, derived from the header, never
/// from the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    height: u64,
    row_bytes: u64,
    band_rows: NonZeroU64,
}

impl Geometry {
    /// The geometry of a page of `width × height` pixels in `layout`. A zero side fixes no band and
    /// is `ZeroGeometry`; a row that does not fit in 64 bits is `GeometryOverflow`.
    pub fn new(width: u32, height: u32, layout: Layout) -> Result<Self, IrError> {
        if width == 0 || height == 0 {
            return Err(IrError::ZeroGeometry);
        }
        // Cannot saturate: width < 2^32 and C <= 8, so a row is below 2^35 bytes.
        let row_bytes = u64::from(width).saturating_mul(layout.bytes_per_pixel());
        let rows = BAND_BYTES.checked_div(row_bytes).unwrap_or(0).max(1);
        Ok(Self {
            height: u64::from(height),
            row_bytes,
            band_rows: NonZeroU64::new(rows).unwrap_or(NonZeroU64::MIN),
        })
    }

    /// The number of bands, and so of `Rows` frames, in each frame of the page.
    #[must_use]
    pub fn band_count(self) -> u64 {
        self.height.div_ceil(self.band_rows.get())
    }

    /// The body length of band `index`, or `None` when `index` is past [`Geometry::band_count`].
    #[must_use]
    pub fn band_len(self, index: u64) -> Option<u64> {
        (index < self.band_count()).then(|| self.band_bytes(index))
    }

    /// The body length of every band of a frame, in order.
    pub fn bands(self) -> impl Iterator<Item = u64> {
        (0..self.band_count()).map(move |index| self.band_bytes(index))
    }

    /// The body of band `index`, which must be below the band count.
    fn band_bytes(self, index: u64) -> u64 {
        // Nothing saturates for an index below the band count: first_row < height + band_rows, so
        // rows <= band_rows, and rows × row_bytes <= max(BAND_BYTES, row_bytes) < 2^35.
        let first_row = index.saturating_mul(self.band_rows.get());
        let rows = self
            .height
            .saturating_sub(first_row)
            .min(self.band_rows.get());
        rows.saturating_mul(self.row_bytes)
    }

    /// The samples of one frame of the page: every band's body, `height × width × C` bytes.
    pub fn sample_bytes(self) -> Result<u64, IrError> {
        self.height
            .checked_mul(self.row_bytes)
            .ok_or(IrError::GeometryOverflow)
    }
}
