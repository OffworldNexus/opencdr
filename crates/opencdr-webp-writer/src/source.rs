//! The verified IR stream, read frame by frame through the `read` import. Offsets only move forward, so a host can never
//! make the encoder rewind. The buffer holds one frame, and its size is the body the caller allowed, never a count the
//! stream states. The reader's shape is the TIFF writer's (`opencdr-tiff-writer`): one reader per encoder crate until
//! the IR crate owns it.

use opencdr_core::{read_at, read_exact};
use opencdr_ir::{CONTROL_WINDOW, Frame, PREFIX_BYTES, TAG_ROWS, split_prefix};

use crate::error::EncodeError;

/// Reads the verified stream frame by frame.
pub(crate) struct IrSource<R> {
    read: R,
    offset: u64,
    buf: Vec<u8>,
}

impl<R: FnMut(u64, &mut [u8]) -> i64> IrSource<R> {
    /// A source over the `read` import, positioned at the start of the stream.
    pub(crate) const fn new(read: R) -> Self {
        Self {
            read,
            offset: 0,
            buf: Vec::new(),
        }
    }

    /// Reads the next frame, which must carry `tag`. A `Rows` body must be `rows_len` bytes, the length the page's
    /// geometry derives; any other body is at most one control frame. The length is checked before the body is read.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a stream that ends early, a tag other than `tag`, a body longer than allowed, or an
    /// allocation that fails. The verifier never passes such a stream, so each is an encoder fault.
    pub(crate) fn frame(&mut self, tag: u32, rows_len: u64) -> Result<Frame<'_>, EncodeError> {
        let mut head = [0_u8; PREFIX_BYTES];
        read_exact(&mut self.read, self.offset, &mut head)?;
        self.offset = advance(self.offset, PREFIX_BYTES)?;
        let (found_tag, body_len) = split_prefix(&head).ok_or(EncodeError::Internal)?;
        if found_tag != tag {
            return Err(EncodeError::Internal);
        }
        let max_body = if tag == TAG_ROWS {
            rows_len
        } else {
            u64::try_from(CONTROL_WINDOW).map_err(|_| EncodeError::Internal)?
        };
        if u64::from(body_len) > max_body {
            return Err(EncodeError::Internal);
        }
        let body_len = usize::try_from(body_len).map_err(|_| EncodeError::Internal)?;
        let total = PREFIX_BYTES
            .checked_add(body_len)
            .ok_or(EncodeError::Internal)?;
        self.buf.clear();
        self.buf
            .try_reserve(total)
            .map_err(|_| EncodeError::Internal)?;
        self.buf.extend_from_slice(&head);
        self.buf.resize(total, 0);
        let body = self
            .buf
            .get_mut(PREFIX_BYTES..)
            .ok_or(EncodeError::Internal)?;
        read_exact(&mut self.read, self.offset, body)?;
        self.offset = advance(self.offset, body_len)?;
        let (frame, rest) = Frame::read_expected(&self.buf, tag, rows_len)?;
        if rest.is_empty() {
            Ok(frame)
        } else {
            Err(EncodeError::Internal)
        }
    }

    /// The end of the stream: the `read` import must give no byte past the `End` frame. A longer stream is not the one
    /// the verifier passed.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when a byte follows the `End` frame, or the import refuses the probe.
    pub(crate) fn expect_end(&mut self) -> Result<(), EncodeError> {
        let mut probe = [0_u8; 1];
        match read_at(&mut self.read, self.offset, &mut probe)? {
            0 => Ok(()),
            _ => Err(EncodeError::Internal),
        }
    }
}

/// The offset past `count` bytes from `offset`, or an encoder fault when it would overflow `u64`.
fn advance(offset: u64, count: usize) -> Result<u64, EncodeError> {
    let count = u64::try_from(count).map_err(|_| EncodeError::Internal)?;
    offset.checked_add(count).ok_or(EncodeError::Internal)
}
