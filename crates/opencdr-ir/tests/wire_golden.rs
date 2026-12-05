//! IMG-1: the codes and the bytes of IR v1 are the ones ADR-0002 and `proofs/OpenCDR/IR/Spec.lean`
//! fix. Every literal here is copied from those sources, never computed from this crate's tables,
//! so a wrong table in the crate cannot make its own test pass.

mod common;

use std::error::Error;

use opencdr_ir::{
    AnimFrame, ColorSpace, Document, Frame, IrError, Layout, MetaEntry, MetaField, MetaKind,
    MetaValue, Page, parse, serialise,
};

use common::Hdr;

type TestResult = Result<(), Box<dyn Error>>;

/// The seven `Meta` frames of the golden test, one per `MetaKind`, in ascending field order. Each is
/// the frame the spec's `serialise` writes for the entry of the same position in the golden test.
const GOLDEN_META: [&[u8]; 7] = [
    // Text, field 1: "Acme".
    &[
        0x02, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x04, 0x00, 0x41, 0x63, 0x6d,
        0x65,
    ],
    // DateTime, field 7: 2026-12-05 09:30:15 (year u16 LE, then month, day, hour, minute, second).
    &[
        0x02, 0x01, 0x00, 0x00, 0x09, 0x00, 0x00, 0x00, 0x07, 0x00, 0xea, 0x07, 0x0c, 0x05, 0x09,
        0x1e, 0x0f,
    ],
    // UtcOffset, field 8: -300 minutes as i16 LE.
    &[
        0x02, 0x01, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00, 0x08, 0x00, 0xd4, 0xfe,
    ],
    // Rational, field 9: 1/250 (numerator u32 LE, then denominator u32 LE).
    &[
        0x02, 0x01, 0x00, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x09, 0x00, 0x01, 0x00, 0x00, 0x00, 0xfa,
        0x00, 0x00, 0x00,
    ],
    // Count, field 11: 400 as u32 LE.
    &[
        0x02, 0x01, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x0b, 0x00, 0x90, 0x01, 0x00, 0x00,
    ],
    // Gps, field 13: latitude 0x01020304 first, then longitude -2 (both i32 LE).
    &[
        0x02, 0x01, 0x00, 0x00, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x00, 0x04, 0x03, 0x02, 0x01, 0xfe,
        0xff, 0xff, 0xff,
    ],
    // Altitude, field 14: -1000 mm as i32 LE.
    &[
        0x02, 0x01, 0x00, 0x00, 0x06, 0x00, 0x00, 0x00, 0x0e, 0x00, 0x18, 0xfc, 0xff, 0xff,
    ],
];

#[test]
fn img_1_wire_codes_match_the_spec() -> TestResult {
    // ADR-0002 §2 and `layoutsV1`: (code, bytes per pixel C).
    let layouts = [
        (Layout::Rgb8, 1, 3),
        (Layout::Rgba8, 2, 4),
        (Layout::Gray8, 3, 1),
        (Layout::GrayAlpha8, 4, 2),
        (Layout::Rgb16, 5, 6),
        (Layout::Rgba16, 6, 8),
        (Layout::Gray16, 7, 2),
        (Layout::GrayAlpha16, 8, 4),
    ];
    for (layout, code, bytes_per_pixel) in layouts {
        assert_eq!(layout.code(), code);
        assert_eq!(layout.bytes_per_pixel(), bytes_per_pixel);
        assert_eq!(Layout::from_code(code)?, layout);
    }
    assert_eq!(Layout::from_code(0).err(), Some(IrError::UnknownLayout));
    assert_eq!(Layout::from_code(9).err(), Some(IrError::UnknownLayout));

    // ADR-0002 §3 and `colorSpacesV1`: 1 sRGB and 2 Display P3 are enabled; 3 to 8 are reserved.
    assert_eq!(ColorSpace::Srgb.code(), 1);
    assert_eq!(ColorSpace::DisplayP3.code(), 2);
    assert_eq!(ColorSpace::from_code(1)?, ColorSpace::Srgb);
    assert_eq!(ColorSpace::from_code(2)?, ColorSpace::DisplayP3);
    for code in 3..=8 {
        assert_eq!(
            ColorSpace::from_code(code).err(),
            Some(IrError::ReservedColourSpace),
            "colour space {code} is reserved"
        );
    }
    assert_eq!(
        ColorSpace::from_code(0).err(),
        Some(IrError::UnknownColourSpace)
    );
    assert_eq!(
        ColorSpace::from_code(9).err(),
        Some(IrError::UnknownColourSpace)
    );

    // ADR-0002 §5 and `metaFields`: each id with its wire kind.
    let fields = [
        (MetaField::CameraMake, 1, MetaKind::Text),
        (MetaField::CameraModel, 2, MetaKind::Text),
        (MetaField::LensModel, 3, MetaKind::Text),
        (MetaField::Artist, 4, MetaKind::Text),
        (MetaField::Copyright, 5, MetaKind::Text),
        (MetaField::Description, 6, MetaKind::Text),
        (MetaField::CaptureTime, 7, MetaKind::DateTime),
        (MetaField::CaptureUtcOffset, 8, MetaKind::UtcOffset),
        (MetaField::ExposureTime, 9, MetaKind::Rational),
        (MetaField::FNumber, 10, MetaKind::Rational),
        (MetaField::Iso, 11, MetaKind::Count),
        (MetaField::FocalLength, 12, MetaKind::Rational),
        (MetaField::GpsPosition, 13, MetaKind::Gps),
        (MetaField::GpsAltitudeMm, 14, MetaKind::Altitude),
    ];
    for (field, id, kind) in fields {
        assert_eq!(field.code(), id);
        assert_eq!(MetaField::from_code(id)?, field);
        assert_eq!(field.kind(), kind);
    }
    assert_eq!(
        MetaField::from_code(0).err(),
        Some(IrError::UnknownMetaField)
    );
    assert_eq!(
        MetaField::from_code(15).err(),
        Some(IrError::UnknownMetaField)
    );
    Ok(())
}

