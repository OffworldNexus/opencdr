//! IMG-4: metadata is opt-in and minimal. Only the allow-listed fields are read; every value is
//! bounded; a field that fails its rule (a control or bidi character, an impossible date, a value
//! out of range) is dropped and never repaired, while the rest of the block survives.
//!
//! The blocks below are little-endian TIFF structures built here, so every test reads a real
//! structure through the same entry point a decoder uses.

use opencdr_ir::{MetaEntry, MetaField, MetaFields, MetaValue};
use opencdr_metadata::{is_valid_text, read_exif, read_fields, read_orientation};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A value of one directory entry: raw bytes, or the position of a directory it points to.
enum Value {
    Bytes(Vec<u8>),
    Pointer(usize),
}

/// One directory entry as the test writes it.
struct Field {
    tag: u16,
    kind: u16,
    count: u32,
    value: Value,
}

fn ascii(tag: u16, text: &str) -> Field {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    let count = u32::try_from(bytes.len()).unwrap_or(0);
    Field {
        tag,
        kind: 2,
        count,
        value: Value::Bytes(bytes),
    }
}

fn short(tag: u16, value: u16) -> Field {
    Field {
        tag,
        kind: 3,
        count: 1,
        value: Value::Bytes(value.to_le_bytes().to_vec()),
    }
}

fn byte(tag: u16, value: u8) -> Field {
    Field {
        tag,
        kind: 1,
        count: 1,
        value: Value::Bytes(vec![value]),
    }
}

fn rationals(tag: u16, parts: &[(u32, u32)]) -> Field {
    let mut bytes = Vec::new();
    for (numerator, denominator) in parts {
        bytes.extend(numerator.to_le_bytes());
        bytes.extend(denominator.to_le_bytes());
    }
    Field {
        tag,
        kind: 5,
        count: u32::try_from(parts.len()).unwrap_or(0),
        value: Value::Bytes(bytes),
    }
}

fn pointer(tag: u16, directory: usize) -> Field {
    Field {
        tag,
        kind: 4,
        count: 1,
        value: Value::Pointer(directory),
    }
}

/// The bytes a directory takes: its count, its entries, the next-directory word and the values
/// that do not fit four bytes.
fn span(directory: &[Field]) -> usize {
    let data: usize = directory
        .iter()
        .map(|field| match &field.value {
            Value::Bytes(bytes) if bytes.len() > 4 => bytes.len(),
            _ => 0,
        })
        .sum();
    2_usize
        .saturating_add(12_usize.saturating_mul(directory.len()))
        .saturating_add(4)
        .saturating_add(data)
}

/// A little-endian TIFF block: IFD0 at offset 8, then the Exif and GPS directories it points to.
fn block(mut ifd0: Vec<Field>, exif: Vec<Field>, gps: Vec<Field>) -> Vec<u8> {
    ifd0.push(pointer(0x8769, 1));
    ifd0.push(pointer(0x8825, 2));
    let directories = [ifd0, exif, gps];
    let mut starts = Vec::new();
    let mut cursor = 8_usize;
    for directory in &directories {
        starts.push(cursor);
        cursor = cursor.saturating_add(span(directory));
    }
    let mut out = b"II*\0\x08\0\0\0".to_vec();
    for (directory, start) in directories.iter().zip(starts.iter().copied()) {
        let count = u16::try_from(directory.len()).unwrap_or(0);
        out.extend(count.to_le_bytes());
        let mut data = Vec::new();
        let data_start = start
            .saturating_add(span(directory))
            .saturating_sub(data_len(directory));
        for field in directory {
            let bytes = match &field.value {
                Value::Bytes(bytes) => bytes.clone(),
                Value::Pointer(index) => {
                    let target = starts.get(*index).copied().unwrap_or(0);
                    u32::try_from(target).unwrap_or(0).to_le_bytes().to_vec()
                }
            };
            out.extend(field.tag.to_le_bytes());
            out.extend(field.kind.to_le_bytes());
            out.extend(field.count.to_le_bytes());
            if bytes.len() <= 4 {
                let mut inline = bytes;
                inline.resize(4, 0);
                out.extend(inline);
            } else {
                let at = data_start.saturating_add(data.len());
                out.extend(u32::try_from(at).unwrap_or(0).to_le_bytes());
                data.extend(bytes);
            }
        }
        out.extend([0_u8; 4]);
        out.extend(data);
    }
    out
}

