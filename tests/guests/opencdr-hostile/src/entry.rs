//! The wasm entry of the hostile decoder: the `opencdr_decode` export, the scenario byte read through the `read` import,
//! and the two raw calls of the scenarios that need a pointer no honest decoder has. This module and the SDK's FFI are
//! the only places with `unsafe` code: the raw imports are declared here because a pointer outside the memory cannot be
//! expressed through the SDK's slice interface.

#![allow(unsafe_code)]

use opencdr_ir::DecoderOptions;

use crate::SCENARIO_AT;
use crate::scenario::{Raw, play};

#[link(wasm_import_module = "opencdr")]
unsafe extern "C" {
    #[link_name = "read"]
    fn raw_read(offset: i64, ptr: i64, len: i64) -> i64;
    #[link_name = "write"]
    fn raw_write(ptr: i64, len: i64) -> i64;
}

/// The decoder export. The scenario is the byte at [`SCENARIO_AT`]; an input too short to hold it is malformed (`1`).
#[unsafe(no_mangle)]
pub extern "C" fn opencdr_decode(
    input_len: i64,
    _max_width: i32,
    _max_height: i32,
    _max_pixels: i64,
    options: i64,
    meta_fields: i32,
) -> i32 {
    let Ok(options) =
        DecoderOptions::from_wire(u64::from_le_bytes(options.to_le_bytes()), meta_fields)
    else {
        return 6;
    };
    if input_len <= i64::try_from(SCENARIO_AT).unwrap_or(i64::MAX) {
        return 1;
    }
    let mut scenario = [0_u8; 1];
    if opencdr_guest::host_read(SCENARIO_AT, &mut scenario) != 1 {
        return 1;
    }
    let [id] = scenario;
    play(id, options, opencdr_guest::host_write, |call| match call {
        // SAFETY: the raw calls pass the arguments the scenario chose verbatim; the host checks every pointer and length
        // against the memory and the input, and refuses a call it cannot serve with `-1`, which is what they test.
        Raw::Read { offset, ptr, len } => unsafe { raw_read(offset, ptr, len) },
        // SAFETY: as above.
        Raw::Write { ptr, len } => unsafe { raw_write(ptr, len) },
    })
}
