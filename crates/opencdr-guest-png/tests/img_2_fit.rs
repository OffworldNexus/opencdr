//! IMG-2 (constraints decide what comes out): a page over its box is fitted by default, never enlarged, the result says
//! it was resized, and `oversize = reject` refuses it with the limit that was crossed. The fitted samples are checked
//! against an exact rational area average computed in the test, in `u64`, from the source pixels alone.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the exact reference and the fixtures compute on the test's own sizes"
)]

mod common;

use common::decode::{self, Attempt, Src};
use common::pngs;
use common::{TestResult, ensure};
use opencdr_core::{OversizeMode, PageCaps, fit_page};
use opencdr_ir::Layout;

/// A deterministic gray image of `width × height` eight-bit samples.
fn gray(width: usize, height: usize, seed: u64) -> Src {
    let mut state = seed | 1;
    let samples = (0..width * height)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            u32::try_from(state % 256).unwrap_or(0)
        })
        .collect();
    Src {
        colour: 1,
        alpha: false,
        depth: 8,
        samples,
    }
}

/// The overlap of `[a0, a1)` and `[b0, b1)`, in the same units.
fn overlap(a0: u64, a1: u64, b0: u64, b1: u64) -> u64 {
    a1.min(b1).saturating_sub(a0.max(b0))
}

/// The exact area average of an eight-bit gray source at `out_w × out_h`: each output sample is the sum of the source
/// samples under it, weighted by their exact coverage, divided by the source area and rounded half up. Coverage is
/// computed in units of `1 / out_w` horizontally and `1 / out_h` vertically, so every weight is an integer.
fn reference(src: &Src, (in_w, in_h): (u64, u64), (out_w, out_h): (u64, u64)) -> Vec<u8> {
    let total = in_w * in_h;
    let mut out = Vec::new();
    for j in 0..out_h {
        let (row_lo, row_hi) = (j * in_h, (j + 1) * in_h);
        let y_first = row_lo / out_h;
        let y_end = row_hi.div_ceil(out_h).min(in_h);
        for i in 0..out_w {
            let (col_lo, col_hi) = (i * in_w, (i + 1) * in_w);
            let x_first = col_lo / out_w;
            let x_end = col_hi.div_ceil(out_w).min(in_w);
            let mut sum = 0_u64;
            for y in y_first..y_end {
                let ly = overlap(y * out_h, (y + 1) * out_h, row_lo, row_hi);
                for x in x_first..x_end {
                    let lx = overlap(x * out_w, (x + 1) * out_w, col_lo, col_hi);
                    let index = usize::try_from(y * in_w + x).unwrap_or(0);
                    let value = u64::from(src.samples.get(index).copied().unwrap_or(0));
                    sum += lx * ly * value;
                }
            }
            out.push(u8::try_from((2 * sum + total) / (2 * total)).unwrap_or(u8::MAX));
        }
    }
    out
}

