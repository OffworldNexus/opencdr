//! The writer's typed refusals and how each becomes an encoder status (ADR-0001 decision 3). None carries input bytes.

use opencdr_core::ReadError;
use opencdr_core::status::encoder;
use opencdr_ir::IrError;

/// Why a writer call stopped. The variants are stable; each maps to one encoder status through [`WriteError::status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteError {
    /// A page the writer cannot describe: a side outside `1..=65_535`, or a layout outside 1 to 4 channels of 8 or 16
    /// bits (status `6`: the verifier admits neither).
    Spec,
    /// Rows that are not whole rows, or rows that do not add up to the page's height (status `6`).
    Rows,
    /// An offset or count above 32 bits, which the ceiling refuses before it can happen (status `6` as a backstop).
    TooLarge,
    /// The page would pass the byte ceiling (status `2`), or its held compressed bytes would pass `hold_max` (also status
    /// `2`). The held-bytes cap is an encoder memory cap, not `max_output_bytes`: ADR-0003 gives the encoder one ceiling
    /// status, so the host reports this refusal with the output limit it applies, which names the wrong limit for it.
    OutputBytesExceeded,
    /// A call the writer's state does not allow, a sink that refused, or an allocation that failed (status `6`).
    Internal,
}

impl WriteError {
    /// The encoder status this refusal returns.
    #[must_use]
    pub const fn status(self) -> i32 {
        match self {
            Self::OutputBytesExceeded => encoder::OUTPUT_BYTES_EXCEEDED,
            Self::Spec | Self::Rows | Self::TooLarge | Self::Internal => encoder::INTERNAL_ERROR,
        }
    }
}

/// Why the IR-fed [`encode`](crate::encode) stopped. Carries no input bytes: a status is all the host learns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// The output cannot hold what the verified IR asks for: Display P3, or metadata that cannot be written (status `1`).
    OutputNotAvailable,
    /// The output would pass its byte ceiling (status `2`).
    OutputBytesExceeded,
    /// A fault in the encoder, or a stream the verifier should have refused (status `6`).
    Internal,
}

impl EncodeError {
    /// The encoder status this refusal returns: `1`, `2` or `6`.
    #[must_use]
    pub const fn status(self) -> i32 {
        match self {
            Self::OutputNotAvailable => encoder::OUTPUT_NOT_AVAILABLE,
            Self::OutputBytesExceeded => encoder::OUTPUT_BYTES_EXCEEDED,
            Self::Internal => encoder::INTERNAL_ERROR,
        }
    }
}

impl From<WriteError> for EncodeError {
    fn from(error: WriteError) -> Self {
        match error {
            WriteError::OutputBytesExceeded => Self::OutputBytesExceeded,
            WriteError::Spec | WriteError::Rows | WriteError::TooLarge | WriteError::Internal => {
                Self::Internal
            }
        }
    }
}

impl From<IrError> for EncodeError {
    /// A frame the verifier accepted that the canonical reader refuses: the stream is not what the verifier passed.
    fn from(_: IrError) -> Self {
        Self::Internal
    }
}

impl From<ReadError> for EncodeError {
    fn from(_: ReadError) -> Self {
        Self::Internal
    }
}
