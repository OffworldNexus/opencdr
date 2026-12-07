//! RES-3 on the real WebP encoder module (#30, slice 1): the two limits an encoder run can hit are classified as the attempt
//! classifies them. A still past the output cap ends `output-bytes-exceeded`, naming `max_output_bytes` and the applied limit,
//! through the real write import; the same still under a tight memory cap ends `memory-exceeded` (the limiter's own record),
//! never an unclassified trap or `internal-error`. Each hostile run sits beside its allowed control.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the test sizes its own pictures and checks nothing it does not build"
)]

mod common;

use common::webp::{QUALITY, noise, still, webp_host};
use common::{TestResult, encoder_limits};
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::{Code, Format, LimitValue};
use opencdr_testkit::ir_gen;

#[test]
fn res_3_a_webp_output_past_its_cap_is_output_bytes_exceeded_at_the_applied_limit() -> TestResult {
    let host = webp_host()?;
    let samples = noise(Layout::Rgb8, 1000, 500, 71)?;
    let stream = ir_gen::stream(&still(Layout::Rgb8, 1000, 500, samples))?;
    let options = EncoderOptions::new(false, false);
    let allowed = host
        .encode_ir_at(
            Format::Webp,
            QUALITY,
            options,
            &stream,
            &encoder_limits(64 << 20, 256 << 20),
        )
        .map_err(|rejected| format!("the allowed path was refused: {:?}", rejected.code()))?;
    // The cap is half the output the allowed run wrote, so the same still is past it by construction.
    let cap = u64::try_from(allowed.bytes.len()).map_err(|error| error.to_string())? / 2;
    match host.encode_ir_at(
        Format::Webp,
        QUALITY,
        options,
        &stream,
        &encoder_limits(cap, 256 << 20),
    ) {
        Err(rejected)
            if rejected.code() == Code::OutputBytesExceeded
                && rejected.key() == Some("max_output_bytes")
                && rejected.limit() == Some(LimitValue::Bytes(cap)) =>
        {
            Ok(())
        }
        other => Err(format!(
            "a WebP still past max_output_bytes {cap} was not output-bytes-exceeded at {cap}: {other:?}"
        )),
    }
}

#[test]
fn res_3_a_webp_page_past_its_memory_cap_is_memory_exceeded_not_a_trap() -> TestResult {
    let host = webp_host()?;
    let options = EncoderOptions::new(false, false);
    let big = ir_gen::stream(&still(
        Layout::Rgb8,
        1024,
        1024,
        noise(Layout::Rgb8, 1024, 1024, 81)?,
    ))?;
    let small = ir_gen::stream(&still(
        Layout::Rgb8,
        16,
        16,
        noise(Layout::Rgb8, 16, 16, 82)?,
    ))?;
    // The control: the same cap admits a 16 x 16 still, so the cap is not refusing every run.
    host.encode_ir_at(
        Format::Webp,
        QUALITY,
        options,
        &small,
        &encoder_limits(64 << 20, 4 << 20),
    )
    .map_err(|rejected| format!("the small control was refused: {:?}", rejected.code()))?;
    // The allowed path of the big still, under a cap that admits it.
    host.encode_ir_at(
        Format::Webp,
        QUALITY,
        options,
        &big,
        &encoder_limits(64 << 20, 1 << 30),
    )
    .map_err(|rejected| format!("the allowed path was refused: {:?}", rejected.code()))?;
    match host.encode_ir_at(
        Format::Webp,
        QUALITY,
        options,
        &big,
        &encoder_limits(64 << 20, 4 << 20),
    ) {
        Err(rejected)
            if rejected.code() == Code::MemoryExceeded && rejected.key() == Some("max_memory") =>
        {
            Ok(())
        }
        other => Err(format!(
            "a WebP page past max_memory 4 MiB was not memory-exceeded: {other:?}"
        )),
    }
}
