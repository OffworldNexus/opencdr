//! The positional read (design §4.2): fills a buffer from one input offset over the `read` import.
//! Pure: the host call is injected, so the same loop serves the guest SDK and the identify guest.

/// Why a positional read stopped before its buffer was full: the host refused, or answered with a
/// count the call cannot have. Carries no input bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    /// A `-1` count, a count above the bytes asked for, a count below `-1`, or an offset that would
    /// overflow `u64`.
    Refused,
}

/// Fills `buf` with the input from `offset`, calling `source` (the `read` import with its buffer)
/// until the buffer is full or the input ends. A short count is normal, so the loop continues from
/// where it stopped; a count of `0` is the end of the input. Each iteration advances by at least one
/// byte, so the loop is bounded by `buf.len()`.
///
/// Returns the number of bytes filled, which is less than `buf.len()` only at the end of the input.
///
/// # Errors
///
/// [`ReadError::Refused`] at the first count the call cannot have; the loop does not continue.
pub fn read_at(
    mut source: impl FnMut(u64, &mut [u8]) -> i64,
    offset: u64,
    buf: &mut [u8],
) -> Result<usize, ReadError> {
    let mut filled = 0_usize;
    while filled < buf.len() {
        let window = buf.get_mut(filled..).ok_or(ReadError::Refused)?;
        let wanted = window.len();
        let position = u64::try_from(filled)
            .ok()
            .and_then(|done| offset.checked_add(done))
            .ok_or(ReadError::Refused)?;
        let count = usize::try_from(source(position, window)).map_err(|_| ReadError::Refused)?;
        if count == 0 {
            break;
        }
        if count > wanted {
            return Err(ReadError::Refused);
        }
        filled = filled.checked_add(count).ok_or(ReadError::Refused)?;
    }
    Ok(filled)
}

/// Fills `buf` completely from `offset`: [`read_at`] followed by a check that nothing was short. An exact
/// read has no end of input to report, so a count short of the buffer is a refusal like any other.
///
/// # Errors
///
/// [`ReadError::Refused`] for any refusal of [`read_at`], and when the input ends before `buf` is full.
pub fn read_exact(
    source: impl FnMut(u64, &mut [u8]) -> i64,
    offset: u64,
    buf: &mut [u8],
) -> Result<(), ReadError> {
    let wanted = buf.len();
    if read_at(source, offset, buf)? == wanted {
        Ok(())
    } else {
        Err(ReadError::Refused)
    }
}

/// A pointer into the guest's linear memory, as the `i64` a guest import takes. On `wasm32`, where
/// `usize` is 32 bits, every address converts; `None` only for an address that does not fit.
#[must_use]
pub fn guest_address(ptr: *const u8) -> Option<i64> {
    Some(i64::from(u32::try_from(ptr as usize).ok()?))
}
