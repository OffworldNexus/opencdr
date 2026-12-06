//! The encoder's two refusals, and how each becomes an encoder status (design §4.2).

use opencdr_core::ReadError;
use opencdr_core::status::encoder;
use opencdr_ir::IrError;
use opencdr_zlib::ZlibError;

/// Why an encode stopped. Carries no input bytes: a status is all the host learns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    /// The output cannot hold what the verified IR asks for: a colour space PNG has no description for yet,
    /// or metadata the writer cannot generate (encoder status `1`).
    OutputNotAvailable,
    /// A fault in the encoder, or a stream that the verifier should have refused (encoder status `6`).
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

    /// Maps a zlib writer's error: its sink's refusal is the encoder's own, a compressor fault is internal.
    #[must_use]
    pub fn from_zlib(error: ZlibError<Self>) -> Self {
        match error {
            ZlibError::Sink(refusal) => refusal,
            ZlibError::Internal => Self::Internal,
        }
    }
}

impl From<IrError> for EncodeError {
    /// A frame the verifier accepted that the canonical reader refuses: the stream is not what the verifier
    /// passed, so it is internal.
    fn from(_: IrError) -> Self {
        Self::Internal
    }
}

impl From<ReadError> for EncodeError {
    fn from(_: ReadError) -> Self {
        Self::Internal
    }
}
