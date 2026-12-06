//! Runs the encoder on a stream with the host calls as closures: the `read` import serves `stream`, and `write`
//! collects the output.

use opencdr_guest_png::{EncodeError, encode};
use opencdr_ir::EncoderOptions;

/// The `read` import over `stream`: copies from the offset, a short count at the end, `0` past it.
pub fn reader(stream: &[u8]) -> impl FnMut(u64, &mut [u8]) -> i64 + '_ {
    move |offset, buf| {
        let Ok(start) = usize::try_from(offset) else {
            return -1;
        };
        let Some(rest) = stream.get(start..) else {
            return 0;
        };
        let count = rest.len().min(buf.len());
        let (Some(src), Some(dst)) = (rest.get(..count), buf.get_mut(..count)) else {
            return -1;
        };
        dst.copy_from_slice(src);
        i64::try_from(count).unwrap_or(-1)
    }
}

/// Encodes `stream` with `options` and returns the output bytes.
///
/// # Errors
///
/// The encoder's refusal, as it returns it.
pub fn run(options: EncoderOptions, stream: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    encode(options, reader(stream), |bytes: &[u8]| {
        out.extend_from_slice(bytes);
        i64::try_from(bytes.len()).unwrap_or(-1)
    })?;
    Ok(out)
}

/// The options of a plain encode: lossless (the only mode PNG has) and no metadata.
#[must_use]
pub const fn plain() -> EncoderOptions {
    EncoderOptions::new(false, false)
}
