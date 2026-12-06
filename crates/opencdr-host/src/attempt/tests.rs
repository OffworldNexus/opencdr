//! The attempt's acceptance on real wasmtime (ADR-0001 decision 5, design §8): the real verifier and identify modules
//! and the fixtures of `crate::testkit`. These tests drive one attempt directly (`run_attempt`), so they can read the
//! encoder's high-water mark. The RES-3 cases live in `limits`, the guards (panics, late deadlines, frames after End,
//! deep recursion) in `guards`.

mod guards;
mod limits;

use std::sync::Arc;
use std::time::Duration;

use opencdr_ir::{MetaField, MetaValue};
use opencdr_policy::{
    AttemptParams, Channels, Code, Format, Kind, Limits, MetaGroup, MetadataMode, Policy, Rejected,
};

use super::{AttemptOutcome, Done, Plan, Route};
use crate::link::Link;
use crate::testkit::{
    TestResult, decoder_module, decoder_writing, echo_encoder, encoder_module, frames_of,
    golden_frames, host, meta, stream, writes,
};

/// The encoder that reads the first frame, waits for the second, then reads below its window.
const REWIND_BODY: &str =
    "(local.set $n (call $read (i64.const 0) (i64.const 4096) (i64.const 16)))
  (local.set $n (call $read (i64.const 16) (i64.const 4096) (i64.const 16)))
  (local.set $n (call $read (i64.const 0) (i64.const 4096) (i64.const 16)))
  (i32.const 0)";

/// The attempt parameters of a gray 8-bit PNG output, with metadata kept under `groups` when given.
pub(super) fn attempt(groups: &[MetaGroup]) -> Result<AttemptParams, String> {
    let mut builder = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Gray)
        .output_format(Format::Png);
    if !groups.is_empty() {
        builder = builder
            .metadata(MetadataMode::Keep)
            .metadata_groups(groups.iter().copied());
    }
    let policy = builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?;
    policy
        .attempt_params()
        .map_err(|rejected| format!("the attempt is refused: {:?}", rejected.code()))
}

/// Budgets generous enough for every test but the ones that exhaust one of them on purpose.
pub(super) fn limits() -> Limits {
    Limits {
        max_input_bytes: None,
        max_ir_bytes: Some(crate::testkit::BUDGET_BYTES),
        max_output_bytes: Some(crate::testkit::BUDGET_BYTES),
        max_memory: Some(16 << 20),
        max_fuel: Some(1 << 32),
        max_time: Some(Duration::from_secs(20)),
    }
}

pub(super) fn png_route() -> Route {
    Route {
        input: Format::Png,
        output: Format::Png,
        quality: 70,
    }
}

/// Runs one attempt on `host`, returning the outcome and the link (for the encoder's high-water mark).
pub(super) fn run(
    host: &crate::host::Host,
    route: Route,
    params: &AttemptParams,
    limits: &Limits,
) -> (AttemptOutcome, Arc<Link>) {
    let input: Arc<[u8]> = Arc::from(&b"document"[..]);
    let link = Arc::new(Link::new());
    let outcome = host.run_attempt(Plan {
        input: &input,
        route,
        attempt: params,
        limits,
        link: &link,
    });
    (outcome, link)
}

pub(super) fn disarmed(outcome: AttemptOutcome) -> Result<Done, String> {
    match outcome {
        AttemptOutcome::Disarmed(done) => Ok(done),
        AttemptOutcome::Rejected(stopped) => {
            Err(format!("expected Disarmed, got {:?}", stopped.failure))
        }
    }
}

pub(super) fn rejected(outcome: AttemptOutcome) -> Result<Rejected, String> {
    match outcome {
        AttemptOutcome::Rejected(stopped) => Ok(*stopped.failure),
        AttemptOutcome::Disarmed(_) => Err("expected a rejection, got Disarmed".to_owned()),
    }
}

/// The rejection's code, or an error naming what it was.
pub(super) fn expect_code(outcome: AttemptOutcome, code: Code) -> TestResult {
    let got = rejected(outcome)?;
    if got.code() != code {
        return Err(format!("expected {code:?}, got {:?}", got.code()));
    }
    Ok(())
}

#[test]
fn wall_1_a_canonical_stream_is_disarmed_and_echoed_byte_for_byte() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let (outcome, link) = run(&host, png_route(), &attempt(&[])?, &limits());
    let done = disarmed(outcome)?;
    let stream: Vec<u8> = frames.concat();
    if done.bytes != stream || done.report.background_applied {
        return Err("the encoder did not write the verified stream unchanged".to_owned());
    }
    if link.encoder_high_water() != u64::try_from(stream.len()).map_err(|e| e.to_string())? {
        return Err("the encoder did not read the whole stream".to_owned());
    }
    Ok(())
}

