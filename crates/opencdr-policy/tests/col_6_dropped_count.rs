//! COL-6 and IMG-4 (the report word's `dropped` count, ADR-0001 decision 3, design §4.2): the decoder's count of the
//! metadata fields it read and did not emit is checked against the verified first header's `meta_count` and the
//! attempt's mask. `dropped + meta_count` above the mask's field count is `invalid-ir`, so a drop under
//! `metadata = "none"` (an empty mask) is one. The field 15 and the bits 29 to 31 are `internal-error`. Each rule has
//! its allowed path and its hostile path.

use opencdr_core::report::{Report, ReportWord};
use opencdr_ir::ColorSpace;
use opencdr_policy::{Code, Format, Kind, Mapping, MetaGroup, MetadataMode, Policy, ReportRule};

type TestResult = Result<(), String>;

/// A success word that reports `dropped` fields and nothing else.
fn word(dropped: u8) -> i32 {
    ReportWord::encode(Report {
        dropped,
        ..Report::PLAIN
    })
}

/// The bare rule of a sRGB attempt with no tone mapping whose mask permits `mask` fields.
fn rule(mask: u32) -> ReportRule {
    ReportRule::new(ColorSpace::Srgb, Mapping::None, false, mask)
}

/// The code `status` is refused with under `rule` and the verified count `meta_count`, or an error when accepted.
fn refused(rule: ReportRule, status: i32, meta_count: u32) -> Result<Code, String> {
    match rule.check(status, meta_count) {
        Err(rejected) => Ok(rejected.code()),
        Ok(report) => Err(format!("the report {status:#x} was accepted: {report:?}")),
    }
}

/// The count the accepted report carries, or an error when it is refused.
fn accepted(rule: ReportRule, status: i32, meta_count: u32) -> Result<u8, String> {
    rule.check(status, meta_count)
        .map(|report| report.metadata_dropped)
        .map_err(|rejected| format!("the report {status:#x} was refused: {:?}", rejected.code()))
}

fn expect_code(got: Result<Code, String>, want: Code) -> TestResult {
    match got? {
        code if code == want => Ok(()),
        code => Err(format!("expected {want:?}, got {code:?}")),
    }
}

#[test]
fn col_6_dropped_fields_within_the_mask_are_accepted_and_reported() -> TestResult {
    // A three-field mask: one field carried and two dropped, or none carried and three dropped, is the honest count.
    let three = rule(3);
    if accepted(three, word(2), 1)? != 2 {
        return Err("two drops beside one carried field were not reported as two".to_owned());
    }
    if accepted(three, word(3), 0)? != 3 || accepted(three, word(0), 3)? != 0 {
        return Err("the honest extremes of a three-field mask were refused".to_owned());
    }
    // The largest honest count is the whole table: fourteen fields in a fourteen-field mask.
    if accepted(rule(14), word(14), 0)? != 14 {
        return Err("fourteen drops in a fourteen-field mask were refused".to_owned());
    }
    Ok(())
}

#[test]
fn col_6_drops_plus_carried_fields_above_the_mask_are_invalid_ir() -> TestResult {
    let three = rule(3);
    expect_code(refused(three, word(3), 3), Code::InvalidIr)?;
    expect_code(refused(three, word(2), 2), Code::InvalidIr)?;
    expect_code(refused(three, word(1), 3), Code::InvalidIr)?;
    // The allowed twin: one more and the sum is still within the mask.
    accepted(three, word(1), 2).map(|_| ())
}

#[test]
fn col_6_any_drop_under_metadata_none_is_invalid_ir() -> TestResult {
    // The empty mask of `metadata = "none"`: a drop of one is a decoder that parsed what it was told not to.
    let none = rule(0);
    expect_code(refused(none, word(1), 0), Code::InvalidIr)?;
    expect_code(refused(none, word(14), 0), Code::InvalidIr)?;
    // The allowed twin: a plain word under the same empty mask.
    accepted(none, word(0), 0).map(|_| ())
}

#[test]
fn col_6_the_policy_checks_the_drops_against_its_own_mask() -> TestResult {
    let author = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Author])
        .build()
        .map_err(|error| format!("the policy does not build: {error:?}"))?
        .attempt_params()
        .map_err(|rejected| format!("the attempt is refused: {:?}", rejected.code()))?;
    // The Author group is three fields: three emitted and three claimed dropped is a lie.
    match author.check_report(word(3), 3) {
        Err(rejected) if rejected.code() == Code::InvalidIr => {}
        other => {
            return Err(format!(
                "three emitted and three dropped gave {:?}",
                other.err().map(|rejected| rejected.code())
            ));
        }
    }
    let report = author
        .check_report(word(2), 1)
        .map_err(|rejected| format!("the honest count was refused: {:?}", rejected.code()))?;
    if report.metadata_dropped != 2 {
        return Err(format!(
            "the honest count reported {}",
            report.metadata_dropped
        ));
    }
    Ok(())
}

#[test]
fn col_6_a_dropped_count_of_fifteen_is_internal_error() -> TestResult {
    // `15` is unassigned: the word is built raw, because the encoder refuses to write it.
    let fifteen = 15_i32 << 25;
    expect_code(refused(rule(14), fifteen, 0), Code::InternalError)
}

#[test]
fn col_6_bits_29_to_31_and_the_sign_bit_are_internal_error() -> TestResult {
    for status in [1_i32 << 29, 1 << 30, i32::MIN, (1 << 29) | 1] {
        expect_code(refused(rule(14), status, 0), Code::InternalError)
            .map_err(|err| format!("word {status:#x}: {err}"))?;
    }
    Ok(())
}
