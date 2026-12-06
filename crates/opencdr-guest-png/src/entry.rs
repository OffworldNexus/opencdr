//! The wasm entries of the PNG guest: `opencdr_encode` (the `encoder` feature) and `opencdr_decode` (the `decoder`
//! feature), design §4.2. This module and the `opencdr-guest` SDK's FFI are the only places with `unsafe` code. The
//! one `unsafe` item here is the export attribute `#[unsafe(no_mangle)]`, which the edition requires for a symbol the
//! host looks up by name; there is no other `unsafe` code. The host imports are the SDK's `read` and `write`.

#![allow(unsafe_code)]

#[cfg(feature = "decoder")]
use crate::decode::{Request, decode};
#[cfg(feature = "encoder")]
use crate::encode::encode;
#[cfg(feature = "decoder")]
use opencdr_core::report::ReportWord;
#[cfg(feature = "encoder")]
use opencdr_ir::EncoderOptions;

/// Encodes the verified IR stream the host serves through `read` into one PNG or APNG written through `write`.
/// Returns the encoder status: `0` done, `1` output-not-available, `6` internal-error. `quality` is ignored for
/// PNG (lossless). A negative or reserved options word is `6`: the host builds the word, so it never is one.
#[cfg(feature = "encoder")]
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

/// Decodes the PNG the host serves through `read` into one verified IR stream written through `write`. Returns the
/// success report word (low byte `0`, or `9` with the background applied, and the colour report and `fitted` in
/// their bits) or the decoder status of the refusal. The six arguments are the input's length, the attempt's box and
/// pixel caps, the options word and the field mask (ADR-0001 decision 3).
#[cfg(feature = "decoder")]
#[unsafe(no_mangle)]
pub extern "C" fn opencdr_decode(
    input_len: i64,
    max_width: i32,
    max_height: i32,
    max_pixels: i64,
    options: i64,
    meta_fields: i32,
) -> i32 {
    let request = match Request::from_args(
        input_len,
        max_width,
        max_height,
        max_pixels,
        options,
        meta_fields,
    ) {
        Ok(request) => request,
        Err(error) => return error.status(),
    };
    match decode(
        &request,
        opencdr_guest::host_read,
        opencdr_guest::host_write,
    ) {
        Ok(report) => ReportWord::encode(report),
        Err(error) => error.status(),
    }
}