#[test]
fn wall_1_status_nine_reports_the_background_as_applied() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 9))],
        &[(Format::Png, echo_encoder())],
    )?;
    let (outcome, _) = run(&host, png_route(), &attempt(&[])?, &limits());
    if !disarmed(outcome)?.report.background_applied {
        return Err("status 9 did not report background_applied".to_owned());
    }
    Ok(())
}

#[test]
fn wall_1_a_frame_out_of_order_stops_the_stream_before_the_encoder_sees_it() -> TestResult {
    let frames = golden_frames()?;
    // Begin is valid; FrameStart before the ImageHeader is not, so the verifier refuses the second frame.
    let (Some(begin), Some(frame_start)) = (frames.first(), frames.get(2)) else {
        return Err("the golden stream has fewer than three frames".to_owned());
    };
    let early = vec![begin.clone(), frame_start.clone()];
    let host = host(
        &[(Format::Png, decoder_writing(&early, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let (outcome, link) = run(&host, png_route(), &attempt(&[])?, &limits());
    expect_code(outcome, Code::InvalidIr)?;
    let begin_len = u64::try_from(begin.len()).map_err(|e| e.to_string())?;
    if link.encoder_high_water() != begin_len {
        return Err(format!(
            "the encoder read {} bytes, not only the accepted Begin ({begin_len})",
            link.encoder_high_water()
        ));
    }
    Ok(())
}

#[test]
fn wall_1_a_metadata_field_outside_the_mask_is_invalid_ir_and_its_twin_is_disarmed() -> TestResult {
    let inside = meta(MetaField::Iso, MetaValue::Count(100))?;
    let outside = meta(MetaField::GpsAltitudeMm, MetaValue::Altitude(10))?;
    let params = attempt(&[MetaGroup::Exposure])?;
    // The decoder is handed the mask it must emit within (the sixth argument): it refuses any other.
    let mask = i32::from(params.verifier().meta_fields().to_wire());
    let decoder = |frames: &[Vec<u8>]| {
        let (data, calls) = writes(frames);
        decoder_module(
            &data,
            &format!(
                "(if (i32.ne (local.get 5) (i32.const {mask})) (then (return (i32.const 6))))
                 {calls} (i32.const 0)"
            ),
        )
    };

    let twin = frames_of(&stream(vec![inside])?)?;
    let host_twin = host(
        &[(Format::Png, decoder(&twin))],
        &[(Format::Png, echo_encoder())],
    )?;
    disarmed(run(&host_twin, png_route(), &params, &limits()).0)?;

    let bad = frames_of(&stream(vec![outside])?)?;
    let host_bad = host(
        &[(Format::Png, decoder(&bad))],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(
        run(&host_bad, png_route(), &params, &limits()).0,
        Code::InvalidIr,
    )
}

#[test]
fn wall_1_a_decoder_that_returns_success_without_end_is_invalid_ir() -> TestResult {
    let frames = golden_frames()?;
    let without_end = frames
        .get(..frames.len().saturating_sub(1))
        .ok_or("no frames")?
        .to_vec();
    let host = host(
        &[(Format::Png, decoder_writing(&without_end, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::InvalidIr,
    )
}

#[test]
fn wall_2_a_pointer_outside_the_decoder_memory_is_malformed_input() -> TestResult {
    let host = host(
        &[(
            Format::Png,
            decoder_module(
                &[],
                "(drop (call $write (i64.const 2147483647) (i64.const 16))) (i32.const 0)",
            ),
        )],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::MalformedInput,
    )
}

#[test]
fn wall_2_a_frame_below_the_prefix_is_refused_and_a_later_write_traps_without_changing_it()
-> TestResult {
    let host = host(
        &[(
            Format::Png,
            decoder_module(
                &[0_u8; 16],
                "(drop (call $write (i64.const 0) (i64.const 4)))
                 (drop (call $write (i64.const 0) (i64.const 16)))
                 (i32.const 0)",
            ),
        )],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::InvalidIr,
    )
}

#[test]
fn wall_2_a_frame_over_the_frame_cap_is_invalid_ir() -> TestResult {
    let host = host(
        &[(
            Format::Png,
            decoder_module(
                &[],
                "(drop (call $write (i64.const 0) (i64.const 524297))) (i32.const 0)",
            ),
        )],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::InvalidIr,
    )
}

#[test]
fn wall_2_the_cumulative_ir_cap_is_ir_bytes_exceeded() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let mut tight = limits();
    tight.max_ir_bytes = Some(40);
    let got = rejected(run(&host, png_route(), &attempt(&[])?, &tight).0)?;
    if got.code() != Code::IrBytesExceeded || got.key() != Some("max_ir_bytes") {
        return Err(format!(
            "expected ir-bytes-exceeded naming max_ir_bytes, got {:?}",
            got.code()
        ));
    }
    Ok(())
}

#[test]
fn wall_2_an_encoder_that_rewinds_its_read_is_internal_error() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, encoder_module(REWIND_BODY))],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::InternalError,
    )
}

#[test]
fn wall_2_an_encoder_that_returns_before_end_is_internal_error() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, encoder_module("(i32.const 0)"))],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::InternalError,
    )
}

