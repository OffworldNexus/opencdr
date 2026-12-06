//! COL-6 and IMG-11 on the colour report of a successful decoder (ADR-0002 decision 3, design §4.2): the report
//! word is decoded and checked against the attempt after the verifier's `End`. Every coherence rule has an
//! allowed path and a hostile path; an unassigned, reserved or negative word is `internal-error`; status 12 is
//! policy-free and skips every later alternative.

use opencdr_core::report::{Mapping, ReportError, ReportWord};
use opencdr_ir::ColorSpace;
use opencdr_policy::{
    AttemptParams, Channels, Code, ColourReport, DecodeOutcome, EarlierFact, Format, Gamut, Kind,
    Oversize, Permits, Policy, Rejected, ReportName, ReportRule, Source, SourceColour, fact_of,
    skip_refusal,
};

type TestResult = Result<(), String>;

const NO_FLAGS: Permits = Permits {
    animation: false,
    pages: false,
};

/// A status word: base in bits 0 to 7, `source` in 8 to 15, `mapping` in 16 to 19, `gamut` in 20 to 23, and the
/// `fitted` bit at 24.
fn word(source: u32, mapping: u32, gamut: u32, fitted: bool, base: u32) -> i32 {
    let fitted_bit = if fitted { 1 << 24 } else { 0 };
    (base | (source << 8) | (mapping << 16) | (gamut << 20) | fitted_bit).cast_signed()
}

/// The attempt parameters of `oversize` and `space`: a gray 8-bit PNG output, or for Display P3 an RGB WebP output,
/// because PNG writes sRGB only until the colour work adds its profile (the policy refuses PNG with Display P3). The
/// coherence rules these tests check do not depend on the output.
fn params(oversize: Oversize, space: ColorSpace) -> Result<AttemptParams, String> {
    let (output, channels) = match space {
        ColorSpace::DisplayP3 => (Format::Webp, Channels::Rgb),
        ColorSpace::Srgb => (Format::Png, Channels::Gray),
    };
    Policy::builder()
        .kind(Kind::Image)
        .channels(channels)
        .output_format(output)
        .oversize(oversize)
        .color_space(space)
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?
        .attempt_params()
        .map_err(|rejected| format!("the attempt is refused: {:?}", rejected.code()))
}

/// The checked report of a word under the attempt's rule, or the error it was refused with.
fn checked(params: &AttemptParams, status: i32) -> Result<ColourReport, String> {
    params.check_report(status, 0).map_err(|rejected| {
        format!(
            "the report of {status:#x} was refused: {:?}",
            rejected.code()
        )
    })
}

/// The code a word is refused with, or an error when it is accepted.
fn refused_with(params: &AttemptParams, status: i32) -> Result<Code, String> {
    match params.check_report(status, 0) {
        Err(rejected) => Ok(rejected.code()),
        Ok(report) => Err(format!(
            "the report of {status:#x} was accepted: {report:?}"
        )),
    }
}

/// The code a word is refused with under a bare rule, or an error when it is accepted.
fn refused_by(rule: ReportRule, status: i32) -> Result<Code, String> {
    match rule.check(status, 0) {
        Err(rejected) => Ok(rejected.code()),
        Ok(report) => Err(format!(
            "the report of {status:#x} was accepted: {report:?}"
        )),
    }
}

fn expect_code(got: Result<Code, String>, want: Code) -> TestResult {
    match got? {
        code if code == want => Ok(()),
        code => Err(format!("expected {want:?}, got {code:?}")),
    }
}

/// The rule accepts `status`, or the error says it refused it.
fn checked_rule(rule: ReportRule, status: i32) -> TestResult {
    rule.check(status, 0).map(|_| ()).map_err(|rejected| {
        format!(
            "the allowed report {status:#x} was refused: {:?}",
            rejected.code()
        )
    })
}

#[test]
fn col_6_a_plain_zero_is_assumed_srgb_with_nothing_applied() -> TestResult {
    let report = checked(&params(Oversize::Fit, ColorSpace::Srgb)?, 0)?;
    let want = ColourReport {
        background_applied: false,
        fitted: false,
        source_color_space: Some(SourceColour::Srgb),
        source_color_assumed: true,
        tone_mapping_applied: None,
        gamut_mapping_applied: None,
        metadata_dropped: 0,
    };
    if report != want {
        return Err(format!("a plain 0 reported {report:?}"));
    }
    Ok(())
}

#[test]
fn col_6_status_nine_reports_the_background_and_a_read_srgb_source() -> TestResult {
    let report = checked(
        &params(Oversize::Fit, ColorSpace::Srgb)?,
        word(1, 0, 0, false, 9),
    )?;
    if !report.background_applied
        || report.source_color_assumed
        || report.source_color_space != Some(SourceColour::Srgb)
    {
        return Err(format!("status 9 with sRGB reported {report:?}"));
    }
    Ok(())
}

