//! The raw imports of the `opencdr` module (ADR-0001 decision 2): `read(offset, ptr, len)` and
//! `write(ptr, len)`, every argument a `u64` carried as `i64`. This is the SDK's only `unsafe` code.

#![allow(unsafe_code)]

use opencdr_core::guest_address;

#[link(wasm_import_module = "opencdr")]
unsafe extern "C" {
    #[link_name = "read"]
    fn raw_read(offset: i64, ptr: i64, len: i64) -> i64;
    #[link_name = "write"]
    fn raw_write(ptr: i64, len: i64) -> i64;
}

/// The `read` import: fills `buf` with the input from `offset`. Returns the count, `0` at the end of
/// the input, or `-1` when the host refused (also when an argument cannot be represented).
pub fn read(offset: u64, buf: &mut [u8]) -> i64 {
    let (Ok(offset), Some(ptr), Ok(len)) = (
        i64::try_from(offset),
        guest_address(buf.as_mut_ptr()),
        i64::try_from(buf.len()),
    ) else {
        return -1;
    };
    // SAFETY: `buf` is an exclusively borrowed slice of this module's linear memory, `len` bytes
    // long, and it is not used again until the call returns. The host checks `ptr + len` against the
    // current memory size, writes at most `len` bytes into it and returns their count, or `-1`. It
    // keeps no reference to the buffer after the call.
    unsafe { raw_read(offset, ptr, len) }
}

/// The `write` import: sends `bytes` to the host. Returns the count the host took, `bytes.len()`
/// on success, or `-1` when the host refused.
pub fn write(bytes: &[u8]) -> i64 {
    let (Some(ptr), Ok(len)) = (guest_address(bytes.as_ptr()), i64::try_from(bytes.len())) else {
        return -1;
    };
    // SAFETY: `bytes` is a shared slice of this module's linear memory, `len` bytes long, alive for
    // the whole call. The host checks `ptr + len` against the current memory size and reads at most
    // `len` bytes from it. It keeps no reference to the buffer after the call.
    unsafe { raw_write(ptr, len) }
}
