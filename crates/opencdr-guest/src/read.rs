//! The positional read (design §4.2) for guests: the loop is `opencdr-core`'s, mapped to this SDK's
//! error.

use opencdr_core::ReadError;

use crate::error::GuestError;

/// Fills `buf` with the input from `offset`, calling `source` (the `read` import with its buffer)
/// until the buffer is full or the input ends. A short count is normal; a count of `0` is the end of
/// the input. Returns the number of bytes filled, which is less than `buf.len()` only at the end.
///
/// # Errors
///
/// [`GuestError::Refused`] at the first count the call cannot have (a `-1` refusal included), and
/// for an offset that would overflow `u64`. The loop does not continue after it.
pub fn read_at(
    source: impl FnMut(u64, &mut [u8]) -> i64,
    offset: u64,
    buf: &mut [u8],
) -> Result<usize, GuestError> {
    opencdr_core::read_at(source, offset, buf).map_err(|ReadError::Refused| GuestError::Refused)
}
