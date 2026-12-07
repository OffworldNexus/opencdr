//! IMG-4 (the allow-listed metadata reaches the output's typed frames, and only that): under a keeping mode the decoder
//! writes the permitted fields, in ascending order, each once, with the values the EXIF block states, computed here by
//! hand; a field outside the mask never appears; mode `none` writes no metadata and does not change the orientation;
//! and a text the honest predicate cannot vouch for is dropped, never rewritten.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "the test builds its own small images and blocks"
)]

mod common;

use common::decode::{self, Attempt};
use common::pngs;
use common::{TestResult, ensure};
use opencdr_ir::{Layout, MetaEntry, MetaField, MetaFields, MetaValue};
use opencdr_testkit::exif::{ascii, byte, exif_block, rationals, short, tiff};

/// A 4 × 3 gray picture, the same under every block.
fn picture() -> Vec<u8> {
    (0..12).collect()
}

/// A PNG of the picture with `block` as its `eXIf` body.
fn png(block: &[u8]) -> Vec<u8> {
    pngs::build(
        (4, 3),
        (0, 8),
        false,
        &picture(),
        &[pngs::chunk(b"eXIf", block)],
    )
}

/// The full sample block: IFD0 camera, author and orientation, the Exif sub-IFD and the GPS sub-IFD.
fn full_block() -> Vec<u8> {
    let ifd0 = vec![
        ascii(0x010F, b"Canon"),
        ascii(0x0110, b"EOS R5"),
        ascii(0x013B, "Müller".as_bytes()),
        ascii(0x8298, b"(c) 2026"),
        ascii(0x010E, b"Lake"),
        short(0x0112, 6),
    ];
    let exif = vec![
        ascii(0x9003, b"2024:03:15 10:30:00"),
        ascii(0x9011, b"+02:00"),
        rationals(0x829A, &[(1, 250)]),
        rationals(0x829D, &[(28, 10)]),
        short(0x8827, 400),
        rationals(0x920A, &[(50, 1)]),
        ascii(0xA434, b"RF 24-70mm"),
    ];
    let gps = vec![
        ascii(0x0001, b"N"),
        rationals(0x0002, &[(48, 1), (51, 1), (296, 10)]),
        ascii(0x0003, b"E"),
        rationals(0x0004, &[(2, 1), (21, 1), (8, 1)]),
        byte(0x0005, 0),
        rationals(0x0006, &[(35, 1)]),
    ];
    exif_block(&tiff(ifd0, Some(exif), Some(gps)))
}

/// The entries of the full block, in ascending field order, as the EXIF values state them.
fn full_expected() -> Result<Vec<MetaEntry>, String> {
    let text = |bytes: &[u8]| MetaValue::Text(bytes.to_vec());
    let values = vec![
        (MetaField::CameraMake, text(b"Canon")),
        (MetaField::CameraModel, text(b"EOS R5")),
        (MetaField::LensModel, text(b"RF 24-70mm")),
        (MetaField::Artist, text("Müller".as_bytes())),
        (MetaField::Copyright, text(b"(c) 2026")),
        (MetaField::Description, text(b"Lake")),
        (
            MetaField::CaptureTime,
            MetaValue::DateTime {
                year: 2024,
                month: 3,
                day: 15,
                hour: 10,
                minute: 30,
                second: 0,
            },
        ),
        (MetaField::CaptureUtcOffset, MetaValue::UtcOffset(120)),
        (
            MetaField::ExposureTime,
            MetaValue::Rational {
                numerator: 1,
                denominator: 250,
            },
        ),
        (
            MetaField::FNumber,
            MetaValue::Rational {
                numerator: 14,
                denominator: 5,
            },
        ),
        (MetaField::Iso, MetaValue::Count(400)),
        (
            MetaField::FocalLength,
            MetaValue::Rational {
                numerator: 50,
                denominator: 1,
            },
        ),
        // 48° 51′ 29.6″ N: 48 + 51/60 + 29.6/3600 = 48.858222…, to 1e-7 degrees, rounded half up.
        (
            MetaField::GpsPosition,
            MetaValue::Gps {
                lat_e7: 488_582_222,
                lon_e7: 23_522_222,
            },
        ),
        (MetaField::GpsAltitudeMm, MetaValue::Altitude(35_000)),
    ];
    values
        .into_iter()
        .map(|(field, value)| MetaEntry::new(field, value).map_err(|e| format!("{e:?}")))
        .collect()
}

/// An attempt that keeps metadata under `mask`.
fn keeping(mask: MetaFields) -> Attempt {
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.metadata = 1;
    attempt.meta_fields = i32::from(mask.to_wire());
    attempt
}

#[test]
fn img_4_a_keeping_mode_writes_every_permitted_field_once_in_order_with_its_value() -> TestResult {
    let (report, document) = decode::run(&png(&full_block()), keeping(MetaFields::ALL))
        .map_err(|error| format!("refused: {error:?}"))?;
    ensure(
        document.metadata == full_expected()?,
        format!("the metadata is {:?}", document.metadata),
    )?;
    // The orientation (6) is applied: the 4 x 3 picture is written as 3 x 4 and reports nothing about it.
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (3, 4),
        "the orientation of the block is not applied",
    )?;
    ensure(
        !report.fitted,
        "an upright page inside its box reports fitted",
    )
}

