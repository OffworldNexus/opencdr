//! IMG-6 (broken input fails cleanly): zero and oversize sides, layouts outside the table, short or extra rows, a frame
//! count the page cannot hold, every truncation of a valid stream, and a colour space the output cannot describe. Each is a
//! typed refusal with its status, never a panic, and the allowed path next to it still writes.

mod common;

use common::{
    Compression, EncodeError, PageSpec, TestResult, TiffWriter, WriteError, WriterLimits,
    assert_reads_back, document, encode_stream, ensure, ir_gen,
};
use opencdr_ir::{
    AnimFrame, ColorSpace, Document, EncoderOptions, Frame, ImageHeader, Layout, Page,
};

/// A stream of `Begin`, `header`, then `frames`, and `End`.
fn stream_with(header: ImageHeader, frames: &[Frame<'_>]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    Frame::Begin
        .encode(&mut out)
        .map_err(|e| format!("{e:?}"))?;
    Frame::Header(header)
        .encode(&mut out)
        .map_err(|e| format!("{e:?}"))?;
    for frame in frames {
        frame.encode(&mut out).map_err(|e| format!("{e:?}"))?;
    }
    Frame::End.encode(&mut out).map_err(|e| format!("{e:?}"))?;
    Ok(out)
}

fn header(width: u32, height: u32, layout: Layout, frame_count: u32) -> ImageHeader {
    ImageHeader {
        width,
        height,
        layout,
        color_space: ColorSpace::Srgb,
        frame_count,
        loop_count: 0,
        meta_count: 0,
        page_count: 1,
    }
}

#[test]
fn img_6_zero_oversize_and_unknown_pages_are_typed_refusals() -> TestResult {
    let sides = [(0_u32, 5_u32), (5, 0), (0, 0), (65_536, 1), (1, 65_536)];
    for (width, height) in sides {
        let mut writer = TiffWriter::new(|_: &[u8]| Ok(()), WriterLimits::default());
        let spec = PageSpec {
            width,
            height,
            channels: 1,
            bits: 8,
        };
        ensure(
            writer.begin_page(spec, Compression::None, false) == Err(WriteError::Spec),
            format!("{width}x{height} is not refused as a spec"),
        )?;
    }
    for (channels, bits) in [(0_u8, 8_u8), (5, 8), (1, 4), (3, 32), (2, 0)] {
        let mut writer = TiffWriter::new(|_: &[u8]| Ok(()), WriterLimits::default());
        let spec = PageSpec {
            width: 3,
            height: 3,
            channels,
            bits,
        };
        ensure(
            writer.begin_page(spec, Compression::Deflate, false) == Err(WriteError::Spec),
            format!("{channels} channels of {bits} bits is not refused"),
        )?;
    }
    let zero_side = stream_with(
        header(0, 5, Layout::Gray8, 1),
        &[Frame::FrameStart { delay_ms: 0 }],
    )?;
    ensure(
        encode_stream(&zero_side) == Err(EncodeError::Internal),
        "a zero-side header must be an encoder fault",
    )
}

#[test]
fn img_6_short_extra_and_missing_rows_are_typed_refusals() -> TestResult {
    for compression in [Compression::None, Compression::Deflate] {
        let mut writer = TiffWriter::new(|_: &[u8]| Ok(()), WriterLimits::default());
        let spec = PageSpec {
            width: 3,
            height: 5,
            channels: 1,
            bits: 8,
        };
        writer
            .begin_page(spec, compression, false)
            .map_err(|e| format!("{e:?}"))?;
        ensure(
            writer.push_rows(&[0; 4]) == Err(WriteError::Rows),
            "a slice that is not whole rows must be refused",
        )?;
        ensure(
            writer.push_rows(&[0; 18]) == Err(WriteError::Rows),
            "rows past the height must be refused",
        )?;
        writer.push_rows(&[0; 6]).map_err(|e| format!("{e:?}"))?;
        ensure(
            writer.end_page() == Err(WriteError::Rows),
            "a page short of its height must be refused at its end",
        )?;
    }
    Ok(())
}

#[test]
fn img_6_a_frame_count_the_page_cannot_hold_is_an_encoder_fault() -> TestResult {
    let rows = [0_u8; 6];
    let two_frames = stream_with(
        header(3, 2, Layout::Gray8, 2),
        &[
            Frame::FrameStart { delay_ms: 0 },
            Frame::Rows(&rows),
            Frame::FrameStart { delay_ms: 0 },
            Frame::Rows(&rows),
        ],
    )?;
    ensure(
        encode_stream(&two_frames) == Err(EncodeError::Internal),
        "an animation frame in a TIFF page must be an encoder fault",
    )
}

#[test]
fn img_6_every_truncation_of_a_valid_stream_is_refused_and_never_panics() -> TestResult {
    let doc = document(Layout::GrayAlpha8, &[(3, 2), (2, 2)], 6_000)?;
    let stream = ir_gen::stream(&doc)?;
    ensure(
        encode_stream(&stream).is_ok(),
        "the untruncated stream must encode",
    )?;
    for cut in 0..stream.len() {
        let prefix = stream.get(..cut).ok_or("the cut is past the stream")?;
        ensure(
            encode_stream(prefix).is_err(),
            format!("a stream cut at {cut} of {} must be refused", stream.len()),
        )?;
    }
    Ok(())
}

#[test]
fn img_6_display_p3_is_output_not_available_and_srgb_still_writes() -> TestResult {
    let p3 = Document {
        metadata: Vec::new(),
        pages: vec![Page {
            width: 2,
            height: 2,
            layout: Layout::Rgb8,
            color_space: ColorSpace::DisplayP3,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: vec![0; 12],
            }],
        }],
    };
    let stream = ir_gen::stream(&p3)?;
    ensure(
        encode_stream(&stream) == Err(EncodeError::OutputNotAvailable),
        "Display P3 must be output-not-available for TIFF",
    )?;
    let srgb = document(Layout::Rgb8, &[(2, 2)], 6_001)?;
    let tiff = common::encode_document(&srgb)?;
    assert_reads_back(&tiff, &srgb)
}

#[test]
fn img_6_an_encoder_request_for_metadata_with_no_metadata_still_writes() -> TestResult {
    // Writing metadata is refused only when the stream carries some; a request with none is an ordinary encode.
    let doc = document(Layout::Gray8, &[(2, 2)], 6_002)?;
    let stream = ir_gen::stream(&doc)?;
    let mut out = Vec::new();
    let written = opencdr_tiff_writer::encode(
        EncoderOptions::new(false, true),
        WriterLimits::default(),
        |offset, buf: &mut [u8]| common::serve(&stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    );
    ensure(
        written.is_ok(),
        "a metadata request with no metadata must encode",
    )?;
    assert_reads_back(&out, &doc)
}
