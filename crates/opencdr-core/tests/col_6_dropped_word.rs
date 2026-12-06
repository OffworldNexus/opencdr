//! COL-6 (the `dropped` field of the report word, ADR-0001 decision 3, design §4.2): bits 25 to 28 carry the count of
//! metadata fields the decoder dropped, `0` to `14`; `15` is unassigned; bits 29 to 31, the sign bit included, are zero.
//! Each rule has its allowed path and its hostile path.

use opencdr_core::report::{MAX_DROPPED, Report, ReportError, ReportWord};

type TestResult = Result<(), String>;

#[test]
fn col_6_every_honest_count_round_trips_through_bits_25_to_28() -> TestResult {
    for dropped in 0..=MAX_DROPPED {
        let report = Report {
            dropped,
            ..Report::PLAIN
        };
        let word = ReportWord::encode(report);
        if u32::try_from((word >> 25) & 0xF).ok() != Some(u32::from(dropped)) {
            return Err(format!("{dropped} is not in bits 25 to 28 of {word:#x}"));
        }
        if ReportWord::decode(word) != Ok(report) {
            return Err(format!("{dropped} does not decode back from {word:#x}"));
        }
    }
    Ok(())
}

#[test]
fn col_6_fifteen_is_unassigned_and_a_plain_zero_drops_nothing() -> TestResult {
    if ReportWord::decode(0).map(|report| report.dropped) != Ok(0) {
        return Err("a plain zero does not drop nothing".to_owned());
    }
    let fifteen = 15_i32 << 25;
    if ReportWord::decode(fifteen) != Err(ReportError::Unassigned) {
        return Err(format!("{fifteen:#x} is not unassigned"));
    }
    Ok(())
}

#[test]
fn col_6_bits_29_to_31_and_the_sign_bit_are_reserved() -> TestResult {
    for word in [1_i32 << 29, 1 << 30, i32::MIN, (1 << 29) | 0xF << 25] {
        if ReportWord::decode(word) != Err(ReportError::ReservedBits) {
            return Err(format!("{word:#x} is not reserved bits"));
        }
    }
    Ok(())
}