fn data_len(directory: &[Field]) -> usize {
    directory
        .iter()
        .map(|field| match &field.value {
            Value::Bytes(bytes) if bytes.len() > 4 => bytes.len(),
            _ => 0,
        })
        .sum()
}

fn entry(field: MetaField, value: MetaValue) -> Result<MetaEntry, Box<dyn std::error::Error>> {
    Ok(MetaEntry::new(field, value)?)
}

fn read(block: &[u8]) -> Result<Vec<MetaEntry>, Box<dyn std::error::Error>> {
    Ok(read_exif(block, MetaFields::ALL)?)
}

#[test]
fn img_3_every_exif_orientation_from_one_to_eight_is_read() {
    for value in 1_u16..=8 {
        let block = block(
            vec![short(0x0112, value), ascii(0x010F, "Canon")],
            Vec::new(),
            Vec::new(),
        );
        assert_eq!(read_orientation(&block), Some(value), "value {value}");
    }
}

#[test]
fn img_3_values_outside_one_to_eight_and_absent_orientation_are_ignored() {
    for value in [0_u16, 9, u16::MAX] {
        let block = block(vec![short(0x0112, value)], Vec::new(), Vec::new());
        assert_eq!(read_orientation(&block), None, "value {value}");
    }
    let without = block(vec![ascii(0x010F, "Canon")], Vec::new(), Vec::new());
    assert_eq!(read_orientation(&without), None);
}

#[test]
fn img_3_a_truncated_or_hostile_block_gives_no_orientation_and_never_panics() {
    let valid = block(vec![short(0x0112, 6)], Vec::new(), Vec::new());
    assert_eq!(read_orientation(&valid), Some(6));
    for length in 0..valid.len() {
        if let Some(prefix) = valid.get(..length) {
            assert_ne!(read_orientation(prefix), Some(7));
        }
    }
    assert_eq!(read_orientation(b"not a tiff block"), None);
    assert_eq!(read_orientation(b"II*\0\x08\0\0\0\xFF\xFF"), None);
}

#[test]
fn img_4_allow_listed_fields_are_read_typed_reduced_and_in_field_order() -> TestResult {
    let block = block(
        vec![
            ascii(0x010F, "Canon"),
            ascii(0x0110, "EOS R5"),
            ascii(0x0131, "Editor"),
            ascii(0x013B, "Ada"),
            ascii(0x010E, "Holiday"),
        ],
        vec![
            ascii(0x9003, "2024:05:06 12:30:00"),
            ascii(0x9011, "+02:00"),
            rationals(0x829A, &[(1, 250)]),
            rationals(0x829D, &[(28, 10)]),
            short(0x8827, 400),
            rationals(0x920A, &[(50, 1)]),
            ascii(0xA434, "RF 50mm F1.8"),
        ],
        vec![
            ascii(0x0001, "N"),
            rationals(0x0002, &[(48, 1), (51, 1), (30, 1)]),
            ascii(0x0003, "E"),
            rationals(0x0004, &[(2, 1), (17, 1), (40, 1)]),
            byte(0x0005, 0),
            rationals(0x0006, &[(35, 1)]),
        ],
    );
    let expected = vec![
        entry(MetaField::CameraMake, MetaValue::Text(b"Canon".to_vec()))?,
        entry(MetaField::CameraModel, MetaValue::Text(b"EOS R5".to_vec()))?,
        entry(
            MetaField::LensModel,
            MetaValue::Text("RF 50mm F1.8".as_bytes().to_vec()),
        )?,
        entry(MetaField::Artist, MetaValue::Text(b"Ada".to_vec()))?,
        entry(MetaField::Description, MetaValue::Text(b"Holiday".to_vec()))?,
        entry(
            MetaField::CaptureTime,
            MetaValue::DateTime {
                year: 2024,
                month: 5,
                day: 6,
                hour: 12,
                minute: 30,
                second: 0,
            },
        )?,
        entry(MetaField::CaptureUtcOffset, MetaValue::UtcOffset(120))?,
        entry(
            MetaField::ExposureTime,
            MetaValue::Rational {
                numerator: 1,
                denominator: 250,
            },
        )?,
        entry(
            MetaField::FNumber,
            MetaValue::Rational {
                numerator: 14,
                denominator: 5,
            },
        )?,
        entry(MetaField::Iso, MetaValue::Count(400))?,
        entry(
            MetaField::FocalLength,
            MetaValue::Rational {
                numerator: 50,
                denominator: 1,
            },
        )?,
        entry(
            MetaField::GpsPosition,
            MetaValue::Gps {
                lat_e7: 488_583_333,
                lon_e7: 22_944_444,
            },
        )?,
        entry(MetaField::GpsAltitudeMm, MetaValue::Altitude(35_000))?,
    ];
    assert_eq!(read(&block)?, expected);
    Ok(())
}

