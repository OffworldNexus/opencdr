//! The PNG reader over the input (design §4.3): the `png` crate reads through a positional cursor, with its limits set
//! by the decoder and its transformations limited to `EXPAND` (palette, low bit depths and `tRNS` become 8-bit samples
//! with alpha where the file declares it). It never strips 16-bit samples, so the pipeline sees every bit. Text and ICC
//! chunks are ignored by the reader: the decoder never reads them (text is not metadata, and a profile is refused).
//!
//! Rows stream one at a time, except Adam7: an interlaced image is assembled whole in a buffer reserved fallibly
//! before its first row. That is the documented whole-frame exception of design §6: its memory is the image's, and
//! an allocation the host refuses ends as `memory-exceeded` after the host's own record. Every row the reader hands
//! over is checked against the header's shape, and so is the row count: a mismatch is a decoder fault (`internal-error`).

use core::cell::Cell;
use std::io::BufReader;

use png::{BitDepth, ColorType, Decoder, Limits, Reader, Transformations};

use super::error::DecodeError;
use super::input::{Cursor, Input};
use super::plan::Shape;
use super::prescan::Scan;

/// The most memory the PNG reader may hold for one image's chunks and frame buffer: 256 MiB.
pub const READER_LIMIT: usize = 1 << 28;

/// The PNG reader's stream: the positional cursor behind a buffer, which `png` needs for `BufRead` and `Seek`.
pub type PngStream<'input, 'flag, R> = BufReader<Cursor<'input, 'flag, R>>;

/// Opens the PNG over `input`: the signature, the header and the chunks up to the first `IDAT`.
///
/// # Errors
///
/// The `png` crate's own refusal, which [`map_error`] classifies.
pub fn open<'input, 'flag, R>(
    input: &'input mut Input<'flag, R>,
) -> Result<Reader<PngStream<'input, 'flag, R>>, png::DecodingError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
{
    let mut decoder = Decoder::new_with_limits(
        BufReader::new(Cursor::new(input)),
        Limits {
            bytes: READER_LIMIT,
        },
    );
    decoder.set_transformations(Transformations::EXPAND);
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.read_info()
}

/// The shape of the samples `EXPAND` hands out for a stored colour type and depth, or `None` for a shape the
/// decoder does not read (an indexed output, which `EXPAND` never leaves).
#[must_use]
pub const fn shape_of(colour: ColorType, depth: BitDepth) -> Option<Shape> {
    let depth = match depth {
        BitDepth::Eight => 8,
        BitDepth::Sixteen => 16,
        _ => return None,
    };
    let (colour_channels, alpha) = match colour {
        ColorType::Grayscale => (1, false),
        ColorType::GrayscaleAlpha => (1, true),
        ColorType::Rgb => (3, false),
        ColorType::Rgba => (3, true),
        ColorType::Indexed => return None,
    };
    Some(Shape {
        colour: colour_channels,
        alpha,
        depth,
    })
}

/// Classifies a `png` refusal: a refused host read is the host's, a limit the decoder set is unsupported input, and
/// every other refusal is a malformed file.
#[must_use]
pub fn map_error(error: &png::DecodingError, refused: &Cell<bool>) -> DecodeError {
    if refused.get() {
        return DecodeError::Internal;
    }
    match error {
        png::DecodingError::LimitsExceeded => DecodeError::Unsupported,
        _ => DecodeError::Malformed,
    }
}

/// The bytes of one source row of the scan's shape: width × samples × bytes per sample, checked.
fn expected_row_bytes(scan: &Scan) -> Result<usize, DecodeError> {
    let shape = Shape::of_source(scan);
    usize::try_from(scan.width)
        .ok()
        .and_then(|w| w.checked_mul(shape.samples()))
        .and_then(|n| n.checked_mul(usize::from(shape.depth / 8)))
        .filter(|bytes| *bytes > 0)
        .ok_or(DecodeError::Internal)
}

/// Streams the rows of the image to `on_row`, one source row of bytes each, in order.
///
/// # Errors
///
/// [`map_error`] for a `png` refusal; [`DecodeError::Internal`] when the frame buffer of an interlaced image cannot be
/// reserved, when a row is not the header's row size, when the row count is not the header's height, or when `on_row`
/// refuses a row.
pub fn stream<'input, 'flag, R, F>(
    reader: &mut Reader<PngStream<'input, 'flag, R>>,
    scan: &Scan,
    refused: &Cell<bool>,
    mut on_row: F,
) -> Result<(), DecodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
    F: FnMut(&[u8]) -> Result<(), DecodeError>,
{
    let row_bytes = expected_row_bytes(scan)?;
    let height = usize::try_from(scan.height).map_err(|_| DecodeError::Internal)?;
    if scan.interlaced {
        let size = reader.output_buffer_size().ok_or(DecodeError::Internal)?;
        if size != row_bytes.checked_mul(height).ok_or(DecodeError::Internal)? {
            return Err(DecodeError::Internal);
        }
        let mut image = Vec::new();
        image
            .try_reserve_exact(size)
            .map_err(|_| DecodeError::Internal)?;
        image.resize(size, 0);
        reader
            .next_frame(&mut image)
            .map_err(|error| map_error(&error, refused))?;
        for row in image.chunks_exact(row_bytes) {
            on_row(row)?;
        }
    } else {
        let mut rows = 0_usize;
        while let Some(row) = reader
            .next_row()
            .map_err(|error| map_error(&error, refused))?
        {
            if row.data().len() != row_bytes {
                return Err(DecodeError::Internal);
            }
            rows = rows.checked_add(1).ok_or(DecodeError::Internal)?;
            on_row(row.data())?;
        }
        if rows != height {
            return Err(DecodeError::Internal);
        }
    }
    Ok(())
}
