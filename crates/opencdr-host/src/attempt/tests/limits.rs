//! RES-3 on one attempt (ADR-0003 decisions 6 and 11): each limit of the attempt is a clean stop that names the key
//! that changes it, and a stop leaves nothing behind. The alternatives loop checks the host serves the next file;
//! these check the attempt itself.

use std::time::Duration;

use opencdr_policy::{Code, Format};

use super::{attempt, disarmed, limits, png_route, rejected, run};
use crate::testkit::{
    decoder_module, decoder_writing, echo_encoder, golden_frames, host, TestResult,
};
use crate::vm;

#[test]
fn res_3_an_endless_decoder_is_fuel_exceeded_naming_max_fuel() -> TestResult {
    let host = host(
        &[(
            Format::Png,
            decoder_module(&[], "(loop $spin (br $spin)) (i32.const 0)"),
        )],
        &[(Format::Png, echo_encoder())],
    )?;
    let mut small = limits();
    small.max_fuel = Some(1_000_000);
    let got = rejected(run(&host, png_route(), &attempt(&[])?, &small).0)?;
    if got.code() != Code::FuelExceeded || got.key() != Some("max_fuel") {
        return Err(format!(
            "an endless decoder was {:?}, not fuel-exceeded",
            got.code()
        ));
    }
    Ok(())
}

#[test]
fn res_3_a_decoder_past_its_deadline_is_time_exceeded_naming_max_time() -> TestResult {
    let host = host(
        &[(
            Format::Png,
            decoder_module(&[], "(loop $spin (br $spin)) (i32.const 0)"),
        )],
        &[(Format::Png, echo_encoder())],
    )?;
    let mut slow = limits();
    slow.max_fuel = Some(1 << 50);
    slow.max_time = Some(Duration::from_millis(200));
    let got = rejected(run(&host, png_route(), &attempt(&[])?, &slow).0)?;
    if got.code() != Code::TimeExceeded || got.key() != Some("max_time") {
        return Err(format!(
            "a spinning decoder was {:?}, not time-exceeded",
            got.code()
        ));
    }
    Ok(())
}

/// The deadline is armed before the verifier VM starts: a budget of zero has passed by then, whatever the load, so the
/// verifier's setup cannot be what reports it as an internal error (#313).
#[test]
fn res_3_a_deadline_already_past_when_the_verifier_starts_is_time_exceeded_naming_max_time(
) -> TestResult {
    let host = host(
        &[(Format::Png, decoder_writing(&[], 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let mut expired = limits();
    expired.max_time = Some(Duration::ZERO);
    let (outcome, _) = run(&host, png_route(), &attempt(&[])?, &expired);
    let got = rejected(outcome)?;
    if got.code() != Code::TimeExceeded || got.key() != Some("max_time") {
        return Err(format!(
            "a deadline past before the verifier started was {:?}, not time-exceeded",
            got.code()
        ));
    }
    Ok(())
}

#[test]
fn res_3_a_decoder_that_grows_past_its_memory_is_memory_exceeded_naming_max_memory() -> TestResult {
    let host = host(
        &[(
            Format::Png,
            decoder_module(&[], "(drop (memory.grow (i32.const 100))) (i32.const 0)"),
        )],
        &[(Format::Png, echo_encoder())],
    )?;
    let mut capped = limits();
    // The decoder declares one MiB of memory; a cap of 1.5 MiB allows a little growth, which this one refuses.
    let module_memory = u64::try_from(vm::SMALL_MODULE_MEMORY_BYTES).unwrap_or(u64::MAX);
    capped.max_memory = Some(module_memory + (1 << 19));
    let got = rejected(run(&host, png_route(), &attempt(&[])?, &capped).0)?;
    if got.code() != Code::MemoryExceeded || got.key() != Some("max_memory") {
        return Err(format!(
            "a growing decoder was {:?}, not memory-exceeded",
            got.code()
        ));
    }
    Ok(())
}

#[test]
fn res_3_output_past_its_cap_is_output_bytes_exceeded_naming_max_output_bytes() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let mut tight = limits();
    tight.max_output_bytes = Some(40);
    let got = rejected(run(&host, png_route(), &attempt(&[])?, &tight).0)?;
    if got.code() != Code::OutputBytesExceeded || got.key() != Some("max_output_bytes") {
        return Err(format!(
            "expected output-bytes-exceeded, got {:?}",
            got.code()
        ));
    }
    Ok(())
}

#[test]
fn res_3_a_limit_that_fits_lets_the_same_attempt_disarm() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    disarmed(run(&host, png_route(), &attempt(&[])?, &limits()).0).map(|_| ())
}
