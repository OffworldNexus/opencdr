//! IMG-1 on the colour report word's decoder (ADR-0002 decision 3, design §4.2): a plain `0` is the plain report,
//! a `9` sets the background, and a word that holds an unassigned field or a base byte the report does not assign
//! is refused with the error that names it. The reserved-bit and negative-word cases are checked through the
//! policy, which is where the host's `internal-error` is decided.

use opencdr_core::report::{Report, ReportError, ReportWord, SourceColour};

type TestResult = Result<(), String>;

#[test]
fn img_1_a_plain_zero_is_the_plain_report_and_encodes_back_to_zero() -> TestResult {
    if ReportWord::decode(0) != Ok(Report::PLAIN) {
        return Err("a status of 0 is not the plain report".to_owned());
    }
    if ReportWord::encode(Report::PLAIN) != 0 {
        return Err("the plain report does not encode to 0".to_owned());
    }
    Ok(())
}

#[test]
fn img_1_the_status_nine_base_sets_background_applied_and_keeps_the_fields() -> TestResult {
    // 9 | sRGB source | fitted
    let word = 9 | (1 << 8) | (1 << 24);
    let report =
        ReportWord::decode(word).map_err(|err| format!("a valid word was refused: {err:?}"))?;
    if !report.background_applied || report.source != SourceColour::Srgb || !report.fitted {
        return Err(format!("status 9 with fields decoded as {report:?}"));
    }
    Ok(())
}

#[test]
fn img_1_an_unassigned_source_mapping_or_gamut_is_refused_as_unassigned() -> TestResult {
    expect(7 << 8, ReportError::Unassigned)?;
    expect(4 << 16, ReportError::Unassigned)?;
    expect(2 << 20, ReportError::Unassigned)?;
    Ok(())
}

#[test]
fn img_1_a_base_other_than_zero_or_nine_is_refused_as_base() -> TestResult {
    for base in [1_i32, 2, 8, 10, 12] {
        expect(base, ReportError::Base)?;
        expect(base | (1 << 8), ReportError::Base)?;
    }
    Ok(())
}

/// The word must be refused with exactly `error`.
fn expect(word: i32, error: ReportError) -> TestResult {
    match ReportWord::decode(word) {
        Err(got) if got == error => Ok(()),
        other => Err(format!("word {word:#x} gave {other:?}, not {error:?}")),
    }
}
