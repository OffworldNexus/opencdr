//! RES-3 through `Host::disarm`: every limit is a clean stop that names the limit, and the host serves the next
//! file afterwards. One host, one flagged decoder: the document's flag byte chooses the behaviour (normal,
//! endless, or a long bounded loop), so a refused document and the next one run through the same host.

mod common;

use std::time::{Duration, Instant};

use common::TestResult;
use common::{builder, echo_encoder, flagged_decoder, flagged_input, golden_frames, png_head};
use opencdr_host::Host;
use opencdr_policy::{Code, Format, Kind, Policy, PolicyBuilder};

fn host() -> Result<Host, String> {
    let frames = golden_frames()?;
    common::host(
        &[(Format::Png, flagged_decoder(&frames))],
        &[(Format::Png, echo_encoder())],
    )
}

fn policy(builder: PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

/// The refusal of `input` under `policy`, which must exist; its code and key are checked by the caller.
fn refusal(
    host: &Host,
    input: &[u8],
    policy: &Policy,
) -> Result<(Code, Option<&'static str>), String> {
    match host.disarm(input, policy) {
        Err(rejected) => Ok((rejected.code(), rejected.key())),
        Ok(done) => Err(format!(
            "the alternative was disarmed: {} bytes",
            done.output.len()
        )),
    }
}

/// The host still serves a normal document under the default budgets.
fn serves_next(host: &Host) -> TestResult {
    let normal = policy(builder(Kind::Image).name("next"))?;
    host.disarm(&flagged_input(0), &normal)
        .map(|_| ())
        .map_err(|rejected| format!("the host did not serve the next file: {rejected:?}"))
}

#[test]
fn res_3_the_input_cap_stops_before_identification_and_the_host_serves_the_next() -> TestResult {
    let host = host()?;
    let capped = policy(builder(Kind::Image).max_input_bytes(4))?;
    let got = refusal(&host, &png_head(), &capped)?;
    if got != (Code::InputBytesExceeded, Some("max_input_bytes")) {
        return Err(format!("the input cap was {got:?}"));
    }
    serves_next(&host)
}

#[test]
fn res_3_the_fuel_cap_stops_the_decoder_and_the_host_serves_the_next() -> TestResult {
    let host = host()?;
    let small = policy(builder(Kind::Image).max_fuel(100_000))?;
    let got = refusal(&host, &flagged_input(2), &small)?;
    if got != (Code::FuelExceeded, Some("max_fuel")) {
        return Err(format!("the fuel cap was {got:?}"));
    }
    serves_next(&host)
}

#[test]
fn res_3_the_deadline_stops_an_endless_decoder_and_the_host_serves_the_next() -> TestResult {
    let host = host()?;
    let brief = policy(builder(Kind::Image).max_time(Duration::from_millis(100)))?;
    let started = Instant::now();
    let got = refusal(&host, &flagged_input(1), &brief)?;
    if got != (Code::TimeExceeded, Some("max_time")) {
        return Err(format!("the deadline was {got:?}"));
    }
    if started.elapsed() > Duration::from_secs(10) {
        return Err("the deadline did not stop the endless decoder promptly".to_owned());
    }
    serves_next(&host)
}

#[test]
fn res_3_the_memory_cap_stops_the_decoder_and_the_host_serves_the_next() -> TestResult {
    let host = host()?;
    // The decoder declares one MiB of memory; a cap below that cannot hold it.
    let tiny = policy(builder(Kind::Image).max_memory(512 << 10))?;
    let got = refusal(&host, &flagged_input(0), &tiny)?;
    if got.0 != Code::MemoryExceeded || got.1 != Some("max_memory") {
        return Err(format!("the memory cap was {got:?}"));
    }
    serves_next(&host)
}

#[test]
fn res_3_the_ir_cap_stops_the_stream_and_the_host_serves_the_next() -> TestResult {
    let host = host()?;
    let tight = policy(builder(Kind::Image).max_ir_bytes(40))?;
    let got = refusal(&host, &flagged_input(0), &tight)?;
    if got != (Code::IrBytesExceeded, Some("max_ir_bytes")) {
        return Err(format!("the IR cap was {got:?}"));
    }
    serves_next(&host)
}

#[test]
fn res_3_the_output_cap_stops_the_encoder_and_the_host_serves_the_next() -> TestResult {
    let host = host()?;
    let tight = policy(builder(Kind::Image).max_output_bytes(40))?;
    let got = refusal(&host, &flagged_input(0), &tight)?;
    if got != (Code::OutputBytesExceeded, Some("max_output_bytes")) {
        return Err(format!("the output cap was {got:?}"));
    }
    serves_next(&host)
}
