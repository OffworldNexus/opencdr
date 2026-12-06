//! The wasm entry of the identify guest: the `opencdr_identify` export and its one import, `read`
//! (ADR-0001 decision 7). This module holds the crate's only `unsafe` code: the import call, the
//! `#[unsafe(no_mangle)]` export and the panic handler a `no_std` module must provide. The read loop
//! and the address conversion are `opencdr-core`'s, so identify depends on no guest SDK.

#![allow(unsafe_code)]

use opencdr_core::{guest_address, read_at};

use crate::rule::{PREFIX_LEN, identify};

#[link(wasm_import_module = "opencdr")]
unsafe extern "C" {
    #[link_name = "read"]
    fn host_read(offset: i64, ptr: i64, len: i64) -> i64;
}

/// Names the input's format and returns its id, or `0` for unknown, empty, short or refused input.
/// `input_len` is the input's length; at most the first [`PREFIX_LEN`] bytes are read.
#[unsafe(no_mangle)]
pub extern "C" fn opencdr_identify(input_len: i64) -> i32 {
    let want = usize::try_from(input_len).unwrap_or(0).min(PREFIX_LEN);
    let mut prefix = [0_u8; PREFIX_LEN];
    let Some(window) = prefix.get_mut(..want) else {
        return 0;
    };
    let Ok(filled) = read_at(import_read, 0, window) else {
        return 0;
    };
    let Some(bytes) = prefix.get(..filled) else {
        return 0;
    };
    identify(bytes).map_or(0, |id| i32::from(id.code()))
}

/// The `read` import, shaped for `opencdr-core`'s loop: the buffer is this module's linear memory.
fn import_read(offset: u64, buf: &mut [u8]) -> i64 {
    let (Ok(offset), Some(ptr), Ok(len)) = (
        i64::try_from(offset),
        guest_address(buf.as_mut_ptr()),
        i64::try_from(buf.len()),
    ) else {
        return -1;
    };
    // SAFETY: `buf` is an exclusively borrowed part of this module's linear memory, `len` bytes
    // long, and it is not touched again until the call returns. The host checks `ptr + len` against
    // the memory size, writes at most `len` bytes into it and returns their count, or `-1` after a
    // refusal. It keeps no reference to the buffer after the call.
    unsafe { host_read(offset, ptr, len) }
}

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn on_panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    core::arch::wasm32::unreachable()
}
