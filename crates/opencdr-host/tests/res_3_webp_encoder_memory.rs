//! RES-3 on the real WebP encoder module (#30, slice 1): the encoder VM's peak memory and the fuel it spends, measured over
//! xorshift64 noise (no structure, so the codec takes its full working set; a low-entropy picture takes far less).
//!
//! The asserted bound is a regression guard over the measured figures below, not a model constant. The working set is
//! whole-frame: the pixel buffer, the codec's planes and the output's growth all live in linear memory, which only grows,
//! so it scales with the picture. The model's constants are #33's; this test keeps the measured figures from drifting
//! silently, and a change to a figure is a decision to record. The 512 row is printed and not asserted: a small picture
//! spreads the codec's fixed allocations over few pixels.
//!
//! Peak memory, bytes per pixel, quality 75 (measured on this build):
//!
//! ```text
//!   side layout      mode     bytes     B/px
//!    512 Rgb8        lossy   3801088   14.50
//!    512 Rgb8     lossless   4915200   18.75
//!    512 Rgba8       lossy   4915200   18.75
//!    512 Rgba8    lossless   7405568   28.25
//!   1024 Rgb8        lossy  12976128   12.38
//!   1024 Rgb8     lossless  16842752   16.06
//!   1024 Rgba8       lossy  17039360   16.25
//!   1024 Rgba8    lossless  26411008   25.19
//!   2048 Rgb8        lossy  49479680   11.80
//!   2048 Rgb8     lossless  64159744   15.30
//!   2048 Rgba8       lossy  57999360   13.83
//!   2048 Rgba8    lossless 102039552   24.33
//! ```
//!
//! Fuel is printed per pixel for the same runs: the units of `max_fuel`, the encoder's instructions plus its checked
//! imports' debits. The only fuel assertion is that the 1024 x 1024 lossless runs complete under the shared 2^36 cap that
//! the interim default `max_fuel` is built from.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the test sizes its own pictures and divides by their pixel count, which is never zero"
)]

mod common;

use common::webp::{QUALITY, noise, still, webp_host};
use common::{TestResult, encoder_limits};
use opencdr_host::Host;
use opencdr_ir::{EncoderOptions, Layout};
use opencdr_policy::{Format, Limits};
use opencdr_testkit::ir_gen;

/// The bound on the peak memory per pixel of a 1024 x 1024 or 2048 x 2048 run, in bytes. A regression guard over the
/// measured figures in the module comment, whose worst is RGBA lossless (25.19 and 24.33).
const BYTES_PER_PIXEL_BOUND: f64 = 32.0;

/// The sides measured, in pixels; the bound applies to every side but the first.
const SIDES: [u32; 3] = [512, 1024, 2048];

/// The fuel cap of a measurement run, raised so that every measured run completes. The shared test limits cap fuel at
/// 2^36, which the 2048 x 2048 lossy RGB run exceeds: the measurement reads what the run spends, the cap is not the subject.
const MEASURE_FUEL: u64 = 1 << 44;

/// The shared fuel cap of the interim default `max_fuel`, which the 1024 lossless runs must complete under.
const SHARED_FUEL_CAP: u64 = 1 << 36;

/// One measured run: its shape and what it spent.
struct Run {
    side: u32,
    layout: Layout,
    lossless: bool,
    memory: u64,
    fuel: u64,
}

/// Encodes one `side` x `side` noise still of `layout` under `limits` and returns its peak memory and its fuel, in bytes and
/// fuel units.
fn measure(
    host: &Host,
    layout: Layout,
    side: u32,
    lossless: bool,
    limits: &Limits,
) -> Result<(u64, u64), String> {
    let samples = noise(layout, side, side, 61 + u64::from(side))?;
    let stream = ir_gen::stream(&still(layout, side, side, samples))?;
    host.encode_ir_at(
        Format::Webp,
        QUALITY,
        EncoderOptions::new(lossless, false),
        &stream,
        limits,
    )
    .map(|encoded| (encoded.memory_bytes, encoded.fuel_used))
    .map_err(|rejected| {
        format!(
            "{side}x{side} {layout:?} lossless={lossless}: the encoder run was refused: {:?}",
            rejected.code()
        )
    })
}

/// The mode name of a run.
const fn mode_name(lossless: bool) -> &'static str {
    if lossless { "lossless" } else { "lossy" }
}

/// One table row: the run's shape and `amount` (bytes or fuel units) with its value per pixel.
fn row(run: &Run, amount: u64) -> String {
    let layout = format!("{:?}", run.layout);
    let pixels = f64::from(run.side) * f64::from(run.side);
    format!(
        "  {:>6} {:<6} {:>9} {:>14} {:>9.2}",
        run.side,
        layout,
        mode_name(run.lossless),
        amount,
        amount as f64 / pixels
    )
}

#[test]
fn res_3_the_webp_encoder_peak_memory_and_fuel_are_measured_per_pixel() -> TestResult {
    let host = webp_host()?;
    let measure_limits = Limits {
        max_fuel: Some(MEASURE_FUEL),
        ..encoder_limits(256 << 20, 1 << 30)
    };
    let mut runs = Vec::new();
    for side in SIDES {
        for layout in [Layout::Rgb8, Layout::Rgba8] {
            for lossless in [false, true] {
                let (memory, fuel) = measure(&host, layout, side, lossless, &measure_limits)?;
                runs.push(Run {
                    side,
                    layout,
                    lossless,
                    memory,
                    fuel,
                });
            }
        }
    }
    let header = format!(
        "  {:>6} {:<6} {:>9} {:>14} {:>9}",
        "side", "layout", "mode", "amount", "per px"
    );
    eprintln!(
        "webp encoder peak memory over xorshift64 noise, quality {QUALITY} (bytes; bound {BYTES_PER_PIXEL_BOUND} B/px from 1024):"
    );
    eprintln!("{header}");
    for run in &runs {
        eprintln!("{}", row(run, run.memory));
    }
    eprintln!(
        "webp encoder fuel over the same runs (units of max_fuel: instructions plus checked imports; no bound):"
    );
    eprintln!("{header}");
    for run in &runs {
        eprintln!("{}", row(run, run.fuel));
    }

    // The shared cap: the 1024 lossless runs complete under the interim default's 2^36.
    for layout in [Layout::Rgb8, Layout::Rgba8] {
        let shared = Limits {
            max_fuel: Some(SHARED_FUEL_CAP),
            ..encoder_limits(256 << 20, 1 << 30)
        };
        measure(&host, layout, 1024, true, &shared)
            .map_err(|error| format!("under the shared fuel cap of 2^36: {error}"))?;
    }

    let above: Vec<String> = runs
        .iter()
        .filter(|run| run.side != SIDES[0])
        .filter_map(|run| {
            let pixels = f64::from(run.side) * f64::from(run.side);
            let per_pixel = run.memory as f64 / pixels;
            (per_pixel > BYTES_PER_PIXEL_BOUND).then(|| {
                format!(
                    "{}x{} {:?} {}: {per_pixel:.2} B/px",
                    run.side,
                    run.side,
                    run.layout,
                    mode_name(run.lossless)
                )
            })
        })
        .collect();
    if above.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "above the bound of {BYTES_PER_PIXEL_BOUND} B/px: {}",
            above.join("; ")
        ))
    }
}
