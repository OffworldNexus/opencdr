//! The input, read by position through the `read` import (design §4.3). It is the only place the decoder calls
//! the host for bytes: every read is bounded by the input's length, so the host is never asked past the end, and a
//! refused call sets a flag the caller owns, so a later decoder error is classified as the host's, not the file's.

use core::cell::Cell;
use std::io;

use opencdr_core::read_at;

use super::error::DecodeError;

/// The input as a positional reader over the `read` import, bounded by the input's length.
pub struct Input<'flag, R> {
    read: R,
    len: u64,
    refused: &'flag Cell<bool>,
}

impl<'flag, R: FnMut(u64, &mut [u8]) -> i64> Input<'flag, R> {
    /// An input of `len` bytes read through `read`. `refused` is set when the host refuses a call.
    pub const fn new(read: R, len: u64, refused: &'flag Cell<bool>) -> Self {
        Self { read, len, refused }
    }

    /// The input's length in bytes.
    #[must_use]
    pub const fn len(&self) -> u64 {
        self.len
    }

    /// Fills `buf` from `offset`, stopping at the input's end. Returns the bytes filled, less than `buf` only at the
    /// end of the input.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] when the host refused a call or answered with a count it cannot have.
    pub fn fill(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, DecodeError> {
        let available = self.len.saturating_sub(offset);
        let wanted = usize::try_from(available).map_or(buf.len(), |n| n.min(buf.len()));
        let Some(window) = buf.get_mut(..wanted) else {
            return Ok(0);
        };
        if window.is_empty() {
            return Ok(0);
        }
        match read_at(&mut self.read, offset, window) {
            Ok(count) => Ok(count),
            Err(error) => {
                self.refused.set(true);
                Err(error.into())
            }
        }
    }

    /// Fills `buf` completely from `offset`.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Malformed`] when the input ends first, and [`DecodeError::Internal`] for a refused read.
    pub fn fill_exact(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), DecodeError> {
        if self.fill(offset, buf)? == buf.len() {
            Ok(())
        } else {
            Err(DecodeError::Malformed)
        }
    }
}

/// The input from a position, as the `std::io::Read` the PNG reader consumes. A refused host call is an I/O error;
/// the caller tells it apart from a malformed file through the refusal flag.
pub struct Cursor<'input, 'flag, R> {
    input: &'input mut Input<'flag, R>,
    position: u64,
}

impl<'input, 'flag, R> Cursor<'input, 'flag, R> {
    /// A cursor at the start of `input`.
    pub const fn new(input: &'input mut Input<'flag, R>) -> Self {
        Self { input, position: 0 }
    }
}

impl<R: FnMut(u64, &mut [u8]) -> i64> io::Read for Cursor<'_, '_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = self
            .input
            .fill(self.position, buf)
            .map_err(|_| io::Error::other("the host refused a read"))?;
        self.position = self
            .position
            .saturating_add(u64::try_from(count).unwrap_or(0));
        Ok(count)
    }
}

impl<R: FnMut(u64, &mut [u8]) -> i64> io::Seek for Cursor<'_, '_, R> {
    /// Moves the position. A seek past the input's end is allowed, as in `std`: the next read then returns `0`.
    fn seek(&mut self, from: io::SeekFrom) -> io::Result<u64> {
        let target = match from {
            io::SeekFrom::Start(offset) => Some(offset),
            io::SeekFrom::Current(delta) => offset_by(self.position, delta),
            io::SeekFrom::End(delta) => offset_by(self.input.len(), delta),
        };
        let target = target.ok_or_else(|| io::Error::other("the seek leaves the input"))?;
        self.position = target;
        Ok(target)
    }
}

/// `base` moved by a signed `delta`, or `None` when the result leaves `u64`.
fn offset_by(base: u64, delta: i64) -> Option<u64> {
    match u64::try_from(delta) {
        Ok(forward) => base.checked_add(forward),
        Err(_) => base.checked_sub(delta.unsigned_abs()),
    }
}
