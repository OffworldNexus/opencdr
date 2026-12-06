//! IMG-9 (channels, colour space and depth come out as requested): the 16-bit PNG writer, proved by an
//! independent reader that keeps 16 bits (ADR-0002 decision 7). One test per 16-bit layout, so the result is
//! reported per layout. Also the colour-space and metadata refusals, which must never be a silent drop.

mod common;

use common::walk::png_chunks;
use common::{TestResult, ensure, ir_gen, oracle, run};
use opencdr_guest_png::EncodeError;
use opencdr_ir::{AnimFrame, ColorSpace, EncoderOptions, Layout, MetaEntry, MetaField, MetaValue};

/// Encodes one 16-bit still and checks that every decoded sample equals the IR's (after the byte swap PNG's
/// big-endian samples need). Prints nothing; a failure names the layout.
fn sixteen_bit_exact(layout: Layout, width: u32, height: u32, seed: u64) -> TestResult {
    let mut rng = ir_gen::Rng::new(seed);
    let samples = ir_gen::samples(&mut rng, width, height, layout)?;
    let frame = AnimFrame {
        delay_ms: 0,
        samples: samples.clone(),
    };
    let stream = ir_gen::stream(&ir_gen::single(layout, width, height, vec![frame], 0))?;
    let out =
        run::run(run::plain(), &stream).map_err(|e| format!("encode status {}", e.status()))?;
    let decoded = oracle::decode(&out)?;
    ensure(
        decoded.bit_depth == opencdr_testkit::png::BitDepth::Sixteen,
        format!("{layout:?}: the stored bit depth is not 16"),
    )?;
    let pixels = decoded.frames.first().ok_or("no frame")?.pixels.clone();
    ensure(
        pixels == oracle::swap_pairs(&samples),
        format!("{layout:?}: decoded samples differ from the IR's"),
    )
}

#[test]
fn img_9_16bit_gray_decodes_exactly() -> TestResult {
    sixteen_bit_exact(Layout::Gray16, 300, 200, 0x9001)
}

#[test]
fn img_9_16bit_gray_alpha_decodes_exactly() -> TestResult {
    sixteen_bit_exact(Layout::GrayAlpha16, 300, 200, 0x9002)
}

#[test]
fn img_9_16bit_rgb_decodes_exactly() -> TestResult {
    sixteen_bit_exact(Layout::Rgb16, 300, 200, 0x9003)
}

#[test]
fn img_9_16bit_rgba_decodes_exactly() -> TestResult {
    sixteen_bit_exact(Layout::Rgba16, 300, 200, 0x9004)
}

#[test]
fn img_9_16bit_multi_band_rgba_decodes_exactly() -> TestResult {
    // 8,000 bytes a row: 65 rows a band, so five bands.
    sixteen_bit_exact(Layout::Rgba16, 1000, 300, 0x9005)
}

#[test]
fn img_9_display_p3_is_output_not_available_until_the_colour_epic() -> TestResult {
    let mut rng = ir_gen::Rng::new(0x9010);
    let samples = ir_gen::samples(&mut rng, 4, 4, Layout::Rgb8)?;
    let frame = AnimFrame {
        delay_ms: 0,
        samples,
    };
    let mut document = ir_gen::single(Layout::Rgb8, 4, 4, vec![frame], 0);
    for page in &mut document.pages {
        page.color_space = ColorSpace::DisplayP3;
    }
    let stream = ir_gen::stream(&document)?;
    ensure(
        run::run(run::plain(), &stream) == Err(EncodeError::OutputNotAvailable),
        "Display P3 must be status 1, never an untagged file",
    )
}

#[test]
fn img_9_requested_metadata_without_a_generator_is_output_not_available() -> TestResult {
    let mut rng = ir_gen::Rng::new(0x9020);
    let samples = ir_gen::samples(&mut rng, 4, 4, Layout::Rgb8)?;
    let frame = AnimFrame {
        delay_ms: 0,
        samples,
    };
    let mut document = ir_gen::single(Layout::Rgb8, 4, 4, vec![frame], 0);
    document.metadata = vec![
        MetaEntry::new(MetaField::CameraMake, MetaValue::Text(b"Example".to_vec()))
            .map_err(|e| format!("{e:?}"))?,
    ];
    let stream = ir_gen::stream(&document)?;
    ensure(
        run::run(EncoderOptions::new(false, true), &stream) == Err(EncodeError::OutputNotAvailable),
        "write metadata with no generator must be status 1",
    )?;
    let out = run::run(EncoderOptions::new(false, false), &stream)
        .map_err(|e| format!("encode status {}", e.status()))?;
    let chunks = png_chunks(&out)?;
    ensure(
        chunks.iter().all(|chunk| &chunk.ty != b"eXIf"),
        "metadata that was not requested must not be written",
    )
}
