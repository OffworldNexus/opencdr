use core::fmt;

use opencdr_ir::IrError;

/// Why a guest call could not complete. It never carries input bytes: a host refusal is
/// [`GuestError::Refused`], and the frame's own encoding error is [`GuestError::Encode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GuestError {
    /// The host refused the call (`-1`), or answered with a count the call cannot have. The guest
    /// returns at once: the outcome is already fixed and later imports trap.
    Refused,
    /// The host accepted fewer bytes than the frame holds. A frame is never split across calls.
    ShortWrite,
    /// The frame cannot be encoded as canonical IR v1.
    Encode(IrError),
}

impl fmt::Display for GuestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused => f.write_str("the host refused the call"),
            Self::ShortWrite => f.write_str("the host accepted fewer bytes than the frame holds"),
            Self::Encode(error) => write!(f, "the frame cannot be encoded: {error}"),
        }
    }
}

impl std::error::Error for GuestError {}
