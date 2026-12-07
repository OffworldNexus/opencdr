//! RES-3 (every limit is a clean stop): a page that would pass the classic TIFF ceiling, or the held compressed bytes of
//! one page, is refused with status `2` (`output-bytes-exceeded`) before the output could exceed it, and the writer keeps
//! nothing across the refusal. The uncompressed page of the largest classic size is refused before any row is read.

mod common;

use common::{
    Compression, Document, EncodeError, EncoderOptions, PageSpec, TestResult, TiffWriter,
    WriteError, WriterLimits, assert_reads_back, encode, ensure, ir_gen, serve, write_pages,
};
use opencdr_ir::{AnimFrame, ColorSpace, Layout, Page};
use opencdr_tiff_writer::HOLD_MAX;

/// A one-page Gray8 document of `side × side` pseudo-random samples: incompressible, so its compressed size is its raw
/// size plus the Deflate overhead. The samples come from a fixed linear congruence, so the test is reproducible.
fn noise_document(side: u32) -> Document {
    let mut state = 0x9E37_79B9_u32;
    let count = u64::from(side)
        .checked_mul(u64::from(side))
        .and_then(|pixels| usize::try_from(pixels).ok())
        .unwrap_or(0);
    let samples: Vec<u8> = (0..count)
        .map(|_| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            u8::try_from((state >> 16) & 0xFF).unwrap_or(0)
        })
        .collect();
    Document {
        metadata: Vec::new(),
        pages: vec![Page {
            width: side,
            height: side,
            layout: Layout::Gray8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples,
            }],
        }],
    }
}

#[test]
fn res_3_uncompressed_65535_square_gray8_is_refused_before_any_row_is_read() -> TestResult {
    let mut sink_bytes = 0_usize;
    let refused = {
        let mut writer = TiffWriter::new(
            |bytes: &[u8]| {
                sink_bytes = sink_bytes.saturating_add(bytes.len());
                Ok(())
            },
            WriterLimits::default(),
        );
        writer.begin_page(
            PageSpec {
                width: 65_535,
                height: 65_535,
                channels: 1,
                bits: 8,
            },
            Compression::None,
            false,
        )
    };
    ensure(
        refused == Err(WriteError::OutputBytesExceeded),
        format!("a 4 GiB raw page must be refused with status 2, got {refused:?}"),
    )?;
    ensure(sink_bytes == 0, "nothing may be written before the refusal")?;
    ensure(
        WriteError::OutputBytesExceeded.status() == 2,
        "the ceiling refusal must be encoder status 2",
    )?;
    ensure(
        EncodeError::from(WriteError::OutputBytesExceeded) == EncodeError::OutputBytesExceeded,
        "the ceiling refusal must reach the encoder as its own status",
    )
}

#[test]
fn res_3_a_deflate_page_crossing_an_injected_ceiling_is_refused_with_status_2() -> TestResult {
    let doc = noise_document(128);
    let tight = WriterLimits {
        ceiling: 19_000,
        ..WriterLimits::default()
    };
    ensure(
        write_pages(&doc, Compression::Deflate, tight) == Err(WriteError::OutputBytesExceeded),
        "a 128x128 noise page must not fit a 19,000-byte ceiling",
    )?;
    let tiff = write_pages(&doc, Compression::Deflate, WriterLimits::default())
        .map_err(|error| format!("the default ceiling refused a small page: {error:?}"))?;
    assert_reads_back(&tiff, &doc)
}

#[test]
fn res_3_a_deflate_page_crossing_an_injected_hold_max_is_refused_with_status_2() -> TestResult {
    let doc = noise_document(128);
    let tight = WriterLimits {
        hold_max: 1_000,
        ..WriterLimits::default()
    };
    ensure(
        write_pages(&doc, Compression::Deflate, tight) == Err(WriteError::OutputBytesExceeded),
        "a compressed strip above the injected hold_max must be refused with status 2",
    )?;
    ensure(
        HOLD_MAX == 2_146_435_071,
        "HOLD_MAX must be 2^31 - 1 MiB - 1",
    )
}

/// The IR-fed encoder over `document`, under `limits`: the stream served as the host serves it, the output collected.
fn encode_under(document: &Document, limits: WriterLimits) -> Result<Vec<u8>, EncodeError> {
    let stream = ir_gen::stream(document).map_err(|_| EncodeError::Internal)?;
    let mut out = Vec::new();
    encode(
        EncoderOptions::new(false, false),
        limits,
        |offset, buf: &mut [u8]| serve(&stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )?;
    Ok(out)
}

#[test]
fn res_3_encode_refuses_the_file_whose_second_page_crosses_an_injected_ceiling() -> TestResult {
    // Page one is a flat 16 x 16 page, a few hundred bytes. Page two is the 128 x 128 noise page, which alone passes a
    // 19,000-byte ceiling (its compressed size plus the 4,096-byte IFD allowance). The ceiling admits page one, and the
    // file is refused when page two would cross it: the IR-fed encoder names that refusal as its own status.
    let mut both = noise_document(128);
    both.pages.insert(
        0,
        Page {
            width: 16,
            height: 16,
            layout: Layout::Gray8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: vec![7; 256],
            }],
        },
    );
    let first_only = Document {
        metadata: Vec::new(),
        pages: both.pages.first().cloned().into_iter().collect(),
    };
    let tight = WriterLimits {
        ceiling: 19_000,
        ..WriterLimits::default()
    };
    ensure(
        encode_under(&first_only, tight).is_ok(),
        "the first page alone must fit the injected ceiling",
    )?;
    ensure(
        encode_under(&both, tight) == Err(EncodeError::OutputBytesExceeded),
        "the second page must cross the injected ceiling and be refused with status 2",
    )?;
    let whole = encode_under(&both, WriterLimits::default())
        .map_err(|error| format!("the default ceiling refused the two pages: {error:?}"))?;
    assert_reads_back(&whole, &both)
}