#[test]
fn img_2_a_page_over_the_box_is_fitted_and_reported() -> TestResult {
    // 4000 x 3000 into a 1000 x 1000 box: the box binds the width, so the page is 1000 x 750 (never enlarged).
    let src = gray(4000, 3000, 0x2001);
    let png = pngs::build((4000, 3000), (0, 8), false, &decode::png_pixels(&src), &[]);
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.max_width = 1000;
    attempt.max_height = 1000;
    attempt.max_pixels = 1_000_000;
    let (report, document) = decode::run(&png, attempt).map_err(|e| format!("refused: {e:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    let expected_size = fit_page(
        4000,
        3000,
        PageCaps {
            max_width: 1000,
            max_height: 1000,
            max_pixels: 1_000_000,
        },
        OversizeMode::Fit,
    )
    .map_err(|e| format!("{e:?}"))?;
    ensure(
        (page.width, page.height) == (expected_size.width, expected_size.height),
        format!("the page is {}x{}", page.width, page.height),
    )?;
    ensure(
        (page.width, page.height) == (1000, 750),
        "the fitted size is not 1000 x 750",
    )?;
    ensure(report.fitted, "a resized page must report fitted")?;

    let frame = page.frames.first().ok_or("no frame")?;
    let expected = reference(&src, (4000, 3000), (1000, 750));
    let worst = frame
        .samples
        .iter()
        .zip(expected.iter())
        .map(|(&got, &want)| u8::abs_diff(got, want))
        .max()
        .unwrap_or(u8::MAX);
    ensure(
        frame.samples.len() == expected.len(),
        "the sample count differs from the fitted page",
    )?;
    ensure(
        worst <= 1,
        format!("the largest error against the exact average is {worst} codes"),
    )
}

#[test]
fn img_2_a_small_page_is_never_enlarged() -> TestResult {
    let src = gray(10, 6, 0x2002);
    let png = pngs::build((10, 6), (0, 8), false, &decode::png_pixels(&src), &[]);
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.max_width = 1000;
    attempt.max_height = 1000;
    attempt.max_pixels = 1_000_000;
    let (report, document) = decode::run(&png, attempt).map_err(|e| format!("refused: {e:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (10, 6),
        "a page inside its box was resized",
    )?;
    ensure(!report.fitted, "an unresized page reports fitted")
}

#[test]
fn img_2_oversize_reject_refuses_a_page_over_the_box_with_dimensions() -> TestResult {
    let src = gray(4000, 3000, 0x2003);
    let png = pngs::build((4000, 3000), (0, 8), false, &decode::png_pixels(&src), &[]);
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.max_width = 1000;
    attempt.max_height = 1000;
    attempt.max_pixels = 1_000_000;
    attempt.oversize_reject = true;
    ensure(
        decode::run(&png, attempt).err()
            == Some(opencdr_guest_png::decode::DecodeError::Dimensions),
        "a page over the box must be refused with status 3",
    )
}

#[test]
fn img_2_oversize_reject_refuses_a_page_over_the_pixel_cap_with_pixels() -> TestResult {
    // Inside the box (5000 x 5000) but 12 million pixels against a cap of one million.
    let src = gray(4000, 3000, 0x2004);
    let png = pngs::build((4000, 3000), (0, 8), false, &decode::png_pixels(&src), &[]);
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.max_width = 5000;
    attempt.max_height = 5000;
    attempt.max_pixels = 1_000_000;
    attempt.oversize_reject = true;
    ensure(
        decode::run(&png, attempt).err() == Some(opencdr_guest_png::decode::DecodeError::Pixels),
        "a page over the pixel cap must be refused with status 4",
    )
}

#[test]
fn img_2_a_non_integer_ratio_matches_the_exact_average() -> TestResult {
    // 37 x 23 into a 10 x 10 box: neither side divides evenly, so every cell covers a fraction of the source
    // pixels on both axes. The fitted size comes from the same arithmetic the decoder uses, and the samples are
    // checked against the exact reference within one code.
    let src = gray(37, 23, 0x2005);
    let png = pngs::build((37, 23), (0, 8), false, &decode::png_pixels(&src), &[]);
    let mut attempt = Attempt::new(Layout::Gray8);
    attempt.max_width = 10;
    attempt.max_height = 10;
    attempt.max_pixels = 100;
    let (report, document) = decode::run(&png, attempt).map_err(|e| format!("refused: {e:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    let fitted = fit_page(
        37,
        23,
        PageCaps {
            max_width: 10,
            max_height: 10,
            max_pixels: 100,
        },
        OversizeMode::Fit,
    )
    .map_err(|e| format!("{e:?}"))?;
    ensure(
        (page.width, page.height) == (fitted.width, fitted.height),
        format!("the page is {}x{}", page.width, page.height),
    )?;
    ensure(report.fitted, "a resized page must report fitted")?;
    let expected = reference(
        &src,
        (37, 23),
        (u64::from(fitted.width), u64::from(fitted.height)),
    );
    let frame = page.frames.first().ok_or("no frame")?;
    ensure(
        frame.samples.len() == expected.len(),
        "the sample count differs from the fitted page",
    )?;
    let worst = frame
        .samples
        .iter()
        .zip(expected.iter())
        .map(|(&got, &want)| u8::abs_diff(got, want))
        .max()
        .unwrap_or(u8::MAX);
    ensure(
        worst <= 1,
        format!("the largest error against the exact average is {worst} codes"),
    )
}
