//! EXIF orientation (IMG-3): the eight stored-to-upright transforms, the swap of the dimensions for
//! the four that turn the picture a quarter turn, and the coordinate map a decoder applies.
//!
//! Orientation is always applied (ADR-0002 decision 4 and design §4.5): the output is upright, and
//! the page's `ImageHeader` carries the oriented, fitted size.

/// The stored-to-upright transform named by an EXIF `Orientation` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orientation {
    /// Value 1: no transform.
    Normal,
    /// Value 2: mirrored left to right.
    MirrorHorizontal,
    /// Value 3: rotated 180 degrees.
    Rotate180,
    /// Value 4: mirrored top to bottom.
    MirrorVertical,
    /// Value 5: mirrored along the main diagonal.
    Transpose,
    /// Value 6: rotated 90 degrees clockwise.
    Rotate90Clockwise,
    /// Value 7: mirrored along the anti-diagonal.
    Transverse,
    /// Value 8: rotated 270 degrees clockwise.
    Rotate270Clockwise,
}

impl Orientation {
    /// Reads an EXIF `Orientation` value. Zero, an absent tag and any value above 8 read as
    /// [`Orientation::Normal`], as the EXIF standard leaves them undefined.
    #[must_use]
    pub const fn from_exif(value: u16) -> Self {
        match value {
            2 => Self::MirrorHorizontal,
            3 => Self::Rotate180,
            4 => Self::MirrorVertical,
            5 => Self::Transpose,
            6 => Self::Rotate90Clockwise,
            7 => Self::Transverse,
            8 => Self::Rotate270Clockwise,
            _ => Self::Normal,
        }
    }

    /// The EXIF value of this orientation, 1 to 8.
    #[must_use]
    pub const fn exif_value(self) -> u16 {
        match self {
            Self::Normal => 1,
            Self::MirrorHorizontal => 2,
            Self::Rotate180 => 3,
            Self::MirrorVertical => 4,
            Self::Transpose => 5,
            Self::Rotate90Clockwise => 6,
            Self::Transverse => 7,
            Self::Rotate270Clockwise => 8,
        }
    }

    /// Whether the transform turns the picture a quarter turn, so its width and height swap.
    #[must_use]
    pub const fn swaps_axes(self) -> bool {
        matches!(
            self,
            Self::Transpose | Self::Rotate90Clockwise | Self::Transverse | Self::Rotate270Clockwise
        )
    }

    /// Whether a decoder needs the fitted page before its first row (design §4.5): orientations 3
    /// to 8. Orientations 1 and 2 stream row by row.
    #[must_use]
    pub const fn needs_fitted_page(self) -> bool {
        self.exif_value() >= 3
    }

    /// The upright `(width, height)` of a stored picture of `width × height`.
    #[must_use]
    pub const fn oriented_size(self, width: u32, height: u32) -> (u32, u32) {
        if self.swaps_axes() {
            (height, width)
        } else {
            (width, height)
        }
    }

    /// Where the stored pixel `(x, y)` lands in the upright picture, for a stored picture of
    /// `width × height`. `None` when the pixel is outside the stored picture.
    #[must_use]
    pub fn map(self, x: u32, y: u32, width: u32, height: u32) -> Option<(u32, u32)> {
        if x >= width || y >= height {
            return None;
        }
        let flip_x = width.checked_sub(x)?.checked_sub(1)?;
        let flip_y = height.checked_sub(y)?.checked_sub(1)?;
        Some(match self {
            Self::Normal => (x, y),
            Self::MirrorHorizontal => (flip_x, y),
            Self::Rotate180 => (flip_x, flip_y),
            Self::MirrorVertical => (x, flip_y),
            Self::Transpose => (y, x),
            Self::Rotate90Clockwise => (flip_y, x),
            Self::Transverse => (flip_y, flip_x),
            Self::Rotate270Clockwise => (y, flip_x),
        })
    }
}
