//! One frame of the output: its `fcTL` (animation only), then its compressed rows as one zlib stream, cut into
//! `IDAT` or `fdAT` chunks as they are produced.

use opencdr_ir::{Frame, MAX_DELAY_MS, TAG_ROWS};
use opencdr_zlib::ZlibWriter;

use super::chunks::{DataKind, DataStream, Output};
use super::error::EncodeError;
use super::plan::Plan;
use super::rows::RowPipeline;
use super::source::IrSource;

/// The delay of a frame as APNG's `fcTL` fraction, in seconds: `(numerator, denominator)`.
///
/// A delay of at most 65.535 s is exact: `delay_ms / 1000`. Above that the numerator would not fit 16 bits at
/// millisecond precision, so the delay is rounded to the nearest 10 ms (`/ 100`). The IR's ceiling is 655.35 s,
/// which that rounding keeps within 16 bits. The rounding is the only change of a delay this encoder makes.
///
/// # Errors
///
/// [`EncodeError::Internal`] for a delay above the IR's ceiling.
pub fn delay_fraction(delay_ms: u32) -> Result<(u16, u16), EncodeError> {
    if delay_ms > MAX_DELAY_MS {
        return Err(EncodeError::Internal);
    }
    if delay_ms <= u32::from(u16::MAX) {
        let numerator = u16::try_from(delay_ms).map_err(|_| EncodeError::Internal)?;
        return Ok((numerator, 1000));
    }
    let tenths = delay_ms.checked_add(5).ok_or(EncodeError::Internal)? / 10;
    let numerator = u16::try_from(tenths).map_err(|_| EncodeError::Internal)?;
    Ok((numerator, 100))
}

/// Writes the `fcTL` of one animation frame: the full canvas at offset `0,0`, the delay, disposal `NONE` and
/// blend `SOURCE`.
///
/// # Errors
///
/// As [`delay_fraction`], or a refused write.
pub fn write_fctl<W: FnMut(&[u8]) -> i64>(
    out: &mut Output<W>,
    plan: &Plan,
    delay_ms: u32,
) -> Result<(), EncodeError> {
    let (numerator, denominator) = delay_fraction(delay_ms)?;
    let seq = out.next_seq()?;
    let mut body = Vec::with_capacity(26);
    body.extend_from_slice(&seq.to_be_bytes());
    body.extend_from_slice(&plan.width.to_be_bytes());
    body.extend_from_slice(&plan.height.to_be_bytes());
    body.extend_from_slice(&0_u32.to_be_bytes());
    body.extend_from_slice(&0_u32.to_be_bytes());
    body.extend_from_slice(&numerator.to_be_bytes());
    body.extend_from_slice(&denominator.to_be_bytes());
    // dispose_op NONE (0) and blend_op SOURCE (0).
    body.extend_from_slice(&[0, 0]);
    out.chunk(*b"fcTL", &[body.as_slice()])
}

/// Writes one frame: its band loop into one zlib stream, the stream's chunks, and the row check.
///
/// # Errors
///
/// [`EncodeError::Internal`] for a frame the verifier should have refused (a band out of place, a missing
/// `Rows`, a row count other than the height) or a refused write; see the guards in each step.
pub fn write_frame<R, W>(
    source: &mut IrSource<R>,
    out: &mut Output<W>,
    plan: &Plan,
    kind: DataKind,
    rows: &mut RowPipeline,
) -> Result<(), EncodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
    W: FnMut(&[u8]) -> i64,
{
    let mut data = DataStream::new(kind)?;
    rows.start_image();
    {
        let mut zlib = ZlibWriter::new(|bytes: &[u8]| data.feed(&mut *out, bytes));
        for index in 0..plan.geometry.band_count() {
            let len = plan.geometry.band_len(index).ok_or(EncodeError::Internal)?;
            let Frame::Rows(samples) = source.frame(TAG_ROWS, len)? else {
                return Err(EncodeError::Internal);
            };
            rows.band(&mut zlib, samples)?;
        }
        zlib.finish().map_err(EncodeError::from_zlib)?;
    }
    data.finish(out)?;
    rows.check_complete(u64::from(plan.height))
}