#[test]
fn img_4_a_field_outside_the_mask_never_appears() -> TestResult {
    // The camera group only: make and model, nothing else.
    let mask = MetaFields::from_fields([MetaField::CameraMake, MetaField::CameraModel]);
    let (_, document) = decode::run(&png(&full_block()), keeping(mask))
        .map_err(|error| format!("refused: {error:?}"))?;
    let fields: Vec<MetaField> = document.metadata.iter().map(MetaEntry::field).collect();
    ensure(
        fields == [MetaField::CameraMake, MetaField::CameraModel],
        format!("the fields are {fields:?}"),
    )
}

#[test]
fn img_4_mode_none_writes_no_metadata_and_keeps_the_orientation() -> TestResult {
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.metadata = 0;
    let (_, document) =
        decode::run(&png(&full_block()), attempt).map_err(|error| format!("refused: {error:?}"))?;
    ensure(document.metadata.is_empty(), "mode none wrote metadata")?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (3, 4),
        "mode none changed the orientation",
    )
}

#[test]
fn img_4_the_report_counts_the_fields_it_drops_and_the_stream_carries_the_rest() -> TestResult {
    // Artist (a bidi override) and Copyright (a control) fail their rule. Under the full mask the report counts both
    // and the stream carries the two others: the carried fields are n, the drops k, and n - k Meta frames are written.
    let block = exif_block(&tiff(
        vec![
            ascii(0x013B, "A\u{202E}lice".as_bytes()),
            ascii(0x8298, b"Copy\x07right"),
            ascii(0x0110, "Café".as_bytes()),
            ascii(0x010E, b"Lake"),
        ],
        None,
        None,
    ));
    let (report, document) = decode::run(&png(&block), keeping(MetaFields::ALL))
        .map_err(|error| format!("refused: {error:?}"))?;
    ensure(
        report.dropped == 2,
        format!("the report drops {}", report.dropped),
    )?;
    ensure(
        document.metadata.len() == 2,
        format!("the stream carries {} fields", document.metadata.len()),
    )?;
    // A field outside the mask fails its rule and is never read, so it is not counted.
    let outside = MetaFields::from_fields([MetaField::CameraModel, MetaField::Description]);
    let (report, _) = decode::run(&png(&block), keeping(outside))
        .map_err(|error| format!("refused: {error:?}"))?;
    ensure(
        report.dropped == 0,
        format!("a mask without the failing fields drops {}", report.dropped),
    )?;
    // Mode none parses nothing, so it drops nothing.
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.metadata = 0;
    let (report, _) =
        decode::run(&png(&block), attempt).map_err(|error| format!("refused: {error:?}"))?;
    ensure(report.dropped == 0, "mode none reports a drop")
}

#[test]
fn img_4_a_text_the_honest_predicate_cannot_vouch_for_is_dropped_and_the_rest_kept() -> TestResult {
    let long_text = vec![b'x'; 4_000];
    let ifd0 = vec![
        ascii(0x010F, b"Ca\0non"),
        ascii(0x0110, "Mu\u{0308}ller".as_bytes()),
        ascii(0x013B, "\u{202E}abc".as_bytes()),
        ascii(0x8298, &[0xC0, 0x80]),
        ascii(0x010E, &long_text),
    ];
    let block = exif_block(&tiff(ifd0, None, None));
    let (_, document) = decode::run(&png(&block), keeping(MetaFields::ALL))
        .map_err(|error| format!("refused: {error:?}"))?;
    let fields: Vec<(MetaField, MetaValue)> = document
        .metadata
        .iter()
        .map(|entry| (entry.field(), entry.value().clone()))
        .collect();
    ensure(
        fields == [(MetaField::CameraMake, MetaValue::Text(b"Ca".to_vec()))],
        format!("the kept text is {fields:?}"),
    )
}

#[test]
fn img_4_a_value_past_the_end_of_the_block_is_dropped_and_the_rest_kept() -> TestResult {
    // The make's text lies after the directories: a cut block keeps the model, which is inline, and loses the make.
    let full = tiff(
        vec![ascii(0x0110, b"EOS"), ascii(0x010F, b"Canon Incorporated")],
        None,
        None,
    );
    let cut = exif_block(&full)
        .get(..6 + 8 + 2 + 2 * 12 + 4)
        .unwrap_or(&[])
        .to_vec();
    let (_, document) = decode::run(&png(&cut), keeping(MetaFields::ALL))
        .map_err(|error| format!("refused: {error:?}"))?;
    let fields: Vec<MetaField> = document.metadata.iter().map(MetaEntry::field).collect();
    ensure(
        fields == [MetaField::CameraModel],
        format!("the fields are {fields:?}"),
    )
}

#[test]
fn img_4_the_permitted_fields_keep_ascending_order_whatever_the_mask() -> TestResult {
    // The lens is written after the make although the mask names it first: order is by field id, not by the mask.
    let mask = MetaFields::from_fields([MetaField::LensModel, MetaField::CameraMake]);
    let (_, document) = decode::run(&png(&full_block()), keeping(mask))
        .map_err(|error| format!("refused: {error:?}"))?;
    let fields: Vec<MetaField> = document.metadata.iter().map(MetaEntry::field).collect();
    ensure(
        fields == [MetaField::CameraMake, MetaField::LensModel],
        format!("the fields are {fields:?}"),
    )
}
