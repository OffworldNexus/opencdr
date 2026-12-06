//! The frame writer (design §4.2): a decoder writes one complete IR v1 frame per host call.

use opencdr_ir::Frame;

use crate::error::GuestError;

/// Writes IR frames through `sink`, the `write` import with its buffer. Each [`FrameWriter::write_frame`]
/// encodes one frame with `opencdr-ir` and makes one host call with its whole canonical bytes.
///
/// # Errors and stopping
///
/// Every `write_frame` returns `Result`. After the first `Err`, a decoder must stop at once: return
/// its status without writing another frame, and without reading further input. The host has
/// already fixed the outcome, and later imports trap.
///
/// # Memory
///
/// The writer keeps one scratch buffer, the encoding of the frame in flight. Its size is the largest
/// frame the decoder writes, at most the host's `max_ir_frame_bytes` (`8 + BAND_BYTES`, 524,296
/// bytes for a band), and it is reused across frames, so the decoder's memory does not grow with the
/// number of frames.
pub struct FrameWriter<S> {
    sink: S,
    scratch: Vec<u8>,
}

impl<S: FnMut(&[u8]) -> i64> FrameWriter<S> {
    /// A writer that sends every frame to `sink`.
    pub fn new(sink: S) -> Self {
        Self {
            sink,
            scratch: Vec::new(),
        }
    }

    /// Encodes `frame` and writes it in one host call.
    ///
    /// # Errors
    ///
    /// [`GuestError::Encode`] when the frame is not canonical IR v1; [`GuestError::Refused`] when the
    /// host refuses the call or answers with a count the call cannot have; [`GuestError::ShortWrite`]
    /// when it accepts fewer bytes than the frame holds. After any of them, stop (see the type docs).
    pub fn write_frame(&mut self, frame: &Frame<'_>) -> Result<(), GuestError> {
        self.scratch.clear();
        frame
            .encode(&mut self.scratch)
            .map_err(GuestError::Encode)?;
        let expected = i64::try_from(self.scratch.len()).map_err(|_| GuestError::Refused)?;
        let written = (self.sink)(&self.scratch);
        if written == expected {
            Ok(())
        } else if (0..expected).contains(&written) {
            Err(GuestError::ShortWrite)
        } else {
            Err(GuestError::Refused)
        }
    }
}
