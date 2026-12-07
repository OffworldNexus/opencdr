//! The wasm entries of the JPEG guest: `opencdr_encode` (the `encoder` feature) and `opencdr_decode` (the `decoder`
//! feature). This module and the decoder's FFI carve-out (`decode::ffi`) are the only places with `unsafe` code. The one
//! `unsafe` item here is the export attribute `#[unsafe(no_mangle)]`, which the edition requires for a symbol the host
//! looks up by name; there is no other `unsafe` code. The host imports are the SDK's `read` and `write`.

#![allow(unsafe_code)]

#[cfg(feature = "decoder")]
use crate::decode::{Request, decode};
#[cfg(feature = "encoder")]
use opencdr_core::status::encoder;
#[cfg(feature = "encoder")]
use opencdr_ir::EncoderOptions;
#[cfg(feature = "encoder")]
use opencdr_jpeg_writer::encode;

/// Encodes the verified IR stream the host serves through `read` into one baseline JPEG written through `write`. Returns
/// the encoder status: `0` done, `1` output-not-available, `6` internal-error. `quality` is the JPEG quality, `1` to `100`
/// (outside that range is `6`: the host sends the policy's value, so it never is). A negative or reserved options word is
/// `6`: the host builds the word, so it never is one.
#[cfg(feature = "encoder")]
#[unsafe(no_mangle)]
pub extern "C" fn opencdr_encode(quality: i32, options: i64) -> i32 {
    let Ok(bits) = u64::try_from(options) else {
        return encoder::INTERNAL_ERROR;
    };
    let Ok(options) = EncoderOptions::from_u64(bits) else {
        return encoder::INTERNAL_ERROR;
    };
    match encode(
        options,
        quality,
        opencdr_guest::host_read,
        opencdr_guest::host_write,
    ) {
        Ok(()) => encoder::DONE,
        Err(error) => error.status(),
    }
}

/// Decodes the JPEG the host serves through `read`. The six arguments are the input's length, the attempt's box and pixel
/// caps, the options word and the field mask (ADR-0001 decision 3). Slice 2a returns the decoder's internal-error status
/// for a readable header; slice 2b writes the IR and returns the success report word.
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
    keep_write_import();
    match decode(&request, opencdr_guest::host_read) {
        Ok(()) => opencdr_core::status::decoder::INTERNAL_ERROR,
        Err(error) => error.status(),
    }
}

/// Keeps the `write` import in the module. The decoder ABI names both imports (ADR-0001 decision 2) and the host's load check
/// requires each once, but slice 2a writes no frame, so the linker would drop an unused import. A function pointer the
/// optimiser cannot see through keeps the import; the pointer is never called.
#[cfg(feature = "decoder")]
fn keep_write_import() {
    let write: fn(&[u8]) -> i64 = opencdr_guest::host_write;
    core::hint::black_box(write);
}
