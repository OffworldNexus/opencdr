//! The strips of a page and their Deflate compression. A strip is one IR band; each Deflate strip is its own zlib stream,
//! so a reader can inflate any strip alone. The compressed strips of a page are held until the page's IFD can be written.

use opencdr_ir::Geometry;
use opencdr_zlib::{ZlibError, ZlibWriter};

use crate::error::WriteError;

/// Bytes a held strip costs beyond its compressed data: its length (tag 279) in the page's array.
const STRIP_RECORD_BYTES: usize = 8;

/// The strips of one page: the arithmetic bands of its geometry (raw rows), or the compressed strips held so far.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Strips<'a> {
    /// Raw strips: each is one band of the geometry.
    Bands(Geometry),
    /// Deflate strips: the compressed length of each, in order.
    Held(&'a [u32]),
}

impl Strips<'_> {
    /// The number of strips.
    pub(crate) fn count(self) -> u64 {
        match self {
            Self::Bands(geometry) => geometry.band_count(),
            Self::Held(lengths) => u64::try_from(lengths.len()).unwrap_or(u64::MAX),
        }
    }

    /// The stored length of strip `index`.
    pub(crate) fn len_at(self, index: u64) -> Result<u64, WriteError> {
        match self {
            Self::Bands(geometry) => geometry.band_len(index).ok_or(WriteError::Internal),
            Self::Held(lengths) => {
                let slot = usize::try_from(index).map_err(|_| WriteError::Internal)?;
                lengths
                    .get(slot)
                    .map(|len| u64::from(*len))
                    .ok_or(WriteError::Internal)
            }
        }
    }

    /// The stored length of every strip together.
    pub(crate) fn total(self) -> Result<u64, WriteError> {
        match self {
            Self::Bands(geometry) => geometry.sample_bytes().map_err(|_| WriteError::TooLarge),
            Self::Held(lengths) => lengths.iter().try_fold(0_u64, |sum, len| {
                sum.checked_add(u64::from(*len)).ok_or(WriteError::TooLarge)
            }),
        }
    }
}

/// Compresses one complete strip as its own zlib stream at level 6 and appends it to `held`, recording its length.
///
/// # Errors
///
/// [`WriteError::OutputBytesExceeded`] when the held bytes, with this strip's record, would pass `hold_max`. That is the
/// held-bytes cap, reported with the one ceiling status 2 (ADR-0003 decision 5 gives the encoder no other), not the
/// policy's `max_output_bytes`;
/// [`WriteError::Internal`] when the compressor or an allocation fails.
pub(crate) fn compress_strip(
    strip: &[u8],
    held: &mut Vec<u8>,
    lengths: &mut Vec<u32>,
    hold_max: usize,
) -> Result<(), WriteError> {
    let before = held.len();
    let records = lengths
        .len()
        .checked_add(1)
        .and_then(|strips| strips.checked_mul(STRIP_RECORD_BYTES))
        .ok_or(WriteError::OutputBytesExceeded)?;
    {
        let mut zlib = ZlibWriter::new(|chunk: &[u8]| hold_chunk(held, chunk, hold_max, records));
        zlib.write(strip).map_err(from_zlib)?;
        zlib.finish().map_err(from_zlib)?;
    }
    let produced = held.len().checked_sub(before).ok_or(WriteError::Internal)?;
    let length = u32::try_from(produced).map_err(|_| WriteError::TooLarge)?;
    lengths.try_reserve(1).map_err(|_| WriteError::Internal)?;
    lengths.push(length);
    Ok(())
}

/// Appends one run of compressed bytes, refusing it when the held bytes and `records` would pass `hold_max`.
fn hold_chunk(
    held: &mut Vec<u8>,
    chunk: &[u8],
    hold_max: usize,
    records: usize,
) -> Result<(), WriteError> {
    let projected = held
        .len()
        .checked_add(chunk.len())
        .and_then(|bytes| bytes.checked_add(records))
        .ok_or(WriteError::OutputBytesExceeded)?;
    if projected > hold_max {
        return Err(WriteError::OutputBytesExceeded);
    }
    held.try_reserve(chunk.len())
        .map_err(|_| WriteError::Internal)?;
    held.extend_from_slice(chunk);
    Ok(())
}

/// The writer's error for a zlib failure: the sink's own refusal passes through, a compressor fault is internal.
fn from_zlib(error: ZlibError<WriteError>) -> WriteError {
    match error {
        ZlibError::Sink(refusal) => refusal,
        ZlibError::Internal => WriteError::Internal,
    }
}
