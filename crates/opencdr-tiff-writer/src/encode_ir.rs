//! The IR-fed encoder (ADR-0002 decisions 6 and 7): one verified document in, one classic TIFF out, every strip Deflate.
//!
//! A verified document is a first page (its header carries the page count and the metadata count) and the pages after
//! it. Each page has exactly one frame, so a multi-frame page is an encoder fault, never a silent cut to its first frame.

use opencdr_ir::{
    ColorSpace, EncoderOptions, Frame, Geometry, ImageHeader, TAG_BEGIN, TAG_END, TAG_FRAME_START,
    TAG_HEADER, TAG_META, TAG_ROWS,
};

use crate::error::{EncodeError, WriteError};
use crate::limits::WriterLimits;
use crate::source::IrSource;
use crate::spec::{Compression, PageSpec};
use crate::writer::TiffWriter;

/// Encodes the verified IR stream `read` returns as one classic TIFF, every page Adobe Deflate.
///
/// `read` is the `read` import (`offset`, buffer) and `write` the `write` import (bytes); both are called in lockstep with
/// this function, and `write` must take each slice whole. `options` carries the request. `limits` are the writer's own:
/// the byte ceiling and the held-bytes cap (a guest passes [`WriterLimits::default`]; a test injects smaller ones). Lossless
/// is the only way TIFF encodes, so its bit is ignored; metadata writing is not offered, so a request for it that the
/// stream would need is `output-not-available`.
///
/// # Errors
///
/// [`EncodeError::OutputNotAvailable`] for Display P3 or metadata that was asked to be written;
/// [`EncodeError::OutputBytesExceeded`] when a page would pass the ceiling or its held bytes would pass `hold_max`;
/// [`EncodeError::Internal`] for any stream the verifier should have refused, a refused host call or a guard. Whatever was
/// written before an error is the host's to discard.
pub fn encode<R, W>(
    options: EncoderOptions,
    limits: WriterLimits,
    read: R,
    write: W,
) -> Result<(), EncodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
    W: FnMut(&[u8]) -> i64,
{
    let mut source = IrSource::new(read);
    if !matches!(source.frame(TAG_BEGIN, 0)?, Frame::Begin) {
        return Err(EncodeError::Internal);
    }
    let first = header_of(source.frame(TAG_HEADER, 0)?)?;
    check_first(&first, options)?;
    // Metadata is read and dropped: with the write bit clear it is valid input that the output does not carry.
    for _ in 0..first.meta_count {
        if !matches!(source.frame(TAG_META, 0)?, Frame::Meta(_)) {
            return Err(EncodeError::Internal);
        }
    }
    let mut out = TiffWriter::new(host_sink(write), limits);
    for index in 0..first.page_count {
        let header = if index == 0 {
            first
        } else {
            let later = header_of(source.frame(TAG_HEADER, 0)?)?;
            check_later(&first, &later)?;
            later
        };
        if !matches!(source.frame(TAG_FRAME_START, 0)?, Frame::FrameStart { .. }) {
            return Err(EncodeError::Internal);
        }
        let geometry = Geometry::new(header.width, header.height, header.layout)
            .map_err(|_| EncodeError::Internal)?;
        let more = index
            .checked_add(1)
            .is_some_and(|next| next < first.page_count);
        out.begin_page(
            PageSpec::from_layout(header.layout, header.width, header.height),
            Compression::Deflate,
            more,
        )?;
        for band in 0..geometry.band_count() {
            let len = geometry.band_len(band).ok_or(EncodeError::Internal)?;
            let Frame::Rows(samples) = source.frame(TAG_ROWS, len)? else {
                return Err(EncodeError::Internal);
            };
            out.push_rows(samples)?;
        }
        out.end_page()?;
    }
    if !matches!(source.frame(TAG_END, 0)?, Frame::End) {
        return Err(EncodeError::Internal);
    }
    Ok(())
}

/// The header a frame carries, or an encoder fault for any other frame.
fn header_of(frame: Frame<'_>) -> Result<ImageHeader, EncodeError> {
    match frame {
        Frame::Header(header) => Ok(header),
        _ => Err(EncodeError::Internal),
    }
}

/// The first header's refusals: a colour space TIFF cannot describe yet, metadata the writer cannot write, and the
/// frame and page counts a TIFF page cannot hold. Usage refusals come from the policy first; these are the encoder's.
fn check_first(header: &ImageHeader, options: EncoderOptions) -> Result<(), EncodeError> {
    if header.color_space != ColorSpace::Srgb {
        return Err(EncodeError::OutputNotAvailable);
    }
    if options.write_metadata() && header.meta_count > 0 {
        return Err(EncodeError::OutputNotAvailable);
    }
    if header.page_count == 0 || header.frame_count != 1 {
        return Err(EncodeError::Internal);
    }
    Ok(())
}

/// A later page's header: one frame, no counts of its own, and the first page's layout and colour space.
fn check_later(first: &ImageHeader, later: &ImageHeader) -> Result<(), EncodeError> {
    if later.meta_count != 0
        || later.page_count != 0
        || later.frame_count != 1
        || later.layout != first.layout
        || later.color_space != first.color_space
    {
        return Err(EncodeError::Internal);
    }
    Ok(())
}

/// The `write` import as a sink: each run must be taken whole, and a refused run is an encoder fault (the host's own
/// record of the refusal decides the outcome first).
fn host_sink<W: FnMut(&[u8]) -> i64>(mut write: W) -> impl FnMut(&[u8]) -> Result<(), WriteError> {
    move |bytes: &[u8]| {
        let wanted = i64::try_from(bytes.len()).map_err(|_| WriteError::Internal)?;
        if write(bytes) == wanted {
            Ok(())
        } else {
            Err(WriteError::Internal)
        }
    }
}
