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

mod exif;
mod fields;
mod text;

use core::fmt;

use opencdr_ir::MetaFields;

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

/// What one EXIF block gave the decoder: the entries it emitted, and how many permitted fields it carried but did not
/// emit. A field is dropped when its value failed its IR rule (the decoder's `dropped` count, report bits 25 to 28).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MetaRead {
    /// The emitted entries, in ascending field order, each field once.
    pub entries: Vec<MetaEntry>,
    /// The permitted fields the block carries that were not emitted (`0` to 14).
    pub dropped: u8,
}

/// Reads the fields `mask` permits from an EXIF block, in ascending field order, one entry per field,
/// each typed and within its IR rule, and counts the permitted fields it dropped. `mask` is the policy's
/// [`MetaFields`]: the fields the shipped (Lean) verifier enforces, so nothing outside it is read. Which
/// in-mask fields are present is up to the honest decoder.
///
/// # Errors
///
/// [`MetadataError::Malformed`] when the TIFF header or IFD0 cannot be walked within the bounds.
/// A malformed sub-IFD only drops its own fields, and those are not counted: nothing was read from them.
pub fn read_fields(block: &[u8], mask: MetaFields) -> Result<MetaRead, MetadataError> {
    exif::read(block, mask)
}

/// The entries [`read_fields`] emits, without the count.
///
/// # Errors
///
/// As [`read_fields`].
pub fn read_exif(block: &[u8], mask: MetaFields) -> Result<Vec<MetaEntry>, MetadataError> {
    read_fields(block, mask).map(|read| read.entries)
}

/// The EXIF orientation of a block, as its value `1` to `8`, for `opencdr_policy::Orientation`.
/// Reads IFD0's `Orientation` only; an absent, malformed or out-of-range value, or a block that
/// cannot be walked within its bounds, is `None`. It never reads another field.
#[must_use]
pub fn read_orientation(block: &[u8]) -> Option<u16> {
    exif::read_orientation(block)
}