#[test]
fn col_6_each_source_row_is_named_by_its_policy_name() -> TestResult {
    let srgb_target = params(Oversize::Fit, ColorSpace::Srgb)?;
    for (source, name) in [(2_u32, "display-p3"), (3, "adobe-rgb"), (4, "rec2020")] {
        let report = checked(&srgb_target, word(source, 0, 0, false, 0))?;
        if report.source_color_space.and_then(|row| row.name()) != Some(name) {
            return Err(format!(
                "source {source} was named {:?}",
                report.source_color_space
            ));
        }
    }
    let hdr = ReportRule::new(ColorSpace::Srgb, Mapping::Bt2408, false, 0);
    for (source, name) in [(5_u32, "rec2100-pq"), (6, "rec2100-hlg")] {
        let report = hdr
            .check(word(source, 1, 0, false, 0), 0)
            .map_err(|rejected| format!("HDR row {source} refused: {:?}", rejected.code()))?;
        if report.source_color_space.and_then(|row| row.name()) != Some(name) {
            return Err(format!(
                "HDR source {source} was named {:?}",
                report.source_color_space
            ));
        }
        if report.tone_mapping_applied != Some(Mapping::Bt2408) {
            return Err("the BT.2408 mapping of an HDR source was not reported".to_owned());
        }
    }
    Ok(())
}

#[test]
fn col_6_a_gamut_mapping_on_a_wide_source_is_reported() -> TestResult {
    let report = checked(
        &params(Oversize::Fit, ColorSpace::Srgb)?,
        word(2, 0, 1, false, 0),
    )?;
    if report.gamut_mapping_applied != Some(Gamut::Desaturate)
        || report.source_color_space != Some(SourceColour::DisplayP3)
    {
        return Err(format!("a Display P3 gamut mapping reported {report:?}"));
    }
    Ok(())
}

#[test]
fn col_6_gamut_mapping_with_equal_source_and_target_rows_is_invalid_ir() -> TestResult {
    let srgb = params(Oversize::Fit, ColorSpace::Srgb)?;
    expect_code(
        refused_with(&srgb, word(1, 0, 1, false, 0)),
        Code::InvalidIr,
    )?;
    // No colour information counts as sRGB, so it is the same row.
    expect_code(
        refused_with(&srgb, word(0, 0, 1, false, 0)),
        Code::InvalidIr,
    )?;
    Ok(())
}

#[test]
fn col_6_a_mapping_other_than_the_policys_is_invalid_ir() -> TestResult {
    let srgb = params(Oversize::Fit, ColorSpace::Srgb)?;
    expect_code(
        refused_with(&srgb, word(5, 1, 0, false, 0)),
        Code::InvalidIr,
    )?;
    expect_code(
        refused_with(&srgb, word(5, 3, 0, false, 0)),
        Code::InvalidIr,
    )
}

#[test]
fn col_6_a_mapping_on_an_sdr_source_is_invalid_ir() -> TestResult {
    let bt2408 = ReportRule::new(ColorSpace::Srgb, Mapping::Bt2408, false, 0);
    expect_code(refused_by(bt2408, word(1, 1, 0, false, 0)), Code::InvalidIr)?;
    expect_code(refused_by(bt2408, word(0, 1, 0, false, 0)), Code::InvalidIr)?;
    // The allowed twin: the same mapping on an HDR source.
    checked_rule(bt2408, word(5, 1, 0, false, 0))
}

#[test]
fn col_6_no_mapping_on_an_hdr_source_to_an_sdr_target_is_invalid_ir() -> TestResult {
    let none = ReportRule::new(ColorSpace::Srgb, Mapping::None, false, 0);
    expect_code(refused_by(none, word(5, 0, 0, false, 0)), Code::InvalidIr)?;
    let p3 = ReportRule::new(ColorSpace::DisplayP3, Mapping::None, false, 0);
    expect_code(refused_by(p3, word(6, 0, 0, false, 0)), Code::InvalidIr)?;
    // The allowed twin: an SDR source with no mapping.
    checked_rule(none, word(1, 0, 0, false, 0))
}

#[test]
fn col_6_a_fitted_page_under_oversize_reject_is_invalid_ir() -> TestResult {
    let reject = params(Oversize::Reject, ColorSpace::Srgb)?;
    expect_code(
        refused_with(&reject, word(1, 0, 0, true, 0)),
        Code::InvalidIr,
    )?;
    let fit = params(Oversize::Fit, ColorSpace::Srgb)?;
    let report = checked(&fit, word(1, 0, 0, true, 0))?;
    if !report.fitted {
        return Err("a fitted page under oversize fit was not reported as fitted".to_owned());
    }
    Ok(())
}

