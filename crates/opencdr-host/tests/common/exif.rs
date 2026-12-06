//! Placing a field in an EXIF block for the metadata tests: IFD0, the Exif sub-IFD or the GPS sub-IFD.

use opencdr_testkit::exif::{Field, exif_block, tiff};

/// Which directory a block's fields go in.
#[derive(Clone, Copy, Debug)]
pub enum Ifd {
    /// IFD0.
    Zero,
    /// The Exif sub-IFD.
    Exif,
    /// The GPS sub-IFD.
    Gps,
}

/// An `eXIf` body with `fields` in `ifd`.
#[must_use]
pub fn block(ifd: Ifd, fields: Vec<Field>) -> Vec<u8> {
    let placed = match ifd {
        Ifd::Zero => tiff(fields, None, None),
        Ifd::Exif => tiff(Vec::new(), Some(fields), None),
        Ifd::Gps => tiff(Vec::new(), None, Some(fields)),
    };
    exif_block(&placed)
}