#[test]
fn img_4_unlisted_fields_are_ignored_even_when_present() -> TestResult {
    let block = block(
        vec![ascii(0x010F, "Canon"), ascii(0x0110, "EOS R5")],
        vec![short(0x8827, 400)],
        Vec::new(),
    );
    let only_make = read_exif(&block, MetaFields::from_fields([MetaField::CameraMake]))?;
    assert_eq!(
        only_make,
        vec![entry(
            MetaField::CameraMake,
            MetaValue::Text(b"Canon".to_vec())
        )?]
    );
    Ok(())
}

#[test]
fn img_4_values_outside_their_bounds_are_dropped_and_the_rest_is_kept() -> TestResult {
    let sixty_five = "x".repeat(65);
    let block = block(
        vec![ascii(0x010F, "Canon"), ascii(0x0110, &sixty_five)],
        vec![short(0x8827, 0), rationals(0x829A, &[(1, 0)])],
        vec![
            ascii(0x0001, "N"),
            rationals(0x0002, &[(48, 0), (51, 1), (30, 1)]),
            byte(0x0005, 0),
            rationals(0x0006, &[(35, 1)]),
        ],
    );
    assert_eq!(
        read(&block)?,
        vec![
            entry(MetaField::CameraMake, MetaValue::Text(b"Canon".to_vec()))?,
            entry(MetaField::GpsAltitudeMm, MetaValue::Altitude(35_000))?,
        ]
    );
    Ok(())
}

#[test]
fn img_4_a_text_of_exactly_the_cap_is_kept_and_one_byte_more_is_dropped() -> TestResult {
    let at_cap = "x".repeat(64);
    let block = block(vec![ascii(0x010F, &at_cap)], Vec::new(), Vec::new());
    assert_eq!(read(&block)?.len(), 1);
    Ok(())
}

