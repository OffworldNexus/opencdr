//! The encoder (design §4.2, §4.4): one verified IR stream in, one PNG or APNG out.
//!
//! The stream is read frame by frame, so memory follows one band and the zlib state, never the page's height
//! or a declared count. The output is, in order: the signature, `IHDR`, `sRGB`, then for an animation `acTL`;
//! each frame is an optional `fcTL` and its compressed rows as `IDAT` (first frame) or `fdAT`; then `IEND`.
//!
//! This module is the pure encoder: it holds no `unsafe` code, and the crate's only `unsafe` attribute (the export)
//! is in `entry.rs`.

#![forbid(unsafe_code)]

mod chunks;
mod crc;
mod error;
mod filter;
mod frame;
mod layout;
mod plan;
mod rows;
mod source;

pub use error::EncodeError;

use opencdr_ir::{
    EncoderOptions, Frame, TAG_BEGIN, TAG_END, TAG_FRAME_START, TAG_HEADER, TAG_META,
};

use chunks::{DataKind, Output};
use frame::{write_fctl, write_frame};
use plan::Plan;
use rows::RowPipeline;
use source::IrSource;

/// The `sRGB` chunk body: rendering intent 0, perceptual (ADR-0002 decision 6). PNG's `gAMA` and `cHRM` are not
/// written: the sRGB chunk alone is the description the decision lists.
const SRGB_INTENT: [u8; 1] = [0];

/// Encodes the verified IR stream `read` returns as one PNG, or one APNG for more than one frame.
///
/// `read` is the `read` import (`offset`, buffer), `write` the `write` import (bytes); both are called in
/// lockstep with this function, and `write` must take each slice whole. `options` carries the request: bit 1
/// (write metadata) can only be honoured once a metadata generator exists, so a request for it that the stream
/// would need is `output-not-available`, not a silent drop.
///
/// # Errors
///
/// [`EncodeError::OutputNotAvailable`] for a colour space PNG cannot describe yet (Display P3) or metadata that
/// was requested to be written; [`EncodeError::Internal`] for any stream the verifier should have refused, a
/// refused host call, or a guard. Whatever was written before an error is the host's to discard.
pub fn encode<R, W>(options: EncoderOptions, read: R, write: W) -> Result<(), EncodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
    W: FnMut(&[u8]) -> i64,
{
    let mut source = IrSource::new(read);
    let mut out = Output::new(write);
    if !matches!(source.frame(TAG_BEGIN, 0)?, Frame::Begin) {
        return Err(EncodeError::Internal);
    }
    let header = match source.frame(TAG_HEADER, 0)? {
        Frame::Header(header) => header,
        _ => return Err(EncodeError::Internal),
    };
    let plan = Plan::new(&header, options)?;
    // Metadata is read and dropped: with the write bit clear it is valid input that the output does not carry.
    for _ in 0..header.meta_count {
        if !matches!(source.frame(TAG_META, 0)?, Frame::Meta(_)) {
            return Err(EncodeError::Internal);
        }
    }
    source.reserve(plan.max_body())?;
    let mut rows = RowPipeline::new(plan.row_bytes, plan.png.bytes_per_pixel, plan.png.sixteen)?;

    let ihdr = plan.ihdr();
    out.signature()?;
    out.chunk(*b"IHDR", &[ihdr.as_slice()])?;
    out.chunk(*b"sRGB", &[SRGB_INTENT.as_slice()])?;
    if plan.apng() {
        let actl = plan.actl();
        out.chunk(*b"acTL", &[actl.as_slice()])?;
    }
    for index in 0..u64::from(plan.frames) {
        let delay_ms = match source.frame(TAG_FRAME_START, 0)? {
            Frame::FrameStart { delay_ms } => delay_ms,
            _ => return Err(EncodeError::Internal),
        };
        if plan.apng() {
            write_fctl(&mut out, &plan, delay_ms)?;
        }
        let kind = if index == 0 {
            DataKind::Idat
        } else {
            DataKind::FdAt
        };
        write_frame(&mut source, &mut out, &plan, kind, &mut rows)?;
    }
    if !matches!(source.frame(TAG_END, 0)?, Frame::End) {
        return Err(EncodeError::Internal);
    }
    out.chunk(*b"IEND", &[])
}
