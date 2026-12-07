//! CVE-3: the reference verifier's fuzz body (`opencdr_ir::vectors::check_stream`, the body of
//! `fuzz/fuzz_targets/verify_reference.rs`) over fixed seeds on stable Rust. A seed that fails here fails in the fuzzer
//! with the same message, and the stream it names is the same, because both call the one body.

use opencdr_ir::vectors::{Rng, check_stream};

/// The number of fixed seeds. Each one is one input of `1..=len` bytes drawn from its own seed.
const SEEDS: u64 = 4_000;

#[test]
fn cve_3_the_reference_passes_the_fuzz_body_over_fixed_seeds() {
    let mut failures = Vec::new();
    let mut accepted = 0_u64;
    for seed in 1..=SEEDS {
        let len = usize::try_from(seed % 400).unwrap_or(0).saturating_add(1);
        match check_stream(&Rng::new(seed).bytes(len)) {
            Ok(true) => accepted = accepted.saturating_add(1),
            Ok(false) => {}
            Err(reason) => failures.push(format!("seed {seed}: {reason}")),
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {SEEDS} seeds break the reference's properties:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(
        accepted > 0,
        "no seed reached the canonical-encoding oracle (T4): the body is vacuous"
    );
}
