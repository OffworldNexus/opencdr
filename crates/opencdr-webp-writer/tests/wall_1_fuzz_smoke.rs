//! WALL-1 (the encoder never breaks on what the verifier admits): the deterministic smoke run of the fuzz target the WebP
//! guest will get in pass B. The same single-still generator runs here on 2,000 fixed seeds, so `make` runs them on stable
//! Rust without cargo-fuzz. Every case is valid IR and must encode with status 0; a lossless case must decode to its
//! samples, and a lossy one at its size; then every output is read back by libwebp (Pillow) in one `uv` run.

mod common;

use common::{
    Case, Layout, QUALITY, TestResult, encode_document, ensure, ir_gen, oracle_check, still_doc,
    webp,
};

/// The number of fixed seeds. The libFuzzer target explores beyond them.
const CASES: u64 = 2_000;

#[test]
fn wall_1_encode_webp_fuzz_smoke_2000_seeds() -> TestResult {
    let mut cases = Vec::new();
    for seed in 0..CASES {
        let mut rng = ir_gen::Rng::new(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        // One case in sixteen is wide enough for several bands; the rest are small.
        let max_side = if rng.below(16) == 0 { 300 } else { 24 };
        let layout = if rng.below(2) == 0 {
            Layout::Rgb8
        } else {
            Layout::Rgba8
        };
        let lossless = rng.below(2) == 0;
        let width = u32::try_from(rng.below(max_side).saturating_add(1))?;
        let height = u32::try_from(rng.below(max_side).saturating_add(1))?;
        let samples = ir_gen::samples(&mut rng, width, height, layout)?;
        let document = still_doc(layout, width, height, samples.clone());
        let webp = encode_document(&document, QUALITY, lossless)
            .map_err(|error| format!("seed {seed}: {error} for valid IR"))?;
        let decoded = webp::decode(&webp).map_err(|error| format!("seed {seed}: {error}"))?;
        ensure(
            (decoded.width, decoded.height) == (width, height),
            format!("seed {seed}: decoded {}x{}", decoded.width, decoded.height),
        )?;
        if lossless {
            ensure(
                decoded.samples == samples,
                format!("seed {seed}: the lossless decode differs from the IR"),
            )?;
            cases.push(Case::Exact {
                webp,
                width,
                height,
                channels: common::channels_of(layout),
                samples,
            });
        } else {
            cases.push(Case::Decodes {
                webp,
                width,
                height,
            });
        }
    }
    oracle_check("wall_1_fuzz", &cases)
}
