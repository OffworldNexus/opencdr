//! WALL-1 (the encoder never breaks on what the verifier admits): the deterministic smoke run of the libFuzzer target
//! `fuzz/fuzz_targets/encode_jpeg.rs`. The same generator and the same check run here on fixed seeds, so `make` runs them on
//! stable Rust. Every case is valid IR of gray or RGB, at a random size and quality, and must encode with status 0; every
//! output must pass the marker allow-list, and every output is then decoded by Pillow in one `uv` run to the exact size.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the generator's sizes are small counts drawn from a bounded range"
)]

mod common;

use common::*;

/// The number of fixed seeds. The libFuzzer target explores beyond them.
const CASES: u64 = 300;

/// One seeded case: a random gray or RGB page, a random quality, and the encoder's output.
fn case(seed: u64) -> Result<Case, String> {
    let mut rng = ir_gen::Rng::new(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let layout = if rng.below(2) == 0 {
        Layout::Gray8
    } else {
        Layout::Rgb8
    };
    // One case in sixteen is tall or wide enough for several MCU rows; the rest are small.
    let max_side = if rng.below(16) == 0 { 300 } else { 40 };
    let width = u32::try_from(1 + rng.below(max_side)).map_err(|e| format!("{e}"))?;
    let height = u32::try_from(1 + rng.below(max_side)).map_err(|e| format!("{e}"))?;
    let quality = i32::try_from(1 + rng.below(100)).map_err(|e| format!("{e}"))?;
    let samples = ir_gen::samples(&mut rng, width, height, layout)?;
    let stream = ir_gen::stream(&document_of(layout, width, height, samples.clone()))?;
    let jpeg = encode_stream(&stream, quality, EncoderOptions::new(false, false))
        .map_err(|error| format!("seed {seed}: status {} for valid IR", error.status()))?;
    jpeg::check_allow_list(&jpeg).map_err(|message| format!("seed {seed}: {message}"))?;
    let mut case = case_of(jpeg, samples, layout, width, height, 0.0);
    case.edge_limit = 255.0;
    Ok(case)
}

#[test]
fn wall_1_encode_jpeg_fuzz_smoke_fixed_seeds() -> TestResult {
    let mut cases = Vec::new();
    for seed in 0..CASES {
        cases.push(case(seed)?);
    }
    jpeg_oracle::check("wall_1_fuzz", &cases)
}
