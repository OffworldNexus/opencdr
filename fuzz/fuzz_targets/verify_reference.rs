//! libFuzzer target of the Rust reference verifier (`docs/design/ir-proofs.md` §4 and §8 slice 4).
//!
//! The fuzz bytes name one stream: the parameter word and the frames of a valid document, edited by the bytes (see
//! `opencdr_ir::vectors::check_stream`). The body runs the reference the way the host does, and checks one property: an
//! accepted stream is canonical, which is only a partial T4 (the crate's own `parse` and `serialise` judge it, not an
//! independent reader). A panic in the reference fails the run. The same body runs in
//! `crates/opencdr-ir/tests/fuzz_verify_reference_smoke.rs` over fixed seeds, so a seed that fails here fails there.

#![no_main]

use libfuzzer_sys::fuzz_target;
use opencdr_ir::vectors::check_stream;

fuzz_target!(|data: &[u8]| {
    if let Err(reason) = check_stream(data) {
        panic!("the reference verifier broke a property: {reason}");
    }
});
