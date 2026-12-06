//! WALL-1 (the encoder never breaks on what the verifier admits): the deterministic smoke run of the libFuzzer
//! target `fuzz/fuzz_targets/encode_png.rs`. The same generator and the same check run here on 2,000 fixed seeds,
//! so `make` runs them on stable Rust without cargo-fuzz. Valid IR only: every case must encode with status 0,
//! and the output must decode with the independent reader to the IR's samples.

mod common;

use common::{TestResult, ensure, ir_gen, oracle, run};

/// The number of fixed seeds. The libFuzzer target explores beyond them.
const CASES: u64 = 2_000;

#[test]
fn wall_1_encode_png_fuzz_smoke() -> TestResult {
    let mut checked = 0_u64;
    for seed in 0..CASES {
        let mut rng = ir_gen::Rng::new(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        // One case in sixteen is wide enough for several bands; the rest are small.
        let max_side = if rng.below(16) == 0 { 300 } else { 24 };
        let document = ir_gen::document(&mut rng, max_side, 4)?;
        let stream = ir_gen::stream(&document)?;
        let out = run::run(run::plain(), &stream)
            .map_err(|e| format!("seed {seed}: status {} for valid IR", e.status()))?;
        let page = document.pages.first().ok_or("the document has no page")?;
        let decoded = oracle::decode(&out).map_err(|e| format!("seed {seed}: {e}"))?;
        ensure(
            decoded.width == page.width && decoded.height == page.height,
            format!("seed {seed}: the decoded size differs"),
        )?;
        ensure(
            decoded.frames.len() == page.frames.len(),
            format!("seed {seed}: the decoded frame count differs"),
        )?;
        ensure(
            (decoded.animation.is_some()) == (page.frames.len() > 1),
            format!("seed {seed}: a still and an animation are told apart wrongly"),
        )?;
        for (frame, expected) in decoded.frames.iter().zip(page.frames.iter()) {
            let want = if page.layout.sample_bits() == 16 {
                oracle::swap_pairs(&expected.samples)
            } else {
                expected.samples.clone()
            };
            ensure(
                frame.pixels == want,
                format!("seed {seed}: the decoded pixels differ"),
            )?;
        }
        checked += 1;
    }
    ensure(checked == CASES, "not every case was checked")
}
