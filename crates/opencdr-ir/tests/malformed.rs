//! WALL-1 and IMG-14: a stream that is not the canonical form of a document is a typed refusal, and
//! its text never echoes the input. Every malformed shape is built on purpose from raw frames.

mod common;

use std::error::Error;

use opencdr_ir::{
    AnimFrame, ColorSpace, Document, IrError, Layout, MetaEntry, MetaField, MetaValue, Page,
    TAG_BEGIN, TAG_END, TAG_FRAME_START, TAG_HEADER, TAG_META, TAG_ROWS, parse, serialise,
};

use common::{Hdr, SECRET, begin, end, frame_start, header, meta, raw, rows, text_meta};

type TestResult = Result<(), Box<dyn Error>>;

/// Each malformed stream with the one refusal the grammar must give for it.
fn malformed_cases() -> Vec<(&'static str, Vec<u8>, IrError)> {
    let one_pixel = || Hdr::new(1, 1, 1);
    vec![
        (
            "unknown frame tag",
            [begin(), raw(0x0105, SECRET), end()].concat(),
            IrError::UnknownTag,
        ),
        (
            "unknown frame tag with a lying 0xFFFFFFFF body length",
            [
                begin(),
                vec![0x05, 0x01, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF],
            ]
            .concat(),
            IrError::UnknownTag,
        ),
        (
            "unsupported IR version",
            [raw(TAG_BEGIN, &common::begin_body(*b"OCIR", 2, 1)), end()].concat(),
            IrError::UnsupportedVersion,
        ),
        (
            "wrong magic",
            [raw(TAG_BEGIN, &common::begin_body(*b"OCIS", 1, 1)), end()].concat(),
            IrError::BadMagic,
        ),
        (
            "unsupported IR kind",
            [raw(TAG_BEGIN, &common::begin_body(*b"OCIR", 1, 2)), end()].concat(),
            IrError::UnsupportedKind,
        ),
        (
            "Begin body too short",
            [raw(TAG_BEGIN, &[1, 2, 3])].concat(),
            IrError::BodyLength {
                tag: TAG_BEGIN,
                expected: 8,
                found: 3,
            },
        ),
        (
            "unknown layout code",
            [begin(), header(&Hdr::new(1, 1, 9)), end()].concat(),
            IrError::UnknownLayout,
        ),
        (
            "reserved colour space",
            [
                begin(),
                header(&Hdr {
                    color_space: 3,
                    ..one_pixel()
                }),
                end(),
            ]
            .concat(),
            IrError::ReservedColourSpace,
        ),
        (
            "unknown colour space",
            [
                begin(),
                header(&Hdr {
                    color_space: 9,
                    ..one_pixel()
                }),
                end(),
            ]
            .concat(),
            IrError::UnknownColourSpace,
        ),
        (
            "zero width",
            [
                begin(),
                header(&Hdr {
                    frames: 0,
                    ..Hdr::new(0, 1, 1)
                }),
                end(),
            ]
            .concat(),
            IrError::ZeroGeometry,
        ),
        (
            "first header declares no pages",
            [
                begin(),
                header(&Hdr {
                    frames: 0,
                    pages: 0,
                    ..one_pixel()
                }),
                end(),
            ]
            .concat(),
            IrError::NoPages,
        ),
        (
            "unknown metadata field",
            [
                begin(),
                header(&Hdr {
                    metas: 1,
                    ..one_pixel()
                }),
                meta(15, &[1, 0, 0, 0]),
                end(),
            ]
            .concat(),
            IrError::UnknownMetaField,
        ),
        (
            "metadata out of order",
            [
                begin(),
                header(&Hdr {
                    metas: 2,
                    ..one_pixel()
                }),
                text_meta(4, b"a"),
                text_meta(1, b"b"),
                end(),
            ]
            .concat(),
            IrError::MetaOrder,
        ),
        (
            "text length disagrees with its body",
            [
                begin(),
                header(&Hdr {
                    metas: 1,
                    ..one_pixel()
                }),
                raw(TAG_META, &[1, 0, 5, 0]),
                end(),
            ]
            .concat(),
            IrError::TextLength,
        ),
        (
            "fixed metadata body too long",
            [
                begin(),
                header(&Hdr {
                    metas: 1,
                    ..one_pixel()
                }),
                meta(11, &[1, 0, 0, 0, 9]),
                end(),
            ]
            .concat(),
            IrError::BodyLength {
                tag: TAG_META,
                expected: 6,
                found: 7,
            },
        ),
        (
            "later header declares a page count",
            [
                begin(),
                header(&Hdr {
                    pages: 2,
                    ..one_pixel()
                }),
                frame_start(0),
                rows(&[1, 2, 3]),
                header(&one_pixel()),
                frame_start(0),
                rows(&[4, 5, 6]),
                end(),
            ]
            .concat(),
            IrError::NonCanonicalCount,
        ),
        (
            "rows one byte short of the geometry",
            [
                begin(),
                header(&one_pixel()),
                frame_start(0),
                rows(b"SE"),
                end(),
            ]
            .concat(),
            IrError::BodyLength {
                tag: TAG_ROWS,
                expected: 3,
                found: 2,
            },
        ),
        (
            "rows before their frame start",
            [begin(), header(&one_pixel()), rows(&[1, 2, 3]), end()].concat(),
            IrError::UnexpectedFrame { tag: TAG_ROWS },
        ),
        (
            "frame count larger than the frames present",
            [
                begin(),
                header(&Hdr {
                    frames: 2,
                    ..one_pixel()
                }),
                frame_start(0),
                rows(&[1, 2, 3]),
                end(),
            ]
            .concat(),
            IrError::UnexpectedFrame { tag: TAG_END },
        ),
        (
            "trailing bytes after End",
            [
                begin(),
                header(&one_pixel()),
                frame_start(0),
                rows(&[1, 2, 3]),
                end(),
                SECRET.to_vec(),
            ]
            .concat(),
            IrError::TrailingBytes,
        ),
        (
            "frame start body too long",
            [
                begin(),
                header(&one_pixel()),
                raw(TAG_FRAME_START, &[0, 0, 0, 0, 9]),
                rows(&[1, 2, 3]),
                end(),
            ]
            .concat(),
            IrError::BodyLength {
                tag: TAG_FRAME_START,
                expected: 4,
                found: 5,
            },
        ),
        (
            "End with a body",
            [
                begin(),
                header(&one_pixel()),
                frame_start(0),
                rows(&[1, 2, 3]),
                raw(TAG_END, &[0]),
            ]
            .concat(),
            IrError::BodyLength {
                tag: TAG_END,
                expected: 0,
                found: 1,
            },
        ),
        (
            "header before Begin",
            [header(&one_pixel()), end()].concat(),
            IrError::UnexpectedFrame { tag: TAG_HEADER },
        ),
    ]
}

