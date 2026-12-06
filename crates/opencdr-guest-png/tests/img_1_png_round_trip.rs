//! IMG-1 (a clean image out is well-formed and matches its pixels): every still the encoder writes decodes with
//! an independent reader to exactly the IR's samples, for every 8-bit layout, for multi-band images, and for the
//! smallest and widest rows.

mod common;

use common::{TestResult, ensure, ir_gen, oracle, run};
use opencdr_ir::{AnimFrame, Layout};

/// Encodes one still of `layout` and size from `seed`, and checks that the decoded pixels are the IR's.
fn round_trip(layout: Layout, width: u32, height: u32, seed: u64) -> TestResult {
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
        decoded.width == width && decoded.height == height,
        "the decoded size differs from the IR's",
    )?;
    ensure(decoded.animation.is_none(), "a still must not be an APNG")?;
    let pixels = decoded
        .frames
        .first()
        .ok_or("the still has no frame")?
        .pixels
        .clone();
    ensure(
        pixels == samples,
        format!("the decoded pixels differ for layout {layout:?} at {width}x{height}"),
    )
}

#[test]
fn img_1_every_8bit_layout_round_trips() -> TestResult {
    for (seed, layout) in [
        Layout::Rgb8,
        Layout::Rgba8,
        Layout::Gray8,
        Layout::GrayAlpha8,
    ]
    .into_iter()
    .enumerate()
    {
        round_trip(layout, 37, 23, 0x1000 + seed as u64)?;
    }
    Ok(())
}

#[test]
fn img_1_multi_band_images_round_trip() -> TestResult {
    // Bands hold `BAND_BYTES / row` rows: RGB8 1000 wide gives 174 rows a band (five bands), gray8 2000 wide
    // gives 262 (three), RGBA8 300 wide gives 436 (three).
    round_trip(Layout::Rgb8, 1000, 700, 0x2001)?;
    round_trip(Layout::Gray8, 2000, 600, 0x2002)?;
    round_trip(Layout::Rgba8, 300, 900, 0x2003)
}

#[test]
fn img_1_one_by_one_images_round_trip() -> TestResult {
    round_trip(Layout::Gray8, 1, 1, 0x3001)?;
    round_trip(Layout::Rgba8, 1, 1, 0x3002)
}

#[test]
fn img_1_the_widest_row_round_trips() -> TestResult {
    // 65,535 pixels of grey: one row is 65,535 bytes and one band is eight rows.
    round_trip(Layout::Gray8, 65_535, 1, 0x4001)?;
    round_trip(Layout::Gray8, 65_535, 9, 0x4002)
}
