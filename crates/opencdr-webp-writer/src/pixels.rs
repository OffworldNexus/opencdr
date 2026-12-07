//! The still's samples: every `Rows` band of the one frame, read into one buffer of exactly `width × height × C` bytes. The
//! buffer is reserved from the verified header's geometry, never from a count the stream states, and it is the whole
//! picture: both codecs need every row before they can encode any of it.

use opencdr_ir::{Frame, Geometry, ImageHeader, TAG_FRAME_START, TAG_ROWS};

use crate::error::EncodeError;
use crate::guard::Shape;
use crate::source::IrSource;

/// Reads the page's `FrameStart` and every band that follows it into one buffer of `shape.len` bytes.
///
/// # Errors
///
/// [`EncodeError::Internal`] for a frame other than the expected one, a band whose length is not the geometry's, a total
/// that is not `shape.len`, or an allocation that fails.
pub(crate) fn read_still<R>(
    source: &mut IrSource<R>,
    header: &ImageHeader,
    shape: Shape,
) -> Result<Vec<u8>, EncodeError>
where
    R: FnMut(u64, &mut [u8]) -> i64,
{
    if !matches!(source.frame(TAG_FRAME_START, 0)?, Frame::FrameStart { .. }) {
        return Err(EncodeError::Internal);
    }
    let geometry = Geometry::new(header.width, header.height, header.layout)?;
    let total = u64::try_from(shape.len).map_err(|_| EncodeError::Internal)?;
    if geometry.sample_bytes()? != total {
        return Err(EncodeError::Internal);
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(shape.len)
        .map_err(|_| EncodeError::Internal)?;
    for band in 0..geometry.band_count() {
        let len = geometry.band_len(band).ok_or(EncodeError::Internal)?;
        let Frame::Rows(samples) = source.frame(TAG_ROWS, len)? else {
            return Err(EncodeError::Internal);
        };
        if u64::try_from(samples.len()).map_err(|_| EncodeError::Internal)? != len {
            return Err(EncodeError::Internal);
        }
        bytes.extend_from_slice(samples);
    }
    if bytes.len() == shape.len {
        Ok(bytes)
    } else {
        Err(EncodeError::Internal)
    }
}