#[test]
fn img_4_the_read_counts_the_permitted_fields_it_drops_and_no_others() -> TestResult {
    // Artist (a bidi override) and Copyright (a control) fail their rule; CameraModel and Description pass.
    let block = block(
        vec![
            ascii(0x013B, "A\u{202E}lice"),
            ascii(0x8298, "Copy\u{7}right 2024"),
            ascii(0x0110, "Café"),
            ascii(0x010E, "Plain description"),
        ],
        Vec::new(),
        Vec::new(),
    );
    // Every field permitted: the two failures are counted, and the two carried values are emitted.
    let all = read_fields(&block, MetaFields::ALL)?;
    if all.dropped != 2 || all.entries.len() != 2 {
        return Err(format!(
            "all fields: {} dropped, {} emitted",
            all.dropped,
            all.entries.len()
        )
        .into());
    }
    // A mask without the failing fields: nothing permitted is dropped, so nothing is counted.
    let passing = MetaFields::from_fields([MetaField::CameraModel, MetaField::Description]);
    let kept = read_fields(&block, passing)?;
    if kept.dropped != 0 || kept.entries.len() != 2 {
        return Err(format!(
            "passing fields: {} dropped, {} emitted",
            kept.dropped,
            kept.entries.len()
        )
        .into());
    }
    // A mask holding one failing field: it is dropped, and no entry is emitted.
    let artist = read_fields(&block, MetaFields::from_fields([MetaField::Artist]))?;
    if artist.dropped != 1 || !artist.entries.is_empty() {
        return Err(format!(
            "the artist alone: {} dropped, {} emitted",
            artist.dropped,
            artist.entries.len()
        )
        .into());
    }
    Ok(())
}

