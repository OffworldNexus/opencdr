//! RES-3 on the real TIFF encoder module (ADR-0003 decision 5, the output cap; decision 3, the encoder's memory): the two
//! limits an encoder run can hit are classified as the attempt classifies them. A page past the output cap ends
//! `output-bytes-exceeded`, naming `max_output_bytes` and the applied limit, through the real write import; the same page
//! under a tight memory cap ends `memory-exceeded` (the limiter's own record), never an unclassified trap or
//! `internal-error`. Both run through `Host::encode_ir`, with the allowed path beside each hostile one.
//!
//! The applied limit of a TIFF target is `min(max_output_bytes, CLASSIC_TIFF_CEILING)`. A test cannot reach the ceiling
//! itself (a page over 4 GiB is not a test), so the value above the ceiling is covered by the unit test of
//! `Budgets::for_output`; this file checks the value below it through the write import.

mod common;

use common::TestResult;
use common::encoder_limits;
use common::tiff::{noise_document, tiff_host};
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::{Code, Format, LimitValue};
use opencdr_testkit::ir_gen;

/// A 1000 x 500 RGB8 noise page: about 1.5 MB of output and about 6 MB of encoder memory, so both limits below bite.
fn page_stream() -> Result<Vec<u8>, String> {
    ir_gen::stream(&noise_document(Layout::Rgb8, 1000, 500, 1, 41)?)
}

#[test]
fn res_3_a_tiff_output_past_its_cap_is_output_bytes_exceeded_at_the_applied_limit() -> TestResult {
    let host = tiff_host()?;
    let stream = page_stream()?;
    let options = EncoderOptions::new(false, false);
    host.encode_ir(
        Format::Tiff,
        options,
        &stream,
        &encoder_limits(64 << 20, 256 << 20),
    )
    .map_err(|rejected| format!("the allowed path was refused: {rejected:?}"))?;
    match host.encode_ir(
        Format::Tiff,
        options,
        &stream,
        &encoder_limits(1000, 256 << 20),
    ) {
        Err(rejected)
            if rejected.code() == Code::OutputBytesExceeded
                && rejected.key() == Some("max_output_bytes")
                && rejected.limit() == Some(LimitValue::Bytes(1000)) =>
        {
            Ok(())
        }
        other => Err(format!(
            "a TIFF page past max_output_bytes 1000 was not output-bytes-exceeded at 1000: {other:?}"
        )),
    }
}

#[test]
fn res_3_a_tiff_page_past_its_memory_cap_is_memory_exceeded_not_a_trap() -> TestResult {
    let host = tiff_host()?;
    let stream = page_stream()?;
    let options = EncoderOptions::new(false, false);
    host.encode_ir(
        Format::Tiff,
        options,
        &stream,
        &encoder_limits(64 << 20, 256 << 20),
    )
    .map_err(|rejected| format!("the allowed path was refused: {rejected:?}"))?;
    // One MiB is enough for the module's own memory (its instance and a one-pixel page reach about 640 KiB) and not for
    // the page's held strips, so the growth is refused by the limiter.
    match host.encode_ir(
        Format::Tiff,
        options,
        &stream,
        &encoder_limits(64 << 20, 1 << 20),
    ) {
        Err(rejected)
            if rejected.code() == Code::MemoryExceeded && rejected.key() == Some("max_memory") =>
        {
            Ok(())
        }
        other => Err(format!(
            "a TIFF page past max_memory 1 MiB was not memory-exceeded: {other:?}"
        )),
    }
}
