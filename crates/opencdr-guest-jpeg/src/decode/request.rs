//! The decoder's arguments, parsed into typed values (ADR-0001 decision 3). The host builds them, so anything the host could
//! not have built is the guest contract broken: a status `6`, never a guess.
//!
//! This file is a copy of the PNG decoder's (`opencdr-guest-png`, `decode/request.rs`). Sharing it is tracked by #340, a
//! shared decoder-support crate; until that lands the two copies must change together.

use opencdr_ir::DecoderOptions;

use super::error::DecodeError;

/// One decode request: the input's length, the box and pixel caps of the attempt, and the options word the verifier and
/// the decoder share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    /// The input's length in bytes. The decoder never asks the host for bytes past it.
    pub input_len: u64,
    /// The largest page width the attempt's box allows.
    pub max_width: u32,
    /// The largest page height the attempt's box allows.
    pub max_height: u32,
    /// The largest page area the attempt allows.
    pub max_pixels: u64,
    /// The decoder's options: the verifier's flags, the colour space, the oversize and background modes, the background
    /// colour and the field mask.
    pub options: DecoderOptions,
}

impl Request {
    /// Parses the six arguments of `opencdr_decode`.
    ///
    /// # Errors
    ///
    /// [`DecodeError::Internal`] for a negative length, box or pixel cap, or an options word that
    /// [`DecoderOptions::from_wire`] refuses (an unknown bit, a reserved colour, a mismatched field mask).
    pub fn from_args(
        input_len: i64,
        max_width: i32,
        max_height: i32,
        max_pixels: i64,
        options: i64,
        meta_fields: i32,
    ) -> Result<Self, DecodeError> {
        // The options word is a bit pattern: the background colour fills bits 40 to 63, so its top bit makes the `i64`
        // negative. The host passes the same bits, so they are read as they are, never as a sign.
        let options = u64::from_le_bytes(options.to_le_bytes());
        let (Ok(input_len), Ok(max_width), Ok(max_height), Ok(max_pixels)) = (
            u64::try_from(input_len),
            u32::try_from(max_width),
            u32::try_from(max_height),
            u64::try_from(max_pixels),
        ) else {
            return Err(DecodeError::Internal);
        };
        let options =
            DecoderOptions::from_wire(options, meta_fields).map_err(|_| DecodeError::Internal)?;
        Ok(Self {
            input_len,
            max_width,
            max_height,
            max_pixels,
            options,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{DecodeError, Request};

    #[test]
    fn img_6_a_malformed_argument_is_refused_as_internal_before_any_read() {
        // Each refused argument is checked by its own branch: a negative length, a negative cap, a negative field mask, and
        // an options word with a reserved byte bit (bit 34), which is refused before its flags are read.
        assert_eq!(
            Request::from_args(-1, 1, 1, 1, 0, 0),
            Err(DecodeError::Internal)
        );
        assert_eq!(
            Request::from_args(1, -1, 1, 1, 0, 0),
            Err(DecodeError::Internal)
        );
        assert_eq!(
            Request::from_args(1, 1, -1, 1, 0, 0),
            Err(DecodeError::Internal)
        );
        assert_eq!(
            Request::from_args(1, 1, 1, -1, 0, 0),
            Err(DecodeError::Internal)
        );
        assert_eq!(
            Request::from_args(1, 1, 1, 1, 1 << 34, 0),
            Err(DecodeError::Internal)
        );
        assert_eq!(
            Request::from_args(1, 1, 1, 1, 0, -1),
            Err(DecodeError::Internal)
        );
    }
}
