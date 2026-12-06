//! IMG-4 (the reader's ranges are the verifier's): for every numeric candidate of the allow-listed fields, the EXIF reader
//! keeps the value exactly when the real verifier module accepts it. Each candidate is a typed value written by the test
//! from the design's rules (the caps and calendar, the offset, the count, the rational, the GPS and altitude ranges), with
//! the EXIF encoding the reader meets. A mismatch in either direction fails: a value kept that the verifier refuses, or a
//! value the verifier accepts that the reader drops. Rationals are candidates in reduced form, as the reader writes them;
//! the reduction itself is the reader's, checked in the guest tests.

mod common;

use common::TestResult;
use common::exif::{Ifd, block};
use common::png::png_host;
use common::verify::{group_params, verifier_accepts};
use opencdr_host::Host;
use opencdr_ir::{MetaField, MetaFields, MetaValue};
use opencdr_metadata::read_exif;
use opencdr_policy::MetaGroup;
use opencdr_testkit::exif::{ascii, byte, long, rationals};

/// One candidate: the block the reader meets, the field, and the typed value the verifier judges.
struct Candidate {
    label: String,
    block: Vec<u8>,
    field: MetaField,
    value: MetaValue,
}

/// Checks every candidate under the policy of `group`: the reader keeps it exactly when the verifier accepts it.
fn audit(host: &Host, group: MetaGroup, candidates: &[Candidate]) -> TestResult {
    let params = group_params(group)?;
    let mut mismatches = Vec::new();
    for candidate in candidates {
        let kept = read_exif(&candidate.block, MetaFields::from_fields([candidate.field]))
            .map_err(|error| format!("{error:?}"))?
            .iter()
            .any(|entry| entry.field() == candidate.field && entry.value() == &candidate.value);
        let accepted = verifier_accepts(host, &params, candidate.field, candidate.value.clone())?;
        if kept != accepted {
            mismatches.push(format!(
                "{} (the reader keeps it: {kept}; the verifier accepts it: {accepted})",
                candidate.label
            ));
        }
    }
    eprintln!(
        "range audit {group:?}: {} candidates, {} mismatches",
        candidates.len(),
        mismatches.len()
    );
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the reader and the verifier disagree: {mismatches:?}"
        ))
    }
}

/// The reduced rational candidates of a field, with the values that must be dropped as well.
fn rational_candidates(tag: u16, field: MetaField, name: &str) -> Vec<Candidate> {
    let pairs = [
        (1, 250),
        (1, 1),
        (u32::MAX, 1),
        (1, u32::MAX),
        (u32::MAX - 1, u32::MAX),
        (0, 1),
        (1, 0),
        (0, 0),
    ];
    pairs
        .into_iter()
        .map(|(numerator, denominator)| Candidate {
            label: format!("{name} {numerator}/{denominator}"),
            block: block(Ifd::Exif, vec![rationals(tag, &[(numerator, denominator)])]),
            field,
            value: MetaValue::Rational {
                numerator,
                denominator,
            },
        })
        .collect()
}

/// The EXIF offset text of `minutes` from UTC: `±HH:MM`.
fn offset_text(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let magnitude = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", magnitude / 60, magnitude % 60)
}

#[test]
fn img_4_the_exposure_ranges_match_the_verifier() -> TestResult {
    let host = png_host()?;
    let mut candidates: Vec<Candidate> = [0_u32, 1, 16_777_215, 16_777_216, u32::MAX]
        .into_iter()
        .map(|value| Candidate {
            label: format!("iso {value}"),
            block: block(Ifd::Exif, vec![long(0x8827, value)]),
            field: MetaField::Iso,
            value: MetaValue::Count(value),
        })
        .collect();
    candidates.extend(rational_candidates(
        0x829A,
        MetaField::ExposureTime,
        "exposure",
    ));
    candidates.extend(rational_candidates(0x829D, MetaField::FNumber, "f-number"));
    candidates.extend(rational_candidates(0x920A, MetaField::FocalLength, "focal"));
    audit(&host, MetaGroup::Exposure, &candidates)
}

