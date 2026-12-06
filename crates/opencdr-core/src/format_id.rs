//! The format ids the identify guest returns (ADR-0001 decision 7, design §4.3). One closed enum, so
//! each id exists once: `opencdr-policy`'s format table names every row by one of these.

/// A format id. The discriminants are the wire values of the identify guest's result, `1` to `20`;
/// `0` is never an id. `Raw` is reported by the TIFF decoder's status `11`, not by a prefix rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum FormatId {
    /// PNG, decoded and written.
    Png = 1,
    /// JPEG, decoded.
    Jpeg = 2,
    /// GIF, decoded.
    Gif = 3,
    /// WebP, decoded and written.
    Webp = 4,
    /// BMP, decoded.
    Bmp = 5,
    /// TIFF, decoded.
    Tiff = 6,
    /// HEIC, recognised and refused.
    Heic = 7,
    /// HEIF, recognised and refused.
    Heif = 8,
    /// AVIF, recognised and refused.
    Avif = 9,
    /// JPEG 2000, recognised and refused.
    Jpeg2000 = 10,
    /// SVG, recognised and refused.
    Svg = 11,
    /// Canon CR2, recognised and refused.
    Cr2 = 12,
    /// Canon CRW, recognised and refused.
    Crw = 13,
    /// Canon CR3, recognised and refused.
    Cr3 = 14,
    /// Olympus ORF, recognised and refused.
    Orf = 15,
    /// Panasonic RW2, recognised and refused.
    Rw2 = 16,
    /// Fujifilm RAF, recognised and refused.
    Raf = 17,
    /// Minolta MRW, recognised and refused.
    Mrw = 18,
    /// Sigma X3F, recognised and refused.
    X3f = 19,
    /// Camera RAW in TIFF, reported by the TIFF decoder's status `11`.
    Raw = 20,
}

impl FormatId {
    /// Every id, in wire order.
    pub const ALL: [Self; 20] = [
        Self::Png,
        Self::Jpeg,
        Self::Gif,
        Self::Webp,
        Self::Bmp,
        Self::Tiff,
        Self::Heic,
        Self::Heif,
        Self::Avif,
        Self::Jpeg2000,
        Self::Svg,
        Self::Cr2,
        Self::Crw,
        Self::Cr3,
        Self::Orf,
        Self::Rw2,
        Self::Raf,
        Self::Mrw,
        Self::X3f,
        Self::Raw,
    ];

    /// The wire value of the id, `1` to `20`.
    #[must_use]
    pub const fn code(self) -> u16 {
        self as u16
    }

    /// The id with wire value `value`, or `None` for zero and for every value outside the table.
    #[must_use]
    pub fn from_u64(value: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|id| u64::from(id.code()) == value)
    }
}
