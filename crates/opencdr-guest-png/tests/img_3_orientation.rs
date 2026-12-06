//! IMG-3 (a photo stored with any of the eight EXIF orientations comes out upright, with nothing said about it): the
//! stored picture of every orientation is turned by the closed forms of the EXIF standard, written in the test, and
//! the decoder's upright page must equal them, with and without a fit. A malformed or out-of-range orientation, a
//! truncated block, an oversized block and a second block are each ignored, never a failure.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "the test builds its own small images and blocks"
)]

mod common;

use common::decode::{self, Attempt};
use common::pngs;
use common::{TestResult, ensure};
use opencdr_ir::Layout;
use opencdr_testkit::exif::{exif_block, long, short, tiff};

/// A stored picture of `width × height` gray samples, each distinct, so every pixel's place is checked.
fn stored(width: usize, height: usize) -> Vec<u8> {
    (0..height)
        .flat_map(|y| (0..width).map(move |x| u8::try_from(y * width + x + 1).unwrap_or(0)))
        .collect()
}

/// The stored position `(x, y)` that lands at upright `(upright_x, upright_y)`, for a stored `width × height`
/// picture, by the closed forms of the EXIF orientations (rotations and mirrors written out, not the decoder's map).
fn stored_position(exif: u16, (w, h): (usize, usize), (ux, uy): (usize, usize)) -> (usize, usize) {
    match exif {
        1 => (ux, uy),
        2 => (w - 1 - ux, uy),
        3 => (w - 1 - ux, h - 1 - uy),
        4 => (ux, h - 1 - uy),
        5 => (uy, ux),
        6 => (uy, h - 1 - ux),
        7 => (w - 1 - uy, h - 1 - ux),
        _ => (w - 1 - uy, ux),
    }
}

/// The upright picture the orientation must produce, row by row.
fn upright(exif: u16, (w, h): (usize, usize), picture: &[u8]) -> (usize, usize, Vec<u8>) {
    let (uw, uh) = if exif >= 5 { (h, w) } else { (w, h) };
    let mut out = Vec::with_capacity(uw * uh);
    for uy in 0..uh {
        for ux in 0..uw {
            let (x, y) = stored_position(exif, (w, h), (ux, uy));
            out.push(picture.get(y * w + x).copied().unwrap_or(0));
        }
    }
    (uw, uh, out)
}

/// A PNG of `picture` with one `eXIf` block (the given bytes, as the chunk body) before its `IDAT`.
fn png_with_block(width: usize, height: usize, picture: &[u8], block: &[u8]) -> Vec<u8> {
    pngs::build(
        (width as u32, height as u32),
        (0, 8),
        false,
        picture,
        &[pngs::chunk(b"eXIf", block)],
    )
}

/// The `eXIf` body of a block whose IFD0 holds one `Orientation` entry of `value`.
fn orientation_block(value: u16) -> Vec<u8> {
    exif_block(&tiff(vec![short(0x0112, value)], None, None))
}

/// A `Gray8` attempt with no caps in the way.
fn plain() -> Attempt {
    Attempt::new(Layout::Gray8)
}

#[test]
fn img_3_all_eight_orientations_come_out_upright_for_4x3_and_5x2() -> TestResult {
    for (width, height) in [(4_usize, 3_usize), (5, 2)] {
        let picture = stored(width, height);
        for exif in 1..=8_u16 {
            let png = png_with_block(width, height, &picture, &orientation_block(exif));
            let (report, document) = decode::run(&png, plain())
                .map_err(|error| format!("orientation {exif} refused: {error:?}"))?;
            let (uw, uh, expected) = upright(exif, (width, height), &picture);
            let page = document.pages.first().ok_or("no page")?;
            ensure(
                (page.width, page.height) == (uw as u32, uh as u32),
                format!(
                    "orientation {exif} of {width}x{height} is {}x{}",
                    page.width, page.height
                ),
            )?;
            let frame = page.frames.first().ok_or("no frame")?;
            ensure(
                frame.samples == expected,
                format!("orientation {exif} of {width}x{height} is not upright"),
            )?;
            ensure(
                !report.fitted,
                "an upright page inside its box reports fitted",
            )?;
        }
    }
    Ok(())
}

