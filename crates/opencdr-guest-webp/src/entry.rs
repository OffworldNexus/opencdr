//! The wasm entry of the WebP encoder: `opencdr_encode`, the one export the host calls. This file and the guest SDK's FFI are
//! the only places with `unsafe` code. The one `unsafe` item here is the export attribute `#[unsafe(no_mangle)]`, which the
//! edition requires for a symbol the host looks up by name; there is no other `unsafe` code.

#![allow(unsafe_code)]

use opencdr_core::status::encoder;
use opencdr_ir::EncoderOptions;
use opencdr_webp_writer::encode;

/// Encodes the verified IR stream the host serves through `read` into one RIFF WebP written through `write`. Returns the
/// encoder status: `0` done, `1` output-not-available, `6` internal-error. `quality` is the lossy quality, `1..=100`, and is
/// ignored for a lossless request. A negative or reserved options word is `6`: the host builds the word, so it never is one.
#[unsafe(no_mangle)]
pub extern "C" fn opencdr_encode(quality: i32, options: i64) -> i32 {
    let Ok(bits) = u64::try_from(options) else {
        return encoder::INTERNAL_ERROR;
    };
    let Ok(options) = EncoderOptions::from_u64(bits) else {
        return encoder::INTERNAL_ERROR;
    };
    match encode(
        quality,
        options,
        opencdr_guest::host_read,
        opencdr_guest::host_write,
    ) {
        Ok(()) => encoder::DONE,
        Err(error) => error.status(),
    }
}
