//! The IR-fed encoder: one verified still in, one RIFF WebP out, in one `write` call.
//!
//! Order of work: the request's refusals (the quality), then the header's (colour, metadata, counts, layout, sides), then
//! the bands, the `End` frame and the end of the stream, and only then the codec. Every refusal comes before the codec
//! runs, so no output exists to discard; the codec's output then goes to `write` in one call.

use opencdr_ir::{EncoderOptions, Frame, ImageHeader, TAG_BEGIN, TAG_END, TAG_HEADER, TAG_META};

use crate::codec;
use crate::error::EncodeError;
use crate::guard;
use crate::pixels;
use crate::source::IrSource;

/// Encodes the verified still `read` returns as one RIFF WebP, written to `write` in a single call.
///
/// `read` is the `read` import (`offset`, buffer) and `write` the `write` import (bytes). Both are called in lockstep with
/// this function; `write` must take the whole slice. `quality` is the lossy quality, `1..=100`, and is ignored for a
/// lossless request (`options.lossless()`). `options` carries the request: a metadata write bit the stream would need
/// is `output-not-available`, and so is a Display P3 still.
///
/// # Errors
///
/// [`EncodeError::OutputNotAvailable`] for Display P3, or for metadata that was asked to be written;
/// [`EncodeError::Internal`] for a quality outside `1..=100` on a lossy request, a layout other than RGB8 or RGBA8, a side
/// outside the codec's range, a page or frame count other than one, any stream the verifier should have refused, a
/// refused `write`, or a codec that fails. Whatever was written before an error is the host's to discard; nothing is
/// written before the codec returns.
pub fn encode<R, W>(
    quality: i32,
    options: EncoderOptions,
    read: R,
    write: W,
) -> Result<(), EncodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
    W: FnMut(&[u8]) -> i64,
{
    let mode = guard::mode(quality, options)?;
    let mut source = IrSource::new(read);
    if !matches!(source.frame(TAG_BEGIN, 0)?, Frame::Begin) {
        return Err(EncodeError::Internal);
    }
    let header = header_of(source.frame(TAG_HEADER, 0)?)?;
    guard::check_first(&header, options)?;
    let shape = guard::shape(&header, mode)?;
    // Metadata is read and dropped: with the write bit clear it is valid input that the output does not carry.
    for _ in 0..header.meta_count {
        if !matches!(source.frame(TAG_META, 0)?, Frame::Meta(_)) {
            return Err(EncodeError::Internal);
        }
    }
    let bytes = pixels::read_still(&mut source, &header, shape)?;
    if !matches!(source.frame(TAG_END, 0)?, Frame::End) {
        return Err(EncodeError::Internal);
    }
    source.expect_end()?;
    let webp = codec::encode(mode, shape, &bytes)?;
    write_whole(&webp, write)
}

/// The header a frame carries, or an encoder fault for any other frame.
fn header_of(frame: Frame<'_>) -> Result<ImageHeader, EncodeError> {
    match frame {
        Frame::Header(header) => Ok(header),
        _ => Err(EncodeError::Internal),
    }
}

/// The `write` import as one call: the sink must take the whole slice, or the output is refused.
fn write_whole<W: FnMut(&[u8]) -> i64>(bytes: &[u8], mut write: W) -> Result<(), EncodeError> {
    let wanted = i64::try_from(bytes.len()).map_err(|_| EncodeError::Internal)?;
    if write(bytes) == wanted {
        Ok(())
    } else {
        Err(EncodeError::Internal)
    }
}