#[test]
fn img_3_orientations_fit_the_oriented_page_and_match_the_exact_average() -> TestResult {
    // The box is 2 x 2 with a cap of 4 pixels: every oriented 4 x 3 or 3 x 4 page is fitted, and the fit reads the
    // upright page's dimensions, which the swap of axes changes for orientations 5 to 8.
    let (width, height) = (4_usize, 3_usize);
    let picture = stored(width, height);
    for exif in 1..=8_u16 {
        let png = png_with_block(width, height, &picture, &orientation_block(exif));
        let mut attempt = plain();
        attempt.max_width = 2;
        attempt.max_height = 2;
        attempt.max_pixels = 4;
        let (report, document) = decode::run(&png, attempt)
            .map_err(|error| format!("orientation {exif} refused: {error:?}"))?;
        let (uw, uh, upright_samples) = upright(exif, (width, height), &picture);
        let fitted = opencdr_core::fit_page(
            uw as u32,
            uh as u32,
            opencdr_core::PageCaps {
                max_width: 2,
                max_height: 2,
                max_pixels: 4,
            },
            opencdr_core::OversizeMode::Fit,
        )
        .map_err(|error| format!("{error:?}"))?;
        let page = document.pages.first().ok_or("no page")?;
        ensure(
            (page.width, page.height) == (fitted.width, fitted.height),
            format!(
                "orientation {exif}: the page is {}x{}",
                page.width, page.height
            ),
        )?;
        ensure(
            report.fitted == fitted.fitted,
            format!("orientation {exif}: fitted is {}", report.fitted),
        )?;
        let expected = decode::average(
            &upright_samples
                .iter()
                .map(|&v| u32::from(v))
                .collect::<Vec<_>>(),
            (uw as u64, uh as u64),
            (u64::from(fitted.width), u64::from(fitted.height)),
        );
        let frame = page.frames.first().ok_or("no frame")?;
        let worst = frame
            .samples
            .iter()
            .zip(expected.iter())
            .map(|(&got, &want)| u8::abs_diff(got, want))
            .max()
            .unwrap_or(u8::MAX);
        ensure(
            frame.samples.len() == expected.len() && worst <= 1,
            format!(
                "orientation {exif}: the fitted page differs from the exact average by {worst}"
            ),
        )?;
    }
    Ok(())
}

