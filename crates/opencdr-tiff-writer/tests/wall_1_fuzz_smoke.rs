//! WALL-1 (the encoder never breaks on what the verifier admits): the deterministic smoke run of the libFuzzer target
//! `fuzz/fuzz_targets/encode_tiff.rs`. The same multi-page generator and the same check run here on 2,000 fixed seeds, so
//! `make` runs them on stable Rust without cargo-fuzz. Every case is valid IR and must encode with status 0; every output
//! must walk and inflate to the IR's samples, and every output is then read back by tifffile and Pillow in one `uv` run.

mod common;

use common::{
    TestResult, assert_reads_back, encode_stream, ir_gen, oracle_case, oracle_check, tiff,
};

/// The number of fixed seeds. The libFuzzer target explores beyond them.
const CASES: u64 = 2_000;

#[test]
fn wall_1_encode_tiff_fuzz_smoke_2000_seeds() -> TestResult {
    let mut cases = Vec::new();
    for seed in 0..CASES {
        let mut rng = ir_gen::Rng::new(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        // One case in sixteen is wide enough for several bands; the rest are small.
        let max_side = if rng.below(16) == 0 { 300 } else { 24 };
        let document = tiff::multi_page(&mut rng, max_side, 4)?;
        let stream = ir_gen::stream(&document)?;
        let out = encode_stream(&stream)
            .map_err(|error| format!("seed {seed}: status {} for valid IR", error.status()))?;
        assert_reads_back(&out, &document).map_err(|error| format!("seed {seed}: {error}"))?;
        cases.push(oracle_case(out, &document));
    }
    oracle_check("wall_1_fuzz", &cases)
}
