//! IMG-1: a document the canonical writer produces reads back to the same value and the same bytes,
//! and those bytes are the wire form that ADR-0002 and `proofs/OpenCDR/IR/Wire.lean` fix.

mod common;

use std::error::Error;

use opencdr_ir::{
    AnimFrame, ColorSpace, Document, Frame, Geometry, IrError, Layout, MetaEntry, MetaField,
    MetaValue, Page, parse, serialise,
};

use common::{pattern, sample_len};

type TestResult = Result<(), Box<dyn Error>>;

fn still(
    width: u32,
    height: u32,
    layout: Layout,
    color_space: ColorSpace,
) -> Result<Page, Box<dyn Error>> {
    let samples = pattern(sample_len(width, height, layout)?, 7);
    Ok(Page {
        width,
        height,
        layout,
        color_space,
        loop_count: 0,
        frames: vec![AnimFrame {
            delay_ms: 0,
            samples,
        }],
    })
}

fn assert_round_trip(document: &Document) -> TestResult {
    let bytes = serialise(document)?;
    let parsed = parse(&bytes)?;
    assert_eq!(&parsed, document);
    assert_eq!(serialise(&parsed)?, bytes);
    Ok(())
}

#[test]
fn img_1_roundtrip_every_layout() -> TestResult {
    let layouts = [
        Layout::Rgb8,
        Layout::Rgba8,
        Layout::Gray8,
        Layout::GrayAlpha8,
        Layout::Rgb16,
        Layout::Rgba16,
        Layout::Gray16,
        Layout::GrayAlpha16,
    ];
    for (index, layout) in layouts.into_iter().enumerate() {
        let color_space = if index % 2 == 0 {
            ColorSpace::Srgb
        } else {
            ColorSpace::DisplayP3
        };
        // A 65,535-pixel row needs more than one band for the 8-bit RGB rows and one per row for
        // the deepest layout, so every layout is exercised across band boundaries.
        let document = Document {
            metadata: Vec::new(),
            pages: vec![still(65_535, 3, layout, color_space)?],
        };
        assert_round_trip(&document)?;
    }
    Ok(())
}

#[test]
fn img_1_roundtrip_pages_animation_and_metadata() -> TestResult {
    let metadata = vec![
        MetaEntry::new(
            MetaField::CameraMake,
            MetaValue::Text(b"Acme Optics".to_vec()),
        )?,
        MetaEntry::new(MetaField::CameraModel, MetaValue::Text(b"Model 9".to_vec()))?,
        MetaEntry::new(
            MetaField::LensModel,
            MetaValue::Text(b"24-70 f/2.8".to_vec()),
        )?,
        MetaEntry::new(MetaField::Artist, MetaValue::Text(b"Ada".to_vec()))?,
        MetaEntry::new(MetaField::Copyright, MetaValue::Text(b"(c) 2026".to_vec()))?,
        MetaEntry::new(
            MetaField::Description,
            MetaValue::Text(b"A test picture".to_vec()),
        )?,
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
        MetaEntry::new(
            MetaField::FNumber,
            MetaValue::Rational {
                numerator: 28,
                denominator: 10,
            },
        )?,
        MetaEntry::new(MetaField::Iso, MetaValue::Count(400))?,
        MetaEntry::new(
            MetaField::FocalLength,
            MetaValue::Rational {
                numerator: 50,
                denominator: 1,
            },
        )?,
        MetaEntry::new(
            MetaField::GpsPosition,
            MetaValue::Gps {
                lat_e7: -338_688_000,
                lon_e7: 151_209_300,
            },
        )?,
        MetaEntry::new(MetaField::GpsAltitudeMm, MetaValue::Altitude(-12_000))?,
    ];
    let animation = Page {
        width: 4,
        height: 2,
        layout: Layout::Rgba8,
        color_space: ColorSpace::Srgb,
        loop_count: 3,
        frames: vec![
            AnimFrame {
                delay_ms: 40,
                samples: pattern(sample_len(4, 2, Layout::Rgba8)?, 1),
            },
            AnimFrame {
                delay_ms: 655_350,
                samples: pattern(sample_len(4, 2, Layout::Rgba8)?, 2),
            },
        ],
    };
    let document = Document {
        metadata,
        pages: vec![
            animation,
            still(7, 5, Layout::Gray16, ColorSpace::DisplayP3)?,
        ],
    };
    assert_round_trip(&document)
}

