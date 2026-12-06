//! IMG-6 through `Host::disarm`: broken input fails cleanly with a typed code, never a crash, a hang or partial
//! output. Covers a truncated file (a decoder that reports malformed input), a decoder that traps, and a
//! decoder that lies: it reports success without the stream's End, or claims success with nothing written.

mod common;

use common::TestResult;
use common::{builder, echo_encoder, golden_frames, host, png_head, status_decoder};
use opencdr_policy::{Code, Format, Kind, Policy};

fn policy(builder: opencdr_policy::PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

fn expect_code(host: &opencdr_host::Host, input: &[u8], code: Code) -> TestResult {
    let any = policy(builder(Kind::Image))?;
    match host.disarm(input, &any) {
        Err(rejected) if rejected.code() == code => Ok(()),
        other => Err(format!("expected {code:?}, got {other:?}")),
    }
}

#[test]
fn img_6_a_truncated_file_is_malformed_input() -> TestResult {
    let host = host(
        &[(Format::Png, status_decoder(1))],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(&host, &png_head(), Code::MalformedInput)
}

#[test]
fn img_6_a_decoder_that_traps_is_malformed_input() -> TestResult {
    let host = host(
        &[(Format::Png, common::decoder_module(&[], "unreachable"))],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(&host, &png_head(), Code::MalformedInput)
}

#[test]
fn img_6_a_decoder_that_claims_success_without_end_is_invalid_ir() -> TestResult {
    let frames = golden_frames()?;
    let without_end = frames
        .get(..frames.len().saturating_sub(1))
        .ok_or("no frames")?
        .to_vec();
    let host = host(
        &[(Format::Png, common::decoder_writing(&without_end, 9))],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(&host, &png_head(), Code::InvalidIr)
}

#[test]
fn img_6_a_decoder_that_claims_success_with_nothing_written_is_invalid_ir() -> TestResult {
    let host = host(
        &[(Format::Png, status_decoder(0))],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(&host, &png_head(), Code::InvalidIr)
}