/// A valid two-page document with metadata, used to cut at every byte.
fn valid_document() -> Result<Document, Box<dyn Error>> {
    Ok(Document {
        metadata: vec![MetaEntry::new(
            MetaField::Description,
            MetaValue::Text(b"hello".to_vec()),
        )?],
        pages: vec![
            Page {
                width: 1,
                height: 1,
                layout: Layout::Rgb8,
                color_space: ColorSpace::Srgb,
                loop_count: 0,
                frames: vec![AnimFrame {
                    delay_ms: 0,
                    samples: vec![1, 2, 3],
                }],
            },
            Page {
                width: 2,
                height: 1,
                layout: Layout::Gray8,
                color_space: ColorSpace::DisplayP3,
                loop_count: 0,
                frames: vec![AnimFrame {
                    delay_ms: 5,
                    samples: vec![9, 9],
                }],
            },
        ],
    })
}

#[test]
fn wall_1_every_proper_prefix_is_truncated() -> TestResult {
    let bytes = serialise(&valid_document()?)?;
    assert_eq!(parse(&bytes)?, valid_document()?);
    for cut in 0..bytes.len() {
        let prefix = bytes.get(..cut).ok_or("prefix range")?;
        assert_eq!(
            parse(prefix).err(),
            Some(IrError::Truncated),
            "a stream cut after {cut} bytes"
        );
    }
    Ok(())
}

#[test]
fn wall_1_malformed_shapes_are_typed_errors() -> TestResult {
    for (name, bytes, expected) in malformed_cases() {
        assert_eq!(parse(&bytes).err(), Some(expected), "case: {name}");
    }
    Ok(())
}

#[test]
fn wall_1_error_text_carries_no_input_bytes() -> TestResult {
    for (name, bytes, _) in malformed_cases() {
        let error = parse(&bytes).err().ok_or(name)?;
        let text = error.to_string();
        assert!(
            !text.contains("SECRET") && !text.contains("PAYLOAD"),
            "case {name} echoes input bytes: {text}"
        );
    }
    Ok(())
}

#[test]
fn img_14_lying_counts_end_as_truncation() -> TestResult {
    // Each count is 2^32 - 1 and nothing backs it. The reader fails on the first missing frame and
    // sizes no buffer from the count, so the refusal is immediate and the memory stays flat.
    let lying_frames = [
        begin(),
        header(&Hdr {
            frames: u32::MAX,
            ..Hdr::new(1, 1, 1)
        }),
    ]
    .concat();
    assert_eq!(parse(&lying_frames).err(), Some(IrError::Truncated));

    let lying_pages = [
        begin(),
        header(&Hdr {
            frames: 0,
            pages: u32::MAX,
            ..Hdr::new(1, 1, 1)
        }),
    ]
    .concat();
    assert_eq!(parse(&lying_pages).err(), Some(IrError::Truncated));

    // A FrameStart whose body_len is 2^32 - 1 with nothing behind it.
    let lying_length = [
        begin(),
        header(&Hdr::new(1, 1, 1)),
        vec![3, 1, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF],
    ]
    .concat();
    assert_eq!(parse(&lying_length).err(), Some(IrError::Truncated));
    Ok(())
}
