//! RES-1 and RES-2 (ADR-0003 decisions 1, 3 and 10): a subset of the PNG size ladder, measured through the real decoder,
//! verifier and encoder. Every row must be disarmed, every VM's usage must be read, the verifier's memory is one constant
//! no larger than 1 MiB, and the decoder's and the encoder's memory do not move when only the height doubles. The rows
//! are the ladder's own, selected by name, so a missing row is a failure and never a silent skip. The rows are the
//! encode-reference shapes (stored alpha8, pass 1f); the resource figures do not depend on the content.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the fixtures are the test's own pictures, sized by the test"
)]

use opencdr_host::testkit::TestResult;
use opencdr_host::testkit::ladder::{Case, Measurement, measure, png_host, png_ladder};

/// The ladder rows the RES-1 subset names: the smallest picture, a medium one, the height and width pairs, one
/// interlaced, one very wide and one very tall.
const SUBSET: [&str; 8] = [
    "size-8x8-rgba8-alpha8",
    "layout-256x256-rgba8-alpha8",
    "size-1024x1024-rgba8-alpha8",
    "pair-1024x2048-rgba8-alpha8",
    "pair-2048x1024-rgba8-alpha8",
    "adam7-256x256-rgba8-alpha8",
    "wide-65535x16-rgba8-alpha8",
    "tall-16x65535-rgba8-alpha8",
];

/// The ladder row called `name`.
fn row(name: &str) -> Result<Case, String> {
    png_ladder()
        .into_iter()
        .find(|case| case.name == name)
        .ok_or_else(|| format!("the ladder has no row {name}"))
}

#[test]
fn res_1_the_ladder_subset_disarms_and_reports_every_vms_usage() -> TestResult {
    let host = png_host()?;
    let mut measured: Vec<Measurement> = Vec::new();
    for name in SUBSET {
        measured.push(measure(&host, &row(name)?)?);
    }
    for m in &measured {
        let figures = [
            m.decoder.memory_bytes,
            m.decoder.fuel,
            m.verifier.memory_bytes,
            m.verifier.fuel,
            m.encoder.memory_bytes,
            m.encoder.fuel,
            m.ir_bytes,
        ];
        if figures.contains(&0) {
            return Err(format!("{}: a usage figure is zero: {m:?}", m.case.name));
        }
    }
    // The verifier's memory is its declared 1 MiB class, and the same figure on every row.
    let fixed = measured[0].verifier.memory_bytes;
    if fixed > 1 << 20 {
        return Err(format!(
            "the verifier's memory is {fixed} bytes, above 1 MiB"
        ));
    }
    if let Some(m) = measured.iter().find(|m| m.verifier.memory_bytes != fixed) {
        return Err(format!(
            "{}: the verifier's memory is {} bytes, not the {fixed} of the first row",
            m.case.name, m.verifier.memory_bytes
        ));
    }
    Ok(())
}

#[test]
fn res_2_decoder_and_encoder_memory_do_not_move_when_only_the_height_doubles() -> TestResult {
    let host = png_host()?;
    let short = measure(&host, &row("size-1024x1024-rgba8-alpha8")?)?;
    let tall = measure(&host, &row("pair-1024x2048-rgba8-alpha8")?)?;
    if short.decoder.memory_bytes != tall.decoder.memory_bytes {
        return Err(format!(
            "the decoder's memory moves with the height: {} bytes at 1024 high, {} at 2048",
            short.decoder.memory_bytes, tall.decoder.memory_bytes
        ));
    }
    if short.encoder.memory_bytes != tall.encoder.memory_bytes {
        return Err(format!(
            "the encoder's memory moves with the height: {} bytes at 1024 high, {} at 2048",
            short.encoder.memory_bytes, tall.encoder.memory_bytes
        ));
    }
    if tall.ir_bytes <= short.ir_bytes {
        return Err("the IR does not grow with the height, so the pair is not a pair".to_owned());
    }
    Ok(())
}
