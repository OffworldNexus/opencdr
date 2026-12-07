//! The verified IR stream, read through the `read` import. Offsets only move forward between frames, so a host can never make
//! the encoder rewind to an earlier frame.
//!
//! A `Rows` frame is not buffered. Its prefix is read at the frame's start, which accepts the frame; its body is then read one
//! row at a time by absolute offset, while the host's window still holds that frame. So the encoder's memory follows one
//! row of the picture, never a band of the IR. Control frames (`Begin`, `ImageHeader`, `Meta`, `FrameStart`, `End`) are read
//! whole into a buffer of one control window.

use opencdr_core::read_exact;
use opencdr_ir::{
    CONTROL_WINDOW, Frame, ImageHeader, PREFIX_BYTES, TAG_HEADER, TAG_ROWS, split_prefix,
};

use crate::error::EncodeError;

/// Reads the verified stream: control frames whole, `Rows` bodies row by row.
pub struct BandSource<R> {
    read: R,
    offset: u64,
    buf: Vec<u8>,
    body: u64,
}

impl<R: FnMut(u64, &mut [u8]) -> i64> BandSource<R> {
    /// A source over the `read` import, positioned at the start of the stream.
    pub const fn new(read: R) -> Self {
        Self {
            read,
            offset: 0,
            buf: Vec::new(),
            body: 0,
        }
    }

    /// Reserves the control buffer: one prefix and one control window. The reservation is fallible, so a failed allocation
    /// is `internal-error`.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when the memory cannot be reserved.
    pub fn reserve(&mut self) -> Result<(), EncodeError> {
        let wanted = PREFIX_BYTES
            .checked_add(CONTROL_WINDOW)
            .ok_or(EncodeError::Internal)?;
        self.buf
            .try_reserve_exact(wanted)
            .map_err(|_| EncodeError::Internal)
    }

    /// Reads the next control frame, which must carry `tag`, and returns it. Its body is at most one control window.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a stream that ends early, a tag other than `tag`, or a body longer than a control
    /// frame may be. The verifier never passes such a stream, so each is an encoder fault.
    pub fn control(&mut self, tag: u32) -> Result<Frame<'_>, EncodeError> {
        let mut head = [0_u8; PREFIX_BYTES];
        read_exact(&mut self.read, self.offset, &mut head)?;
        self.offset = advance(self.offset, PREFIX_BYTES)?;
        let (found_tag, body_len) = split_prefix(&head).ok_or(EncodeError::Internal)?;
        if found_tag != tag {
            return Err(EncodeError::Internal);
        }
        let max_body = u32::try_from(CONTROL_WINDOW).map_err(|_| EncodeError::Internal)?;
        if body_len > max_body {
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
        let (frame, rest) = Frame::read_expected(&self.buf, tag, 0)?;
        if rest.is_empty() {
            Ok(frame)
        } else {
            Err(EncodeError::Internal)
        }
    }

    /// Reads the next control frame as the page's header. `control` already checked the tag, so the only other outcome is
    /// the frame's own type, which the canonical reader gives for the tag.
    ///
    /// # Errors
    ///
    /// The errors of [`BandSource::control`].
    pub fn header(&mut self) -> Result<ImageHeader, EncodeError> {
        match self.control(TAG_HEADER)? {
            Frame::Header(header) => Ok(header),
            _ => Err(EncodeError::Internal),
        }
    }

    /// Accepts the next `Rows` frame, whose body must be `rows_len` bytes: the length the page's geometry derives. Only its
    /// prefix is read here; its rows are then read by [`BandSource::row`] while the frame is the current one.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] for a stream that ends early, a tag other than `Rows`, or a body of any other length.
    pub fn rows(&mut self, rows_len: u64) -> Result<(), EncodeError> {
        let mut head = [0_u8; PREFIX_BYTES];
        read_exact(&mut self.read, self.offset, &mut head)?;
        let (found_tag, body_len) = split_prefix(&head).ok_or(EncodeError::Internal)?;
        if found_tag != TAG_ROWS || u64::from(body_len) != rows_len {
            return Err(EncodeError::Internal);
        }
        self.body = advance(self.offset, PREFIX_BYTES)?;
        self.offset = self
            .body
            .checked_add(rows_len)
            .ok_or(EncodeError::Internal)?;
        Ok(())
    }

    /// Reads `out.len()` bytes of the current `Rows` body from byte `within` of that body.
    ///
    /// # Errors
    ///
    /// [`EncodeError::Internal`] when the host does not return the whole run.
    pub fn row(&mut self, within: u64, out: &mut [u8]) -> Result<(), EncodeError> {
        let at = self.body.checked_add(within).ok_or(EncodeError::Internal)?;
        read_exact(&mut self.read, at, out)?;
        Ok(())
    }
}

/// The offset past `count` bytes from `offset`, or an encoder fault when it would overflow `u64`.
fn advance(offset: u64, count: usize) -> Result<u64, EncodeError> {
    let count = u64::try_from(count).map_err(|_| EncodeError::Internal)?;
    offset.checked_add(count).ok_or(EncodeError::Internal)
}
