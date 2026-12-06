//! IMG-1 (a PNG decodes to the policy's layout with exactly its pixels, at its own size): every colour type and bit depth
//! the decoder reads, interlaced and not, decoded to every layout the policy names, against the oracle of ADR-0002
//! decision 3 computed from the pixels the test wrote. The decoder's output is never the oracle.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "the test builds its own deterministic images"
)]

mod common;

use common::decode::{self, Attempt, Src};
use common::pngs;
use common::{TestResult, ensure};
use opencdr_ir::Layout;

/// Every layout the policy can name (ADR-0002 decision 2).
const LAYOUTS: [Layout; 8] = [
    Layout::Rgb8,
    Layout::Rgba8,
    Layout::Gray8,
    Layout::GrayAlpha8,
    Layout::Rgb16,
    Layout::Rgba16,
    Layout::Gray16,
    Layout::GrayAlpha16,
];

/// A deterministic sample stream, so a failure names a repeatable image.
fn samples(seed: u64, count: usize, depth: u8) -> Vec<u32> {
    let max = (1_u64 << depth) - 1;
    let mut state = seed | 1;
    (0..count)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            u32::try_from(state % (max + 1)).unwrap_or(0)
        })
        .collect()
}

/// The PNG colour type of a source: `0` gray, `4` gray and alpha, `2` RGB, `6` RGBA.
const fn colour_type(src: &Src) -> u8 {
    match (src.colour, src.alpha) {
        (1, false) => 0,
        (1, true) => 4,
        (3, false) => 2,
        _ => 6,
    }
}

/// Decodes the PNG of `src` to every layout and checks each page against the oracle.
fn check_every_layout(src: &Src, png: &[u8], label: &str) -> TestResult {
    for layout in LAYOUTS {
        let attempt = Attempt::new(layout);
        let (report, document) = decode::run(png, attempt)
            .map_err(|error| format!("{label}: {layout:?} refused with {error:?}"))?;
        let page = document
            .pages
            .first()
            .ok_or_else(|| format!("{label}: no page"))?;
        ensure(
            page.layout == layout,
            format!("{label}: the page is {:?}, not {layout:?}", page.layout),
        )?;
        ensure(
            !report.fitted,
            format!("{label}: an unfitted page reports fitted"),
        )?;
        let alpha_kept = matches!(
            layout,
            Layout::Rgba8 | Layout::GrayAlpha8 | Layout::Rgba16 | Layout::GrayAlpha16
        );
        ensure(
            report.background_applied == (src.alpha && !alpha_kept),
            format!("{label}: background_applied is wrong for {layout:?}"),
        )?;
        let frame = page
            .frames
            .first()
            .ok_or_else(|| format!("{label}: no frame"))?;
        let expected = decode::expected(src, layout, attempt.background);
        ensure(
            frame.samples == expected,
            format!("{label}: the samples differ from the oracle for {layout:?}"),
        )?;
    }
    Ok(())
}

/// A gray, gray-alpha, RGB or RGBA image of `width × height`, deterministic from `seed`.
fn image(colour: usize, alpha: bool, depth: u8, (width, height): (usize, usize), seed: u64) -> Src {
    let per_pixel = colour + usize::from(alpha);
    Src {
        colour,
        alpha,
        depth,
        samples: samples(seed, width * height * per_pixel, depth),
    }
}

#[test]
fn img_1_every_eight_bit_colour_type_decodes_to_every_layout() -> TestResult {
    for (colour, alpha) in [(1, false), (1, true), (3, false), (3, true)] {
        for interlaced in [false, true] {
            let src = image(colour, alpha, 8, (37, 23), 0x1000 + colour as u64 * 7);
            let png = pngs::build(
                (37, 23),
                (colour_type(&src), 8),
                interlaced,
                &decode::png_pixels(&src),
                &[],
            );
            check_every_layout(&src, &png, &format!("8-bit {colour}/{alpha}/{interlaced}"))?;
        }
    }
    Ok(())
}

#[test]
fn img_1_every_sixteen_bit_colour_type_decodes_to_every_layout() -> TestResult {
    for (colour, alpha) in [(1, false), (1, true), (3, false), (3, true)] {
        for interlaced in [false, true] {
            let src = image(colour, alpha, 16, (23, 19), 0x2000 + colour as u64 * 11);
            let png = pngs::build(
                (23, 19),
                (colour_type(&src), 16),
                interlaced,
                &decode::png_pixels(&src),
                &[],
            );
            check_every_layout(&src, &png, &format!("16-bit {colour}/{alpha}/{interlaced}"))?;
        }
    }
    Ok(())
}

#[test]
fn img_1_a_one_pixel_image_and_a_wide_row_decode_exactly() -> TestResult {
    let single = image(3, false, 8, (1, 1), 0x3001);
    let png = pngs::build((1, 1), (2, 8), false, &decode::png_pixels(&single), &[]);
    check_every_layout(&single, &png, "one pixel")?;

    let wide = image(1, false, 8, (4096, 2), 0x3002);
    let png = pngs::build((4096, 2), (0, 8), false, &decode::png_pixels(&wide), &[]);
    check_every_layout(&wide, &png, "4096 wide")
}

#[test]
fn img_1_a_transparency_key_is_alpha_and_composites_on_the_background() -> TestResult {
    // A gray image whose `tRNS` key is 7: the pixels equal to 7 are transparent (alpha 0), the rest opaque.
    let values = samples(0x4001, 16 * 9, 8);
    let mut expanded = Vec::new();
    for &value in &values {
        expanded.push(value);
        expanded.push(if value == 7 { 0 } else { 255 });
    }
    let src = Src {
        colour: 1,
        alpha: true,
        depth: 8,
        samples: expanded,
    };
    let pixels: Vec<u8> = values
        .iter()
        .map(|&v| u8::try_from(v).unwrap_or(0))
        .collect();
    // A gray `tRNS` holds one big-endian 16-bit key.
    let trns = pngs::chunk(b"tRNS", &[0, 7]);
    let png = pngs::build((16, 9), (0, 8), false, &pixels, &[trns]);
    check_every_layout(&src, &png, "gray tRNS")
}

#[test]
fn img_1_a_palette_with_transparency_decodes_through_the_palette() -> TestResult {
    // Four palette entries; the first two carry alpha 0 and 128, the rest are opaque. Pixels are indices, and the
    // page holds each entry's colour and alpha.
    let palette: [[u8; 3]; 4] = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [9, 9, 9]];
    let alphas: [u8; 2] = [0, 128];
    let indices: Vec<u8> = (0..12_u8).map(|i| i * 3 % 4).collect();
    let mut expanded = Vec::new();
    for &index in &indices {
        let entry = palette.get(usize::from(index)).copied().unwrap_or([0; 3]);
        let alpha = alphas.get(usize::from(index)).copied().unwrap_or(255);
        expanded.extend(entry.iter().map(|&c| u32::from(c)));
        expanded.push(u32::from(alpha));
    }
    let src = Src {
        colour: 3,
        alpha: true,
        depth: 8,
        samples: expanded,
    };
    let plte = pngs::chunk(b"PLTE", &palette.concat());
    let trns = pngs::chunk(b"tRNS", &alphas);
    let png = pngs::build((4, 3), (3, 8), false, &indices, &[plte, trns]);
    check_every_layout(&src, &png, "palette")
}
