//! The wasm entry of the PNG encoder guest: the `opencdr_encode` export (design §4.2). This module and the
//! `opencdr-guest` SDK's FFI are the only places with `unsafe` code. The one `unsafe` item here is the export
//! attribute `#[unsafe(no_mangle)]`, which the edition requires for a symbol the host looks up by name; there is
//! no other `unsafe` code. The host imports are the SDK's `read` and `write`, wrapped there.

#![allow(unsafe_code)]

use opencdr_ir::EncoderOptions;

use crate::encode::encode;

/// Encodes the verified IR stream the host serves through `read` into one PNG or APNG written through `write`.
/// Returns the encoder status: `0` done, `1` output-not-available, `6` internal-error. `quality` is ignored for
/// PNG (lossless). A negative or reserved options word is `6`: the host builds the word, so it never is one.
#[unsafe(no_mangle)]
pub extern "C" fn opencdr_encode(_quality: i32, options: i64) -> i32 {
    let Ok(bits) = u64::try_from(options) else {
        return opencdr_core::status::encoder::INTERNAL_ERROR;
    };
    let Ok(options) = EncoderOptions::from_u64(bits) else {
        return opencdr_core::status::encoder::INTERNAL_ERROR;
    };
    match encode(options, opencdr_guest::host_read, opencdr_guest::host_write) {
        Ok(()) => opencdr_core::status::encoder::DONE,
        Err(error) => error.status(),
    }
}
