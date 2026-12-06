//! WALL-2 (guests have no powers): the open probes of ADR-0001 that the load check and the checked imports must refuse
//! before any document is read. Each probe is a hand-written decoder with one extra power, loaded through the real host
//! next to the real identify and verifier; the baseline decoder with no extra power loads, so each refusal is the
//! probe's own. The stale-buffer and zero-length probes are the checked import's, covered by
//! `wall_2_the_memory_length_is_read_at_each_call` and `wall_2_a_zero_length_past_the_memory_is_refused` in
//! `opencdr-host`'s import tests, and are named there.

mod common;

use common::TestResult;
use common::png::host_with_decoder;
use opencdr_guest_png::DECODER_PIN;

/// A decoder of the role's exact shape with `extra` added and `memory` declared: the baseline when `extra` is empty.
fn decoder(extra: &str, memory: &str) -> String {
    format!(
        r#"(module
  (import "opencdr" "read" (func $read (param i64 i64 i64) (result i64)))
  (import "opencdr" "write" (func $write (param i64 i64) (result i64)))
  {extra}
  (memory (export "memory") {memory})
  (func (export "opencdr_decode") (param i64 i32 i32 i64 i64 i32) (result i32) (i32.const 0)))"#
    )
}

/// Whether the host loads the decoder `text`, after the module is assembled.
fn loads(text: &str) -> Result<bool, String> {
    let bytes = opencdr_host::testkit::wat(text)?;
    Ok(host_with_decoder(bytes, DECODER_PIN).is_ok())
}

#[test]
fn wall_2_the_baseline_decoder_with_no_extra_power_loads() -> TestResult {
    if !loads(&decoder("", "16 64"))? {
        return Err("the baseline decoder is refused: the probes below prove nothing".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_decoder_importing_wasi_fd_write_is_refused_at_load() -> TestResult {
    let extra = r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#;
    if loads(&decoder(extra, "16 64"))? {
        return Err("a decoder importing WASI is loaded".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_decoder_importing_a_clock_is_refused_at_load() -> TestResult {
    let extra = r#"(import "env" "clock_time_get" (func (param i32 i64 i32) (result i32)))"#;
    if loads(&decoder(extra, "16 64"))? {
        return Err("a decoder importing a clock is loaded".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_decoder_calling_a_verifier_like_import_is_refused_at_load() -> TestResult {
    // The verifier is a separate module with no import of its own: no decoder can call it from inside an import.
    let extra = r#"(import "opencdr" "verify_step" (func (param i64) (result i32)))"#;
    if loads(&decoder(extra, "16 64"))? {
        return Err("a decoder importing a verifier call is loaded".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_decoder_with_shared_memory_is_refused_at_load() -> TestResult {
    if loads(&decoder("", "1 1 shared"))? {
        return Err("a decoder with a shared memory is loaded".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_decoder_with_a_memory64_is_refused_at_load() -> TestResult {
    if loads(&decoder("", "i64 1"))? {
        return Err("a decoder with a 64-bit memory is loaded".to_owned());
    }
    Ok(())
}
