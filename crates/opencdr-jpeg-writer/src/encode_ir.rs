//! The IR-fed encoder (ADR-0002 decisions 6 and 7): one verified document in, one baseline JPEG out.
//!
//! A verified JPEG document is one page with one frame: the header that declares it, its metadata (read and dropped unless
//! the request asks for it, which is refused), the frame's `FrameStart`, its `Rows` bands and the `End`. The crate is
//! called once; it pulls the rows from the stream, one MCU row at a time, and pushes the coded bytes to the sink.

use core::cell::{Cell, RefCell};

use jpeg_encoder::{Encoder, JpegColorType, SamplingFactor};
use opencdr_ir::{EncoderOptions, Layout, TAG_BEGIN, TAG_END, TAG_FRAME_START, TAG_META};

use crate::error::EncodeError;
use crate::plan::Plan;
use crate::rows::{PageRows, Rows};
use crate::sink::Sink;
use crate::source::BandSource;

/// Encodes the verified IR stream `read` returns as one baseline JPEG written through `write`.
///
/// `read` is the `read` import (`offset`, buffer) and `write` the `write` import (bytes); both are called in lockstep with
/// this function, and `write` must take each slice whole. `options` carries the request: bit 1 (write metadata) is refused
/// when the stream would need it. `quality` is the crate's quality, `1..=100`; the host passes the policy's value. The
/// output is 4:2:0 for RGB and a single luma component for gray, with the standard tables.
///
/// # Errors
///
/// [`EncodeError::OutputNotAvailable`] for Display P3, or metadata that was asked to be written; [`EncodeError::Internal`]
/// for any stream the verifier should have refused, a guard that fails (a layout with alpha or 16-bit samples, a quality
/// outside `1..=100`), a row that cannot be read (the encode stops at the next write), a refused host call (the host's
/// record names the cap) or a fault. Whatever was written before an error is the host's to discard.
pub fn encode<R, W>(
    options: EncoderOptions,
    quality: i32,
    read: R,
    write: W,
) -> Result<(), EncodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
    W: FnMut(&[u8]) -> i64,
{
    let mut source = BandSource::new(read);
    source.control(TAG_BEGIN)?;
    let header = source.header()?;
    let plan = Plan::new(&header, options, quality)?;
    // Metadata is read and dropped: with the write bit clear it is valid input that the output does not carry.
    for _ in 0..header.meta_count {
        source.control(TAG_META)?;
    }
    source.control(TAG_FRAME_START)?;
    source.reserve()?;

    let halted = Cell::new(false);
    let mut out = Sink::new(host_sink(write), &halted);
    let rows = RefCell::new(Rows::new(source, &plan, &halted)?);
    let colour = match plan.layout {
        Layout::Rgb8 => JpegColorType::Ycbcr,
        _ => JpegColorType::Luma,
    };
    let image = PageRows::new(&rows, colour);
    let mut encoder = Encoder::new(&mut out, plan.quality);
    if colour == JpegColorType::Ycbcr {
        encoder.set_sampling_factor(SamplingFactor::F_2_2);
    }
    encoder
        .encode_image(image)
        .map_err(|_| EncodeError::Internal)?;
    out.flush()?;

    let mut source = rows.into_inner().finish()?;
    source.control(TAG_END)?;
    Ok(())
}

/// The `write` import as a sink: the host must take each block whole, and a refused one halts the output.
fn host_sink<W: FnMut(&[u8]) -> i64>(mut write: W) -> impl FnMut(&[u8]) -> bool {
    move |bytes: &[u8]| i64::try_from(bytes.len()).is_ok_and(|wanted| write(bytes) == wanted)
}
