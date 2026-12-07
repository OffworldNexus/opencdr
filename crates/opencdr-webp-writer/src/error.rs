//! The writer's typed refusals and how each becomes an encoder status (ADR-0001 decision 3). None carries input bytes.

use opencdr_core::ReadError;
use opencdr_core::status::encoder;
use opencdr_ir::IrError;

/// Why the IR-fed [`encode`](crate::encode) stopped. Carries no input bytes: a status is all the host learns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// The output cannot hold what the verified IR asks for: Display P3, or metadata that was asked to be written (status
    /// `1`).
    OutputNotAvailable,
    /// A fault in the encoder, a guard that refused the still, a codec that failed, or a stream the verifier should have
    /// refused (status `6`).
    Internal,
}

impl EncodeError {
    /// The encoder status this refusal returns: `1` or `6`.
    #[must_use]
    pub const fn status(self) -> i32 {
        match self {
            Self::OutputNotAvailable => encoder::OUTPUT_NOT_AVAILABLE,
            Self::Internal => encoder::INTERNAL_ERROR,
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
