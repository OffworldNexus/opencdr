//! The file's `eXIf` block, read once before the header (IMG-3, IMG-4). The orientation is always read: it is applied
//! to the pixels, whatever the metadata mode. The metadata is parsed only when the mode keeps fields, and only the
//! fields the attempt's mask permits are read. A block that is over the cap, truncated by the end of the input, or not
//! a readable TIFF structure is ignored whole: orientation 1, no metadata, never a failure of the decode.

use opencdr_core::Orientation;
use opencdr_ir::{MetaEntry, MetaFields, MetaMode};
use opencdr_metadata::MetaRead;

use super::error::DecodeError;
use super::input::Input;
use super::prescan::ExifSpan;

/// The orientation and the metadata entries one file's `eXIf` block gives the decoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exif {
    /// The EXIF orientation, `Normal` when the file has none that is readable.
    pub orientation: Orientation,
    /// The permitted metadata entries, in ascending field order, each field once. Empty unless the mode keeps fields.
    pub entries: Vec<MetaEntry>,
    /// The permitted fields the block carried and the decoder dropped (their values failed the IR rule): the report's
    /// `dropped` count. Zero unless the mode keeps fields.
    pub dropped: u8,
}

impl Exif {
    /// No block: orientation 1 and no metadata.
    #[must_use]
    pub fn none() -> Self {
        Self {
            orientation: Orientation::Normal,
            entries: Vec::new(),
            dropped: 0,
        }
    }
}

/// Reads the `eXIf` block at `span`, when the file has one, and settles its orientation and metadata.
///
/// # Errors
///
/// [`DecodeError::Internal`] when the host refuses a read or the block cannot be reserved; a block that is merely
/// unreadable is not an error (see the module docs).
pub fn read<R: FnMut(u64, &mut [u8]) -> i64>(
    input: &mut Input<'_, R>,
    span: Option<ExifSpan>,
    mode: MetaMode,
    mask: MetaFields,
) -> Result<Exif, DecodeError> {
    let Some(span) = span else {
        return Ok(Exif::none());
    };
    let Some(block) = read_block(input, span)? else {
        return Ok(Exif::none());
    };
    let orientation = opencdr_metadata::read_orientation(&block)
        .map_or(Orientation::Normal, Orientation::from_exif);
    let keeps = mode != MetaMode::None && !mask.is_empty();
    // Under `metadata = "none"` (or an empty mask) the block's fields are never parsed: nothing is read, nothing is dropped.
    let read = if keeps {
        opencdr_metadata::read_fields(&block, mask).unwrap_or_default()
    } else {
        MetaRead::default()
    };
    Ok(Exif {
        orientation,
        entries: read.entries,
        dropped: read.dropped,
    })
}

/// The block's bytes, or `None` when the input ends before the block does.
fn read_block<R: FnMut(u64, &mut [u8]) -> i64>(
    input: &mut Input<'_, R>,
    span: ExifSpan,
) -> Result<Option<Vec<u8>>, DecodeError> {
    let len = usize::try_from(span.length).map_err(|_| DecodeError::Internal)?;
    let mut block = Vec::new();
    block
        .try_reserve_exact(len)
        .map_err(|_| DecodeError::Internal)?;
    block.resize(len, 0);
    let count = input.fill(span.offset, &mut block)?;
    Ok((count == len).then_some(block))
}
