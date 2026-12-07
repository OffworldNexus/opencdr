//! The writer's typed refusals and how each becomes an encoder status (ADR-0001 decision 3). None carries input bytes.

use opencdr_core::ReadError;
use opencdr_core::status::encoder;
use opencdr_ir::IrError;

/// Why an encode stopped. Carries no input bytes: a status is all the host learns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// The output cannot hold what the verified IR asks for: Display P3 (its generated profile is not written yet), or
    /// metadata the writer cannot generate (encoder status `1`).
    OutputNotAvailable,
    /// A fault in the encoder, a guard that failed, or a stream the verifier should have refused. A host write the host
    /// refused, such as the output cap, also ends here: the host's own record names the cap first (encoder status `6`).
    Internal,
}

impl EncodeError {
    /// The encoder status this refusal returns: `1` or `6` (ADR-0001 decision 3).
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