#[test]
fn wall_2_an_encoder_that_ends_first_keeps_its_own_status() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, encoder_module("(i32.const 1)"))],
    )?;
    let got = rejected(run(&host, png_route(), &attempt(&[])?, &limits()).0)?;
    if got.code() != Code::OutputNotAvailable || got.key() != Some("output_format") {
        return Err(format!(
            "expected output-not-available, got {:?}",
            got.code()
        ));
    }
    Ok(())
}

#[test]
fn wall_2_every_decoder_status_is_classified_by_the_policy_table() -> TestResult {
    let rows: [(i32, Code); 9] = [
        (1, Code::MalformedInput),
        (2, Code::UnsupportedInput),
        (3, Code::DimensionsExceeded),
        (4, Code::PixelsExceeded),
        (5, Code::AnimationNotAllowed),
        (6, Code::InternalError),
        (7, Code::PagesNotAllowed),
        (8, Code::AlphaNotAllowed),
        (10, Code::OutputNotAvailable),
    ];
    for (status, code) in rows {
        let host = host(
            &[(Format::Png, decoder_writing(&[], status))],
            &[(Format::Png, echo_encoder())],
        )?;
        expect_code(run(&host, png_route(), &attempt(&[])?, &limits()).0, code)
            .map_err(|err| format!("status {status}: {err}"))?;
    }
    Ok(())
}

#[test]
fn wall_2_camera_raw_from_the_tiff_decoder_is_unsupported_format_naming_raw() -> TestResult {
    let host = host(
        &[
            (Format::Png, decoder_writing(&[], 0)),
            (Format::Tiff, decoder_writing(&[], 11)),
        ],
        &[(Format::Png, echo_encoder())],
    )?;
    let route = Route {
        input: Format::Tiff,
        output: Format::Png,
        quality: 70,
    };
    let got = rejected(run(&host, route, &attempt(&[])?, &limits()).0)?;
    if got.code() != Code::UnsupportedFormat || got.input_format() != Some("raw") {
        return Err(format!("status 11 from TIFF was {:?}", got.code()));
    }
    Ok(())
}

#[test]
fn wall_3_nothing_one_document_leaves_reaches_the_next() -> TestResult {
    // The decoder refuses to start if byte 1000 of its memory is not zero, and sets it before it writes.
    let (data, calls) = writes(&golden_frames()?);
    let stash = decoder_module(
        &data,
        &format!(
            "(if (i32.ne (i32.load8_u (i32.const 1000)) (i32.const 0)) (then (return (i32.const 1))))
             (i32.store8 (i32.const 1000) (i32.const 171))
             {calls} (i32.const 0)"
        ),
    );
    let host = host(&[(Format::Png, stash)], &[(Format::Png, echo_encoder())])?;
    let params = attempt(&[])?;
    disarmed(run(&host, png_route(), &params, &limits()).0)?;
    disarmed(run(&host, png_route(), &params, &limits()).0)?;
    Ok(())
}

#[test]
fn wall_4_the_same_document_gives_identical_bytes_on_every_run() -> TestResult {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    let params = attempt(&[])?;
    let mut first: Option<(Vec<u8>, u64)> = None;
    for _ in 0..3 {
        let (outcome, link) = run(&host, png_route(), &params, &limits());
        let output = disarmed(outcome)?.bytes;
        let run_result = (output, link.encoder_high_water());
        match &first {
            None => first = Some(run_result),
            Some(expected) if *expected == run_result => {}
            Some(_) => return Err("two runs of one document disagreed".to_owned()),
        }
    }
    Ok(())
}