#[test]
fn img_1_serialise_refuses_what_parse_cannot_read() -> TestResult {
    let empty = Document {
        metadata: Vec::new(),
        pages: Vec::new(),
    };
    assert_eq!(serialise(&empty).err(), Some(IrError::NoPages));

    let unordered = Document {
        metadata: vec![
            MetaEntry::new(MetaField::Artist, MetaValue::Text(b"a".to_vec()))?,
            MetaEntry::new(MetaField::CameraMake, MetaValue::Text(b"b".to_vec()))?,
        ],
        pages: vec![still(1, 1, Layout::Rgb8, ColorSpace::Srgb)?],
    };
    assert_eq!(serialise(&unordered).err(), Some(IrError::MetaOrder));

    let zero_width = Document {
        metadata: Vec::new(),
        pages: vec![Page {
            width: 0,
            height: 1,
            layout: Layout::Rgb8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: Vec::new(),
        }],
    };
    assert_eq!(serialise(&zero_width).err(), Some(IrError::ZeroGeometry));

    let short_samples = Document {
        metadata: Vec::new(),
        pages: vec![Page {
            width: 1,
            height: 1,
            layout: Layout::Rgb8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: vec![0; 2],
            }],
        }],
    };
    assert_eq!(
        serialise(&short_samples).err(),
        Some(IrError::SamplesLength)
    );

    let long_text = Document {
        metadata: vec![MetaEntry::new(
            MetaField::Description,
            MetaValue::Text(vec![b'a'; 65_536]),
        )?],
        pages: vec![still(1, 1, Layout::Rgb8, ColorSpace::Srgb)?],
    };
    assert_eq!(serialise(&long_text).err(), Some(IrError::TooLarge));

    assert_eq!(
        MetaEntry::new(MetaField::Iso, MetaValue::Altitude(1)).err(),
        Some(IrError::MetaKindMismatch)
    );
    Ok(())
}

#[test]
fn img_1_wire_bytes_match_the_spec() -> TestResult {
    assert_eq!(
        common::encode(&Frame::Begin)?,
        vec![1, 0, 0, 0, 8, 0, 0, 0, b'O', b'C', b'I', b'R', 1, 0, 1, 0]
    );
    assert_eq!(common::encode(&Frame::End)?, vec![2, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(
        common::encode(&Frame::FrameStart {
            delay_ms: 0x0102_0304
        })?,
        vec![3, 1, 0, 0, 4, 0, 0, 0, 4, 3, 2, 1]
    );
    // width 1, height 2, RGB8, sRGB, 3 frames, loop 0, no metadata, 1 page.
    let header = opencdr_ir::ImageHeader {
        width: 1,
        height: 2,
        layout: Layout::Rgb8,
        color_space: ColorSpace::Srgb,
        frame_count: 3,
        loop_count: 0,
        meta_count: 0,
        page_count: 1,
    };
    assert_eq!(
        common::encode(&Frame::Header(header))?,
        vec![
            1, 1, 0, 0, 28, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 1, 0, 1, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 1, 0, 0, 0
        ]
    );
    // UtcOffset -300 minutes is 0xFED4 as i16, little-endian.
    let offset = MetaEntry::new(MetaField::CaptureUtcOffset, MetaValue::UtcOffset(-300))?;
    assert_eq!(
        common::encode(&Frame::Meta(offset))?,
        vec![2, 1, 0, 0, 4, 0, 0, 0, 8, 0, 212, 254]
    );
    assert_eq!(
        common::encode(&Frame::Rows(&[7, 8, 9]))?,
        vec![4, 1, 0, 0, 3, 0, 0, 0, 7, 8, 9]
    );
    Ok(())
}

#[test]
fn img_1_band_geometry_follows_the_spec_formula() -> TestResult {
    // RGBA8 at 1000 wide: 4,000 bytes a row, so 524,288 / 4,000 = 131 rows a band, 8 bands, the last
    // holding the remaining 83 rows.
    let geometry = Geometry::new(1000, 1000, Layout::Rgba8)?;
    assert_eq!(geometry.band_count(), 8);
    assert_eq!(geometry.band_len(0), Some(524_000));
    assert_eq!(geometry.band_len(7), Some(332_000));
    assert_eq!(geometry.band_len(8), None);
    assert_eq!(geometry.sample_bytes()?, 4_000_000);
    // A row of 524,280 bytes is wider than one band's share, so each band is one row.
    let wide = Geometry::new(65_535, 2, Layout::Rgba16)?;
    assert_eq!(wide.band_count(), 2);
    assert_eq!(wide.band_len(0), Some(524_280));
    Ok(())
}