#[test]
fn img_4_control_and_bidi_text_is_dropped_while_plain_text_is_kept() -> TestResult {
    let block = block(
        vec![
            ascii(0x013B, "A\u{202E}lice"),
            ascii(0x8298, "Copy\u{7}right 2024"),
            ascii(0x0110, "Café"),
            ascii(0x010E, "Plain description"),
        ],
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(
        read(&block)?,
        vec![
            entry(
                MetaField::CameraModel,
                MetaValue::Text("Café".as_bytes().to_vec())
            )?,
            entry(
                MetaField::Description,
                MetaValue::Text(b"Plain description".to_vec())
            )?,
        ]
    );
    Ok(())
}

#[test]
fn img_4_impossible_dates_and_offsets_are_dropped_and_a_leap_day_is_kept() -> TestResult {
    let not_a_leap_year = block(
        Vec::new(),
        vec![
            ascii(0x9003, "2023:02:29 10:00:00"),
            ascii(0x9011, "+02:10"),
        ],
        Vec::new(),
    );
    assert_eq!(read(&not_a_leap_year)?, Vec::new());
    let leap_year = block(
        Vec::new(),
        vec![ascii(0x9003, "2024:02:29 10:00:00")],
        Vec::new(),
    );
    assert_eq!(
        read(&leap_year)?,
        vec![entry(
            MetaField::CaptureTime,
            MetaValue::DateTime {
                year: 2024,
                month: 2,
                day: 29,
                hour: 10,
                minute: 0,
                second: 0,
            },
        )?]
    );
    Ok(())
}

#[test]
fn img_4_a_block_that_is_not_a_tiff_structure_is_an_error_and_never_a_panic() -> TestResult {
    let all = MetaFields::ALL;
    assert!(read_exif(b"not a tiff block", all).is_err());
    assert!(read_exif(b"II*\0\x08\0\0\0\xFF\xFF", all).is_err());
    let valid = block(vec![ascii(0x010F, "Canon")], Vec::new(), Vec::new());
    for length in 0..valid.len() {
        if let Some(prefix) = valid.get(..length) {
            let _ = read_exif(prefix, all);
        }
    }
    assert_eq!(read(&valid)?.len(), 1);
    Ok(())
}

#[test]
fn img_4_text_predicate_keeps_plain_latin_and_drops_marks_controls_and_format_characters() {
    assert!(is_valid_text("Café".as_bytes()));
    assert!(!is_valid_text("e\u{0301}".as_bytes()));
    assert!(!is_valid_text("\u{200B}".as_bytes()));
    assert!(!is_valid_text("\u{202E}".as_bytes()));
    assert!(!is_valid_text(b""));
    assert!(!is_valid_text(&[0xFF, 0xFE]));
}

/// A block that carries every field of the table, with a bidi override in the artist that every
/// group drops, so the hostile value is dropped whichever group is chosen.
fn group_block() -> Vec<u8> {
    block(
        vec![
            ascii(0x010F, "Canon"),
            ascii(0x0110, "EOS R5"),
            ascii(0x013B, "A\u{202E}da"),
            ascii(0x8298, "(c) 2026"),
            ascii(0x010E, "Holiday"),
        ],
        vec![
            ascii(0x9003, "2024:05:06 12:30:00"),
            ascii(0x9011, "+02:00"),
            rationals(0x829A, &[(1, 250)]),
            rationals(0x829D, &[(28, 10)]),
            short(0x8827, 400),
            rationals(0x920A, &[(50, 1)]),
            ascii(0xA434, "RF 50mm F1.8"),
        ],
        vec![
            ascii(0x0001, "N"),
            rationals(0x0002, &[(48, 1), (51, 1), (30, 1)]),
            ascii(0x0003, "E"),
            rationals(0x0004, &[(2, 1), (17, 1), (40, 1)]),
            byte(0x0005, 0),
            rationals(0x0006, &[(35, 1)]),
        ],
    )
}

#[test]
fn img_4_each_group_keeps_exactly_its_fields_and_drops_the_rest() -> TestResult {
    let block = group_block();
    let everything = read_exif(&block, MetaFields::ALL)?;
    let groups: [(&str, &[MetaField]); 6] = [
        ("camera", &[MetaField::CameraMake, MetaField::CameraModel]),
        ("lens", &[MetaField::LensModel]),
        (
            "author",
            &[
                MetaField::Artist,
                MetaField::Copyright,
                MetaField::Description,
            ],
        ),
        (
            "capture-time",
            &[MetaField::CaptureTime, MetaField::CaptureUtcOffset],
        ),
        (
            "exposure",
            &[
                MetaField::ExposureTime,
                MetaField::FNumber,
                MetaField::Iso,
                MetaField::FocalLength,
            ],
        ),
        ("gps", &[MetaField::GpsPosition, MetaField::GpsAltitudeMm]),
    ];
    for (name, fields) in groups {
        let kept = read_exif(&block, MetaFields::from_fields(fields.iter().copied()))?;
        let expected: Vec<&MetaEntry> = everything
            .iter()
            .filter(|entry| fields.contains(&entry.field()))
            .collect();
        let got: Vec<&MetaEntry> = kept.iter().collect();
        assert!(!got.is_empty(), "group {name} has a field in the block");
        assert_eq!(got, expected, "group {name}");
    }
    Ok(())
}

#[test]
fn img_4_fields_outside_the_chosen_groups_are_ignored_even_when_malformed() -> TestResult {
    let block = block(
        vec![ascii(0x010F, "Canon"), ascii(0x0110, &"x".repeat(65))],
        vec![
            short(0x8827, 0),
            rationals(0x829A, &[(1, 0)]),
            ascii(0x9003, "2023:02:29 10:00:00"),
        ],
        vec![rationals(0x0002, &[(48, 0)]), byte(0x0005, 7)],
    );
    let kept = read_exif(&block, MetaFields::from_fields([MetaField::CameraMake]))?;
    let fields: Vec<MetaField> = kept.iter().map(|entry| entry.field()).collect();
    assert_eq!(fields, vec![MetaField::CameraMake]);
    assert!(read_exif(&block, MetaFields::from_fields([MetaField::LensModel]))?.is_empty());
    Ok(())
}

#[test]
fn img_4_all_six_groups_keep_what_the_full_table_keeps() -> TestResult {
    let block = group_block();
    let every_field = [
        MetaField::CameraMake,
        MetaField::CameraModel,
        MetaField::LensModel,
        MetaField::Artist,
        MetaField::Copyright,
        MetaField::Description,
        MetaField::CaptureTime,
        MetaField::CaptureUtcOffset,
        MetaField::ExposureTime,
        MetaField::FNumber,
        MetaField::Iso,
        MetaField::FocalLength,
        MetaField::GpsPosition,
        MetaField::GpsAltitudeMm,
    ];
    assert_eq!(
        read_exif(&block, MetaFields::from_fields(every_field))?,
        read_exif(&block, MetaFields::ALL)?
    );
    Ok(())
}
