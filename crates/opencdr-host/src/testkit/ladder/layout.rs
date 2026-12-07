//! The input layouts of the ladder: a PNG's colour type and bit depth, with the sizes the rows need.

use opencdr_ir::Layout;

/// The colour type and bit depth of an input PNG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputLayout {
    /// Grey, 1 bit per sample (sub-byte: packed rows, decoded as eight-bit grey).
    Gray1,
    /// Grey, 4 bits per sample (sub-byte: packed rows, decoded as eight-bit grey).
    Gray4,
    /// Grey, 8 bits per sample.
    Gray8,
    /// Grey and alpha, 8 bits per sample.
    GrayAlpha8,
    /// Red, green and blue, 8 bits per sample.
    Rgb8,
    /// Red, green, blue and alpha, 8 bits per sample.
    Rgba8,
    /// Grey, 16 bits per sample.
    Gray16,
    /// Grey and alpha, 16 bits per sample.
    GrayAlpha16,
    /// Red, green and blue, 16 bits per sample.
    Rgb16,
    /// Red, green, blue and alpha, 16 bits per sample.
    Rgba16,
}

impl InputLayout {
    /// The IR layout the decoder reads this input as: sub-byte greys are expanded to eight-bit grey.
    #[must_use]
    pub const fn ir_layout(self) -> Layout {
        match self {
            Self::Gray1 | Self::Gray4 | Self::Gray8 => Layout::Gray8,
            Self::GrayAlpha8 => Layout::GrayAlpha8,
            Self::Rgb8 => Layout::Rgb8,
            Self::Rgba8 => Layout::Rgba8,
            Self::Gray16 => Layout::Gray16,
            Self::GrayAlpha16 => Layout::GrayAlpha16,
            Self::Rgb16 => Layout::Rgb16,
            Self::Rgba16 => Layout::Rgba16,
        }
    }

    /// The layout's name, as a row prints it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gray1 => "gray1",
            Self::Gray4 => "gray4",
            Self::Gray8 => "gray8",
            Self::GrayAlpha8 => "gray-alpha8",
            Self::Rgb8 => "rgb8",
            Self::Rgba8 => "rgba8",
            Self::Gray16 => "gray16",
            Self::GrayAlpha16 => "gray-alpha16",
            Self::Rgb16 => "rgb16",
            Self::Rgba16 => "rgba16",
        }
    }

    /// The channels of one pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray1 | Self::Gray4 | Self::Gray8 | Self::Gray16 => 1,
            Self::GrayAlpha8 | Self::GrayAlpha16 => 2,
            Self::Rgb8 | Self::Rgb16 => 3,
            Self::Rgba8 | Self::Rgba16 => 4,
        }
    }

    /// The bits of one sample.
    #[must_use]
    pub const fn bits(self) -> usize {
        match self {
            Self::Gray1 => 1,
            Self::Gray4 => 4,
            Self::Gray8 | Self::GrayAlpha8 | Self::Rgb8 | Self::Rgba8 => 8,
            Self::Gray16 | Self::GrayAlpha16 | Self::Rgb16 | Self::Rgba16 => 16,
        }
    }

    /// Whether the samples are narrower than a byte, so a row is packed.
    #[must_use]
    pub const fn sub_byte(self) -> bool {
        matches!(self, Self::Gray1 | Self::Gray4)
    }

    /// The input bytes per pixel `b_in` of the model: the channels times the bytes per sample, and one for a sub-byte
    /// layout (its rows are packed, and the decoder hands out eight-bit grey).
    #[must_use]
    pub const fn pixel_bytes(self) -> usize {
        if self.sub_byte() {
            1
        } else {
            self.channels() * self.bits() / 8
        }
    }

    /// The bytes of one packed row of `width` pixels in the PNG file.
    #[must_use]
    pub fn row_bytes(self, width: usize) -> usize {
        (width * self.channels() * self.bits()).div_ceil(8)
    }

    /// Whether the samples are 16 bits.
    #[must_use]
    pub const fn wide(self) -> bool {
        self.bits() == 16
    }

    /// The colour type code and the bit depth, as `opencdr_testkit::pngs` takes them.
    #[must_use]
    pub const fn codes(self) -> (u8, u8) {
        let colour = match self {
            Self::Gray1 | Self::Gray4 | Self::Gray8 | Self::Gray16 => 0,
            Self::GrayAlpha8 | Self::GrayAlpha16 => 4,
            Self::Rgb8 | Self::Rgb16 => 2,
            Self::Rgba8 | Self::Rgba16 => 6,
        };
        (colour, self.bits() as u8)
    }

    /// The colour type of the `png` crate.
    #[must_use]
    pub const fn colour_type(self) -> opencdr_testkit::png::ColorType {
        use opencdr_testkit::png::ColorType;
        match self {
            Self::Gray1 | Self::Gray4 | Self::Gray8 | Self::Gray16 => ColorType::Grayscale,
            Self::GrayAlpha8 | Self::GrayAlpha16 => ColorType::GrayscaleAlpha,
            Self::Rgb8 | Self::Rgb16 => ColorType::Rgb,
            Self::Rgba8 | Self::Rgba16 => ColorType::Rgba,
        }
    }

    /// The bit depth of the `png` crate.
    #[must_use]
    pub const fn bit_depth(self) -> opencdr_testkit::png::BitDepth {
        use opencdr_testkit::png::BitDepth;
        match self {
            Self::Gray1 => BitDepth::One,
            Self::Gray4 => BitDepth::Four,
            Self::Gray8 | Self::GrayAlpha8 | Self::Rgb8 | Self::Rgba8 => BitDepth::Eight,
            Self::Gray16 | Self::GrayAlpha16 | Self::Rgb16 | Self::Rgba16 => BitDepth::Sixteen,
        }
    }
}
