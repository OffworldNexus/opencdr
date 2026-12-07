//! IMG-1 (a clean image out is well-formed and matches its pixels), lossy: every size the trust gate names decodes at its
//! exact size, the smooth pictures keep a PSNR floor, and every edge pixel (last column, last row, corner) is as close to
//! the source as the interior is. The edge test is the #219 defect's: an encoder that leaves the last row or column
//! zero at odd sizes fails it (the control test shows the check has teeth).

mod common;

use common::{
    Case, EdgeReport, Layout, Pattern, QUALITY, TestResult, channels_of, edge_report,
    encode_document, ensure, ir_gen, oracle_check, psnr, still_doc, webp,
};
use opencdr_testkit::webp_fidelity::{check_lossy_alpha, translucent_first_pixel};

/// Every size the lossy encoder must admit: odd and even on each axis, the one-pixel corners, and the 16,383-pixel side.
const SIZES: [(u32, u32); 11] = [
    (1, 1),
    (1, 2),
    (2, 1),
    (3, 5),
    (17, 17),
    (16, 17),
    (17, 16),
    (33, 17),
    (31, 31),
    (16_383, 1),
    (1, 16_383),
];

/// The sizes the edge test runs on: the probe's odd and even pairs, on the smooth patterns.
const EDGE_SIZES: [(u32, u32); 10] = [
    (16, 16),
    (17, 17),
    (16, 17),
    (17, 16),
    (1, 2),
    (2, 1),
    (1, 1),
    (3, 5),
    (33, 17),
    (31, 31),
];

/// A PSNR floor for the smooth pictures at quality 75: the measured values sit well above it, so a broken encoder (a
/// wrong colour, a shifted row) falls under it.
const PSNR_FLOOR_DB: f64 = 30.0;
/// The largest per-channel error any interior pixel may have.
const EDGE_LIMIT: u32 = 40;
/// An edge may be a little worse than the same picture's interior (corner blocks see less context), never by a lot: its
/// bound is the interior error, at least `EDGE_FLOOR`, plus `EDGE_MARGIN`. A zeroed edge is 100 or more.
const EDGE_FLOOR: u32 = 4;
const EDGE_MARGIN: u32 = 8;

#[test]
fn img_1_lossy_decodes_at_the_exact_size_and_the_oracle_agrees() -> TestResult {
    let mut cases = Vec::new();
    let mut seed = 300_u64;
    for layout in [Layout::Rgb8, Layout::Rgba8] {
        for (width, height) in SIZES {
            seed += 1;
            let mut rng = ir_gen::Rng::new(seed);
            let samples = translucent_first_pixel(
                channels_of(layout),
                ir_gen::samples(&mut rng, width, height, layout)?,
            );
            let document = still_doc(layout, width, height, samples.clone());
            let webp = encode_document(&document, QUALITY, false)?;
            let decoded = webp::decode(&webp)?;
            ensure(
                (decoded.width, decoded.height) == (width, height),
                format!(
                    "{layout:?} {width}x{height}: decoded {}x{}",
                    decoded.width, decoded.height
                ),
            )?;
            check_lossy_alpha(
                &format!("{layout:?} {width}x{height}"),
                channels_of(layout),
                &samples,
                &decoded,
            )?;
            cases.push(Case::Decodes {
                webp,
                width,
                height,
            });
        }
    }
    oracle_check("img_1_lossy_sizes", &cases)
}

#[test]
fn img_1_lossy_smooth_pictures_keep_the_psnr_floor() -> TestResult {
    for pattern in Pattern::ALL {
        for alpha in [false, true] {
            if pattern.has_alpha() && !alpha {
                continue;
            }
            for (width, height) in [
                (16_383_u32, 1_u32),
                (1, 16_383),
                (33, 17),
                (64, 48),
                (17, 17),
            ] {
                let samples = pattern.samples(width as usize, height as usize, alpha);
                let layout = if alpha { Layout::Rgba8 } else { Layout::Rgb8 };
                let document = still_doc(layout, width, height, samples);
                let webp = encode_document(&document, QUALITY, false)?;
                let decoded = webp::decode(&webp)?;
                let db = psnr(pattern, &decoded);
                ensure(
                    db >= PSNR_FLOOR_DB,
                    format!(
                        "{pattern:?} {width}x{height} alpha={alpha}: {db:.1} dB, floor {PSNR_FLOOR_DB}"
                    ),
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn img_1_lossy_edge_pixels_are_close_to_the_source_at_odd_and_even_sizes() -> TestResult {
    for pattern in Pattern::ALL {
        for alpha in [false, true] {
            if pattern.has_alpha() && !alpha {
                continue;
            }
            for (width, height) in EDGE_SIZES {
                let layout = if alpha { Layout::Rgba8 } else { Layout::Rgb8 };
                let samples = pattern.samples(width as usize, height as usize, alpha);
                let document = still_doc(layout, width, height, samples);
                let webp = encode_document(&document, QUALITY, false)?;
                let decoded = webp::decode(&webp)?;
                ensure(
                    (decoded.width, decoded.height) == (width, height),
                    format!("{pattern:?} {width}x{height}: decoded at another size"),
                )?;
                let report = edge_report(pattern, &decoded);
                let what = format!("{pattern:?} alpha={alpha} {width}x{height}: {report:?}");
                let bound = report.interior.max(EDGE_FLOOR) + EDGE_MARGIN;
                ensure(report.last_col <= bound, format!("last column {what}"))?;
                ensure(report.last_row <= bound, format!("last row {what}"))?;
                ensure(report.corner <= bound, format!("corner {what}"))?;
                ensure(report.interior <= EDGE_LIMIT, format!("interior {what}"))?;
            }
        }
    }
    Ok(())
}

#[test]
fn img_1_the_edge_check_catches_a_zeroed_last_row_and_column() -> TestResult {
    // The control: a decoded picture whose last row and column are zeroed (the #219 defect's shape) must fail the same
    // bound the edge test applies, so the test cannot pass a wrong edge.
    let (side, side_u32) = (17_usize, 17_u32);
    let samples = Pattern::Red.samples(side, side, false);
    let document = still_doc(Layout::Rgb8, side_u32, side_u32, samples);
    let webp = encode_document(&document, QUALITY, false)?;
    let mut decoded = webp::decode(&webp)?;
    let (width, height) = (side, side);
    let ch = decoded.channels;
    for y in 0..height {
        for x in 0..width {
            if x == width - 1 || y == height - 1 {
                let at = (y * width + x) * ch;
                for c in 0..ch {
                    if let Some(sample) = decoded.samples.get_mut(at + c) {
                        *sample = 0;
                    }
                }
            }
        }
    }
    let report: EdgeReport = edge_report(Pattern::Red, &decoded);
    let bound = report.interior.max(EDGE_FLOOR) + EDGE_MARGIN;
    ensure(
        report.last_col > bound && report.last_row > bound && report.corner > bound,
        format!("a zeroed edge passed the bound: {report:?}"),
    )
}