#[test]
fn img_4_the_capture_time_and_offset_ranges_match_the_verifier() -> TestResult {
    let host = png_host()?;
    let dates = [
        (1, 1, 1, 0, 0, 0),
        (9999, 12, 31, 23, 59, 59),
        (0, 1, 1, 0, 0, 0),
        (2023, 2, 29, 0, 0, 0),
        (2024, 2, 29, 12, 0, 0),
        (2000, 2, 29, 0, 0, 0),
        (1900, 2, 29, 0, 0, 0),
        (2024, 4, 31, 0, 0, 0),
        (2024, 4, 30, 0, 0, 0),
        (2024, 13, 1, 0, 0, 0),
        (2024, 0, 1, 0, 0, 0),
        (2024, 1, 0, 0, 0, 0),
        (2024, 1, 1, 24, 0, 0),
        (2024, 1, 1, 0, 60, 0),
        (2024, 1, 1, 0, 0, 60),
        (2024, 1, 1, 23, 59, 59),
    ];
    let mut candidates: Vec<Candidate> = dates
        .into_iter()
        .map(|(year, month, day, hour, minute, second)| Candidate {
            label: format!("date {year}-{month}-{day} {hour}:{minute}:{second}"),
            block: block(
                Ifd::Exif,
                vec![ascii(
                    0x9003,
                    format!("{year:04}:{month:02}:{day:02} {hour:02}:{minute:02}:{second:02}")
                        .as_bytes(),
                )],
            ),
            field: MetaField::CaptureTime,
            value: MetaValue::DateTime {
                year,
                month,
                day,
                hour,
                minute,
                second,
            },
        })
        .collect();
    for minutes in [840_i32, -720, 841, -721, 15, 7, 345, -15, -7, 5985, 0, -840] {
        candidates.push(Candidate {
            label: format!("offset {minutes} minutes"),
            block: block(
                Ifd::Exif,
                vec![ascii(0x9011, offset_text(minutes).as_bytes())],
            ),
            field: MetaField::CaptureUtcOffset,
            value: MetaValue::UtcOffset(i16::try_from(minutes).unwrap_or(0)),
        });
    }
    audit(&host, MetaGroup::CaptureTime, &candidates)
}

/// The GPS block of a latitude and a longitude, each as its degrees, minutes and seconds rationals and its reference.
fn gps_block(lat: (char, [(u32, u32); 3]), lon: (char, [(u32, u32); 3])) -> Vec<u8> {
    block(
        Ifd::Gps,
        vec![
            ascii(0x0001, lat.0.to_string().as_bytes()),
            rationals(0x0002, &lat.1),
            ascii(0x0003, lon.0.to_string().as_bytes()),
            rationals(0x0004, &lon.1),
        ],
    )
}

#[test]
fn img_4_the_gps_and_altitude_ranges_match_the_verifier() -> TestResult {
    let host = png_host()?;
    let dms_90 = [(90, 1), (0, 1), (0, 1)];
    let dms_180 = [(180, 1), (0, 1), (0, 1)];
    let dms_zero = [(0, 1), (0, 1), (0, 1)];
    // 90° 0′ 1″ is 900 002 778 e-7 degrees: one second is 1e7 / 3600 = 2777.8, rounded.
    let dms_90_one_second = [(90, 1), (0, 1), (1, 1)];
    let dms_180_one_second = [(180, 1), (0, 1), (1, 1)];
    let mut candidates = vec![
        Candidate {
            label: "gps limits N E".to_owned(),
            block: gps_block(('N', dms_90), ('E', dms_180)),
            field: MetaField::GpsPosition,
            value: MetaValue::Gps {
                lat_e7: 900_000_000,
                lon_e7: 1_800_000_000,
            },
        },
        Candidate {
            label: "gps limits S W".to_owned(),
            block: gps_block(('S', dms_90), ('W', dms_180)),
            field: MetaField::GpsPosition,
            value: MetaValue::Gps {
                lat_e7: -900_000_000,
                lon_e7: -1_800_000_000,
            },
        },
        Candidate {
            label: "gps zero".to_owned(),
            block: gps_block(('N', dms_zero), ('E', dms_zero)),
            field: MetaField::GpsPosition,
            value: MetaValue::Gps {
                lat_e7: 0,
                lon_e7: 0,
            },
        },
        Candidate {
            label: "gps latitude one second over".to_owned(),
            block: gps_block(('N', dms_90_one_second), ('E', dms_zero)),
            field: MetaField::GpsPosition,
            value: MetaValue::Gps {
                lat_e7: 900_002_778,
                lon_e7: 0,
            },
        },
        Candidate {
            label: "gps longitude one second over".to_owned(),
            block: gps_block(('N', dms_zero), ('E', dms_180_one_second)),
            field: MetaField::GpsPosition,
            value: MetaValue::Gps {
                lat_e7: 0,
                lon_e7: 1_800_002_778,
            },
        },
        Candidate {
            label: "gps latitude one second under".to_owned(),
            block: gps_block(('S', dms_90_one_second), ('E', dms_zero)),
            field: MetaField::GpsPosition,
            value: MetaValue::Gps {
                lat_e7: -900_002_778,
                lon_e7: 0,
            },
        },
    ];
    for (metres, reference, typed) in [
        (1_000_000_u32, 0_u8, 1_000_000_000_i32),
        (1_000_001, 0, 1_000_001_000),
        (1_000_000, 1, -1_000_000_000),
        (1_000_001, 1, -1_000_001_000),
        (0, 0, 0),
    ] {
        candidates.push(Candidate {
            label: format!("altitude {metres} m reference {reference}"),
            block: block(
                Ifd::Gps,
                vec![byte(0x0005, reference), rationals(0x0006, &[(metres, 1)])],
            ),
            field: MetaField::GpsAltitudeMm,
            value: MetaValue::Altitude(typed),
        });
    }
    // The position is judged under the GPS group; the altitude is in the same group, so one audit covers both.
    audit(&host, MetaGroup::Gps, &candidates)
}
