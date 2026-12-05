//! OpenCDR allow-listed metadata (IMG-4, design §4.6 and §4.7): reads the closed set of fields of
//! the IR table from an EXIF block, and nothing else.
//!
//! The reader is bounded: the entry count per directory, the bytes of any value and the number of
//! directories are capped, and every offset is checked. Values are typed with `opencdr-ir`'s
//! [`MetaEntry`], so what it returns is what a frame can carry. A field that fails its rule (its
//! range, its calendar, its text) is dropped and never repaired; the rest of the block is kept. A
//! block that is not a readable TIFF structure is a [`MetadataError`], and the caller keeps no
//! metadata from it.
//!
//! ```text
//! block -> TIFF header -> IFD0 (camera, artist, copyright, description)
//!                      -> Exif sub-IFD (lens, capture time and offset, exposure, f-number,
//!                                       ISO, focal length)
//!                      -> GPS sub-IFD (position, altitude)
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod allow;
mod exif;
mod fields;
mod text;

use core::fmt;

pub use allow::AllowList;
pub use opencdr_ir::MetaEntry;
pub use text::is_valid_text;

/// Why a block could not be read at all. Its text names no byte of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MetadataError {
    /// The block is not a TIFF structure this reader can walk within its bounds.
    Malformed,
}

impl fmt::Display for MetadataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the metadata block is not a readable TIFF structure")
    }
}

impl std::error::Error for MetadataError {}

/// Reads the fields `allow` permits from an EXIF block, in ascending field order, one entry per
/// field, each typed and within its IR rule.
///
/// # Errors
///
/// [`MetadataError::Malformed`] when the TIFF header or IFD0 cannot be walked within the bounds.
/// A malformed sub-IFD only drops its own fields.
pub fn read_exif(block: &[u8], allow: &AllowList) -> Result<Vec<MetaEntry>, MetadataError> {
    exif::read(block, allow)
}

/// The EXIF orientation of a block, as its value `1` to `8`, for `opencdr_policy::Orientation`.
/// Reads IFD0's `Orientation` only; an absent, malformed or out-of-range value, or a block that
/// cannot be walked within its bounds, is `None`. It never reads another field.
#[must_use]
pub fn read_orientation(block: &[u8]) -> Option<u16> {
    exif::read_orientation(block)
}