#[test]
fn img_1_meta_body_golden_bytes() -> TestResult {
    let entries = [
        MetaEntry::new(MetaField::CameraMake, MetaValue::Text(b"Acme".to_vec()))?,
        MetaEntry::new(
            MetaField::CaptureTime,
            MetaValue::DateTime {
                year: 2026,
                month: 12,
                day: 5,
                hour: 9,
                minute: 30,
                second: 15,
            },
        )?,
        MetaEntry::new(MetaField::CaptureUtcOffset, MetaValue::UtcOffset(-300))?,
        MetaEntry::new(
            MetaField::ExposureTime,
            MetaValue::Rational {
                numerator: 1,
                denominator: 250,
            },
        )?,
        MetaEntry::new(MetaField::Iso, MetaValue::Count(400))?,
        MetaEntry::new(
            MetaField::GpsPosition,
            MetaValue::Gps {
                lat_e7: 0x0102_0304,
                lon_e7: -2,
            },
        )?,
        MetaEntry::new(MetaField::GpsAltitudeMm, MetaValue::Altitude(-1000))?,
    ];
    for (entry, golden) in entries.into_iter().zip(GOLDEN_META) {
        assert_eq!(common::encode(&Frame::Meta(entry))?, golden.to_vec());
    }
    Ok(())
}

#[test]
fn img_1_two_band_rows_page_frames() -> TestResult {
    // RGBA16 at 65,535 wide: one row is 524,280 bytes (0x0007_FFF8), so a band holds one row and a
    // two-row page has two bands, each a `Rows` frame of that length.
    let document = Document {
        metadata: Vec::new(),
        pages: vec![Page {
            width: 65_535,
            height: 2,
            layout: Layout::Rgba16,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: common::pattern(1_048_560, 1),
            }],
        }],
    };
    let bytes = serialise(&document)?;
    // Begin 16 + header 36 + FrameStart 12 + two Rows of (8 + 524,280) + End 8.
    assert_eq!(bytes.len(), 1_048_648);
    assert_eq!(
        common::frame_list(&bytes)?,
        vec![
            (0x0001, 8),
            (0x0101, 28),
            (0x0103, 4),
            (0x0104, 524_280),
            (0x0104, 524_280),
            (0x0002, 0),
        ]
    );
    Ok(())
}

#[test]
fn img_1_accepted_bytes_are_canonical() -> TestResult {
    // Hand-built: a two-band RGBA16 page carrying one golden entry of every meta kind, then a
    // one-pixel Gray8 page.
    let mut bytes = common::begin();
    bytes.extend(common::header(&Hdr {
        metas: 7,
        pages: 2,
        ..Hdr::new(65_535, 2, 6)
    }));
    for meta in GOLDEN_META {
        bytes.extend_from_slice(meta);
    }
    bytes.extend(common::frame_start(0));
    bytes.extend(common::rows(&common::pattern(524_280, 1)));
    bytes.extend(common::rows(&common::pattern(524_280, 2)));
    bytes.extend(common::header(&Hdr {
        pages: 0,
        ..Hdr::new(1, 1, 3)
    }));
    bytes.extend(common::frame_start(0));
    bytes.extend(common::rows(&[0x55]));
    bytes.extend(common::end());

    let document = parse(&bytes)?;
    assert_eq!(document.metadata.len(), 7);
    assert_eq!(document.pages.len(), 2);
    assert_eq!(serialise(&document)?, bytes);
    Ok(())
}