#[test]
fn img_3_an_out_of_range_orientation_is_the_standard_one() -> TestResult {
    let (width, height) = (4_usize, 3_usize);
    let picture = stored(width, height);
    for value in [0_u16, 9, 65_535] {
        let png = png_with_block(width, height, &picture, &orientation_block(value));
        let (_, document) = decode::run(&png, plain())
            .map_err(|error| format!("orientation {value} refused: {error:?}"))?;
        let page = document.pages.first().ok_or("no page")?;
        ensure(
            (page.width, page.height) == (4, 3)
                && page.frames.first().map(|f| f.samples.clone()) == Some(picture.clone()),
            format!("orientation {value} is not read as the standard orientation"),
        )?;
    }
    // A LONG value outside the range is out of range too.
    let block = exif_block(&tiff(vec![long(0x0112, 9)], None, None));
    let png = png_with_block(width, height, &picture, &block);
    let (_, document) = decode::run(&png, plain()).map_err(|error| format!("{error:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        page.frames.first().map(|f| f.samples.clone()) == Some(picture),
        "a LONG orientation of 9 is not the standard one",
    )
}

#[test]
fn img_3_a_truncated_block_is_the_standard_orientation_and_never_a_failure() -> TestResult {
    let (width, height) = (4_usize, 3_usize);
    let picture = stored(width, height);
    let block = orientation_block(6);
    // Within the first 28 bytes of the block the IFD0 entry is not whole, so the orientation is unreadable.
    for cut in 0..=block.len() {
        let png = png_with_block(width, height, &picture, block.get(..cut).unwrap_or(&[]));
        let (_, document) = decode::run(&png, plain())
            .map_err(|error| format!("a block cut at {cut} is refused: {error:?}"))?;
        let page = document.pages.first().ok_or("no page")?;
        if cut < 28 {
            ensure(
                (page.width, page.height) == (4, 3),
                format!("a block cut at {cut} is rotated"),
            )?;
        }
    }
    Ok(())
}

#[test]
fn img_3_an_oversized_block_and_a_second_block_are_ignored() -> TestResult {
    let (width, height) = (4_usize, 3_usize);
    let picture = stored(width, height);
    // A valid orientation followed by 70 000 bytes of padding is over the 64 KiB read cap: the whole block is ignored.
    let mut oversized = orientation_block(6);
    oversized.resize(70_000, 0);
    let png = png_with_block(width, height, &picture, &oversized);
    let (_, document) = decode::run(&png, plain()).map_err(|error| format!("{error:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (4, 3),
        "an oversized block was read",
    )?;

    // Only the first block counts: the second, rotating one is ignored.
    let png = pngs::build(
        (width as u32, height as u32),
        (0, 8),
        false,
        &picture,
        &[
            pngs::chunk(b"eXIf", &orientation_block(1)),
            pngs::chunk(b"eXIf", &orientation_block(6)),
        ],
    );
    let (_, document) = decode::run(&png, plain()).map_err(|error| format!("{error:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (4, 3),
        "a second eXIf block was read",
    )?;
    // The first block of a valid pair is the one read.
    let png = pngs::build(
        (width as u32, height as u32),
        (0, 8),
        false,
        &picture,
        &[
            pngs::chunk(b"eXIf", &orientation_block(6)),
            pngs::chunk(b"eXIf", &orientation_block(1)),
        ],
    );
    let (_, document) = decode::run(&png, plain()).map_err(|error| format!("{error:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (3, 4),
        "the first eXIf block is not the one read",
    )
}

#[test]
fn img_3_an_exif_block_after_the_picture_is_read() -> TestResult {
    // PNG allows `eXIf` anywhere before `IEND`: this one follows `IDAT`, so the pre-scan must walk the whole list.
    let (width, height) = (4_usize, 3_usize);
    let picture = stored(width, height);
    let mut png = pngs::SIGNATURE.to_vec();
    png.extend_from_slice(&pngs::chunk(
        b"IHDR",
        &pngs::ihdr_body(width as u32, height as u32, 8, 0, 0),
    ));
    png.extend_from_slice(&pngs::chunk(
        b"IDAT",
        &pngs::zlib_stored(&pngs::scanlines(&picture, width)),
    ));
    png.extend_from_slice(&pngs::chunk(b"eXIf", &orientation_block(6)));
    png.extend_from_slice(&pngs::chunk(b"IEND", &[]));
    let (_, document) = decode::run(&png, plain()).map_err(|error| format!("{error:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (3, 4),
        "an eXIf block after IDAT is not read",
    )
}

#[test]
fn img_3_no_block_is_the_standard_orientation() -> TestResult {
    let (width, height) = (4_usize, 3_usize);
    let picture = stored(width, height);
    let png = pngs::build((width as u32, height as u32), (0, 8), false, &picture, &[]);
    let (_, document) = decode::run(&png, plain()).map_err(|error| format!("{error:?}"))?;
    let page = document.pages.first().ok_or("no page")?;
    ensure(
        (page.width, page.height) == (4, 3),
        "a PNG without a block is rotated",
    )?;
    Ok(())
}