#[test]
fn col_6_under_mixed_pages_only_the_mapping_rule_applies() -> TestResult {
    let srgb = params(Oversize::Fit, ColorSpace::Srgb)?;
    // A gamut mapping with equal rows would be refused, but the rows of mixed pages are not one row.
    let report = checked(&srgb, word(255, 0, 1, false, 0))?;
    if report.source_color_space.is_some() || report.source_color_assumed {
        return Err(format!("mixed pages named a source: {report:?}"));
    }
    if report.gamut_mapping_applied != Some(Gamut::Desaturate) {
        return Err("the gamut mapping of mixed pages was not reported".to_owned());
    }
    // The mapping rule still applies: a mapping the policy does not ask for is refused.
    expect_code(
        refused_with(&srgb, word(255, 1, 0, false, 0)),
        Code::InvalidIr,
    )
}

#[test]
fn col_6_an_unassigned_or_base_faulty_word_is_internal_error() -> TestResult {
    let srgb = params(Oversize::Fit, ColorSpace::Srgb)?;
    let words = [
        word(7, 0, 0, false, 0),
        word(0, 4, 0, false, 0),
        word(0, 0, 2, false, 0),
        word(0, 0, 0, false, 1),
    ];
    for status in words {
        expect_code(refused_with(&srgb, status), Code::InternalError)
            .map_err(|err| format!("word {status:#x}: {err}"))?;
    }
    Ok(())
}

#[test]
fn col_6_a_reserved_bit_or_a_negative_word_is_reserved_bits_and_internal_error() -> TestResult {
    // The core names the error: bit 29 is the lowest reserved bit (bits 25 to 28 are `dropped`), and the sign bit
    // alone is a negative status.
    for status in [1_i32 << 29, i32::MIN, -1] {
        if ReportWord::decode(status) != Err(ReportError::ReservedBits) {
            return Err(format!("word {status:#x} was not reserved bits"));
        }
    }
    // The policy turns the same words into `internal-error`, never into a rejection of the input's content.
    let srgb = params(Oversize::Fit, ColorSpace::Srgb)?;
    for status in [1_i32 << 29, i32::MIN, -1] {
        expect_code(refused_with(&srgb, status), Code::InternalError)?;
    }
    Ok(())
}

#[test]
fn col_6_status_12_is_unsupported_colour_with_its_fixed_text_and_no_key() -> TestResult {
    let refusal = match decoder_outcome(12, Source::Other, NO_FLAGS) {
        DecodeOutcome::Refused(rejected) => rejected,
        other => return Err(format!("status 12 was {other:?}, not a refusal")),
    };
    if refusal.code() != Code::UnsupportedColor || refusal.key().is_some() {
        return Err(format!(
            "status 12 was {:?} with key {:?}",
            refusal.code(),
            refusal.key()
        ));
    }
    if refusal.what() != "the input declares a colour description OpenCDR does not convert"
        || refusal.change() != "re-export as sRGB or Display P3"
    {
        return Err(format!(
            "status 12 says {:?} / {:?}",
            refusal.what(),
            refusal.change()
        ));
    }
    if Code::UnsupportedColor.as_str() != "unsupported-color" {
        return Err("the code's wire string is not unsupported-color".to_owned());
    }
    Ok(())
}

#[test]
fn col_6_status_12_is_a_fact_that_skips_every_later_alternative() -> TestResult {
    if fact_of(12, Source::Other, NO_FLAGS) != Some(EarlierFact::UnsupportedColor) {
        return Err("status 12 is not a skip fact".to_owned());
    }
    for kind in Kind::ALL {
        let refusal: Rejected = skip_refusal(EarlierFact::UnsupportedColor, kind)
            .ok_or("an unsupported colour skips every kind")?;
        if refusal.code() != Code::UnsupportedColor {
            return Err(format!(
                "a {kind:?} alternative was skipped as {:?}",
                refusal.code()
            ));
        }
    }
    Ok(())
}

#[test]
fn col_6_a_success_shape_is_decided_by_its_low_byte_and_other_bits_are_internal() -> TestResult {
    match decoder_outcome(0x100, Source::Other, NO_FLAGS) {
        DecodeOutcome::Success(0x100) => {}
        other => return Err(format!("a success word was {other:?}")),
    }
    match decoder_outcome(2 | 0x100, Source::Other, NO_FLAGS) {
        DecodeOutcome::Refused(rejected) if rejected.code() == Code::InternalError => Ok(()),
        other => Err(format!("a status 2 with bit 8 set was {other:?}")),
    }
}

/// The box the status tests fit a page into: the largest the policy can name, so a status names no tighter limit.
const CAPS: opencdr_policy::PageCaps = opencdr_policy::PageCaps {
    max_width: 65_535,
    max_height: 65_535,
    max_pixels: 4_294_967_296,
};

/// The decoder status table with the page box of [`CAPS`].
fn decoder_outcome(
    status: i32,
    source: opencdr_policy::Source,
    permits: opencdr_policy::Permits,
) -> opencdr_policy::DecodeOutcome {
    opencdr_policy::decoder_outcome(status, source, permits, CAPS)
}
