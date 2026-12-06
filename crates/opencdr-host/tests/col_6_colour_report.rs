//! COL-6 and IMG-8 through `Host::disarm` (ADR-0002 decisions 3 and 7, design §4.2): the allowed path end to end, a
//! colour report that contradicts the policy refused as `invalid-ir`, status 12 skipping every later alternative
//! with one decoder run, and the encoder named by its pinned name and version. The permutations of each rule are
//! checked by the policy's tests, not here.

mod common;

use common::{
    TEST_ENCODER_NAME, TEST_ENCODER_VERSION, TestResult, builder, decoder_writing, echo_encoder,
    golden_frames, host, png_head,
};
use opencdr_host::{Disarmed, EncoderInfo, Host};
use opencdr_ir::ColorSpace;
use opencdr_policy::{
    Alternatives, Code, Format, Kind, Policy, PolicyBuilder, Rejected, SourceColour,
};

/// A host whose PNG decoder returns `status`, and the PNG policy `builder` disarms through it.
fn run(status: i32, builder: PolicyBuilder) -> Result<Result<Disarmed, Box<Rejected>>, String> {
    let frames = golden_frames()?;
    let host = host(
        &[(Format::Png, decoder_writing(&frames, status))],
        &[(Format::Png, echo_encoder())],
    )?;
    let policy = policy(builder)?;
    Ok(host.disarm(&png_head(), &policy))
}

fn policy(builder: PolicyBuilder) -> Result<Policy, String> {
    builder
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))
}

#[test]
fn col_6_an_srgb_word_reports_the_source_row_and_the_output_space_from_the_headers() -> TestResult {
    // 0x100: sRGB source (row 1), no mapping, nothing fitted, read from the decoder's success word.
    let done = run(0x100, builder(Kind::Image))?
        .map_err(|rejected| format!("refused: {:?}", rejected.code()))?;
    if done.source_color_space != Some(SourceColour::Srgb)
        || done.source_color_assumed
        || done.color_space != ColorSpace::Srgb
    {
        return Err(format!(
            "sRGB source reported {:?}, assumed {}, output {:?}",
            done.source_color_space, done.source_color_assumed, done.color_space
        ));
    }
    Ok(())
}

#[test]
fn col_6_gamut_mapping_with_equal_rows_is_refused_as_invalid_ir() -> TestResult {
    // sRGB source and sRGB target: the gamut rule must not run, so the word contradicts the policy.
    match run((1 << 8) | (1 << 20), builder(Kind::Image))? {
        Err(rejected) if rejected.code() == Code::InvalidIr => Ok(()),
        Err(rejected) => Err(format!("equal-row gamut mapping was {:?}", rejected.code())),
        Ok(_) => Err("equal-row gamut mapping was disarmed".to_owned()),
    }
}

#[test]
fn col_6_status_12_skips_every_later_alternative_without_a_decoder_run() -> TestResult {
    let frames = golden_frames()?;
    let host: Host = host(
        &[(Format::Png, decoder_writing(&frames, 12))],
        &[(Format::Png, echo_encoder())],
    )?;
    let list = Alternatives::new(vec![
        policy(builder(Kind::Image).name("first"))?,
        policy(builder(Kind::Image).name("second"))?,
    ])
    .map_err(|err| format!("the list does not build: {err:?}"))?;
    let before = host.decoder_instances();
    let rejected = match host.disarm(&png_head(), &list) {
        Err(rejected) => rejected,
        Ok(_) => return Err("a status 12 input was disarmed".to_owned()),
    };
    if rejected.code() != Code::NoAlternativeAccepted {
        return Err(format!("the list ended as {:?}", rejected.code()));
    }
    let codes: Vec<Code> = rejected
        .reasons()
        .iter()
        .map(|reason| reason.code())
        .collect();
    if codes != [Code::UnsupportedColor, Code::UnsupportedColor] {
        return Err(format!("the reasons were {codes:?}"));
    }
    // Only the first alternative's decoder ran; the second was skipped from the fact.
    if host.decoder_instances().checked_sub(before) != Some(1) {
        return Err("the second alternative ran a decoder after status 12".to_owned());
    }
    Ok(())
}

#[test]
fn img_8_the_result_names_the_pinned_encoder_and_its_version() -> TestResult {
    let done = run(0x100, builder(Kind::Image))?
        .map_err(|rejected| format!("refused: {:?}", rejected.code()))?;
    let want = EncoderInfo {
        name: TEST_ENCODER_NAME.to_owned(),
        version: TEST_ENCODER_VERSION.to_owned(),
    };
    if done.encoder != want {
        return Err(format!("the encoder was reported as {:?}", done.encoder));
    }
    Ok(())
}
