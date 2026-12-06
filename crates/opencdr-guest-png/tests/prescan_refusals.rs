//! The pre-scan's refusals and acceptances, each decided before any pixel (ADR-0002 decision 3, design §4.3): colour
//! descriptions (COL-7), animation (IMG-5), alpha under `background = reject` (IMG-12), and the colour-space guard.
//! Each is the real decoder on a real PNG that carries the chunk under test.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "the fixtures are the test's own bytes"
)]

mod common;

use common::decode::{self, Attempt};
use common::pngs;
use common::{TestResult, ensure};
use opencdr_core::report::SourceColour;
use opencdr_guest_png::decode::DecodeError;
use opencdr_ir::Layout;

/// A deterministic 8 × 8 RGBA pattern.
fn pattern() -> Vec<u8> {
    (0..8 * 8 * 4)
        .map(|i| u8::try_from((i * 13) % 253).unwrap_or(0))
        .collect()
}

/// An 8 × 8 RGBA PNG carrying `extra` chunks before its `IDAT`.
fn with_chunks(extra: &[Vec<u8>]) -> Vec<u8> {
    pngs::build((8, 8), (6, 8), false, &pattern(), extra)
}

/// Decodes `png` as `attempt` and returns the refusal, failing when it is accepted.
fn refused(png: &[u8], attempt: Attempt) -> Result<DecodeError, String> {
    match decode::run(png, attempt) {
        Ok(_) => Err("the decoder accepted what must be refused".to_owned()),
        Err(error) => Ok(error),
    }
}

/// The source colour the report names for `png` under `attempt`.
fn source_of(png: &[u8], attempt: Attempt) -> Result<SourceColour, String> {
    let (report, _) = decode::run(png, attempt).map_err(|e| format!("refused: {e:?}"))?;
    Ok(report.source)
}

#[test]
fn col_7_an_icc_profile_is_refused_even_beside_srgb() -> TestResult {
    let icc = pngs::chunk(b"iCCP", b"profile\0\0\x78\x01\x03\x00\x00\x00\x00\x01");
    let srgb = pngs::chunk(b"sRGB", &[0]);
    let png = with_chunks(&[icc, srgb]);
    ensure(
        refused(&png, Attempt::new(Layout::Rgba8))? == DecodeError::Colour,
        "an iCCP profile must be refused with status 12",
    )
}

#[test]
fn col_7_pq_hlg_and_display_p3_cicp_are_refused_and_an_srgb_one_is_accepted() -> TestResult {
    // HDR input is not supported in 0.1.x (owner decision #258): PQ (9, 16) and HLG (9, 18) are status 12 before any IR.
    let pq = pngs::chunk(b"cICP", &[9, 16, 0, 1]);
    ensure(
        refused(&with_chunks(&[pq]), Attempt::new(Layout::Rgba8))? == DecodeError::Colour,
        "a PQ cICP must be refused with status 12",
    )?;
    let hlg = pngs::chunk(b"cICP", &[9, 18, 0, 1]);
    ensure(
        refused(&with_chunks(&[hlg]), Attempt::new(Layout::Rgba8))? == DecodeError::Colour,
        "an HLG cICP must be refused with status 12",
    )?;
    let p3 = pngs::chunk(b"cICP", &[12, 13, 0, 1]);
    ensure(
        refused(&with_chunks(&[p3]), Attempt::new(Layout::Rgba8))? == DecodeError::Colour,
        "a Display P3 cICP is not converted yet, so it must be refused with status 12",
    )?;
    let srgb = pngs::chunk(b"cICP", &[1, 13, 0, 1]);
    ensure(
        source_of(&with_chunks(&[srgb]), Attempt::new(Layout::Rgba8))? == SourceColour::Srgb,
        "an sRGB cICP must be accepted and reported as sRGB",
    )
}

#[test]
fn col_7_a_reserved_or_unspecified_cicp_is_refused_or_assumed() -> TestResult {
    let reserved = pngs::chunk(b"cICP", &[1, 99, 0, 1]);
    ensure(
        refused(&with_chunks(&[reserved]), Attempt::new(Layout::Rgba8))? == DecodeError::Colour,
        "a reserved transfer code must be refused with status 12",
    )?;
    let unspecified = pngs::chunk(b"cICP", &[2, 2, 0, 1]);
    ensure(
        source_of(&with_chunks(&[unspecified]), Attempt::new(Layout::Rgba8))? == SourceColour::None,
        "the unspecified cICP tuple reads as no description",
    )
}

#[test]
fn col_7_gamma_and_chromaticities_of_srgb_are_accepted_and_others_refused() -> TestResult {
    let gamma = pngs::chunk(b"gAMA", &45_455_u32.to_be_bytes());
    ensure(
        source_of(&with_chunks(&[gamma]), Attempt::new(Layout::Rgba8))? == SourceColour::Srgb,
        "a gAMA of 0.45455 reads as sRGB",
    )?;
    let mut chrm = Vec::new();
    for value in [
        31_270_u32, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000,
    ] {
        chrm.extend_from_slice(&value.to_be_bytes());
    }
    let gamma = pngs::chunk(b"gAMA", &45_455_u32.to_be_bytes());
    let chrm_chunk = pngs::chunk(b"cHRM", &chrm);
    ensure(
        source_of(
            &with_chunks(&[gamma, chrm_chunk]),
            Attempt::new(Layout::Rgba8),
        )? == SourceColour::Srgb,
        "sRGB gAMA with sRGB cHRM reads as sRGB",
    )?;
    let gamma = pngs::chunk(b"gAMA", &100_000_u32.to_be_bytes());
    ensure(
        refused(&with_chunks(&[gamma]), Attempt::new(Layout::Rgba8))? == DecodeError::Colour,
        "a gamma of 1.0 is not sRGB and must be refused with status 12",
    )
}

#[test]
fn col_7_an_srgb_chunk_is_reported_and_no_description_is_assumed() -> TestResult {
    let srgb = pngs::chunk(b"sRGB", &[0]);
    ensure(
        source_of(&with_chunks(&[srgb]), Attempt::new(Layout::Rgba8))? == SourceColour::Srgb,
        "an sRGB chunk is reported as sRGB",
    )?;
    ensure(
        source_of(&with_chunks(&[]), Attempt::new(Layout::Rgba8))? == SourceColour::None,
        "a PNG without a description is assumed sRGB and reported as none",
    )
}

#[test]
fn img_5_an_apng_is_refused_unless_the_kind_is_animation_and_then_not_decoded_yet() -> TestResult {
    // `acTL`: two frames, loop forever.
    let actl = pngs::chunk(b"acTL", &[0, 0, 0, 2, 0, 0, 0, 0]);
    let png = with_chunks(&[actl]);
    ensure(
        refused(&png, Attempt::new(Layout::Rgba8))? == DecodeError::Animated,
        "an animated PNG under kind = image must be refused with status 5",
    )?;
    let mut animated = Attempt::new(Layout::Rgba8);
    animated.animation = true;
    ensure(
        refused(&png, animated)? == DecodeError::Unsupported,
        "an APNG under kind = animation is not composed in this slice: status 2",
    )
}

#[test]
fn img_12_alpha_is_refused_under_reject_and_composited_on_the_background_otherwise() -> TestResult {
    let png = with_chunks(&[]);
    let mut reject = Attempt::new(Layout::Rgb8);
    reject.background_reject = true;
    ensure(
        refused(&png, reject)? == DecodeError::Alpha,
        "alpha under background = reject must be refused with status 8",
    )?;

    // Under the default the alpha is composited on `#FF0000`. The background's top bit makes the options word
    // negative as an `i64`, which the decoder must read as the bits the host wrote.
    let mut attempt = Attempt::new(Layout::Rgb8);
    attempt.background = 0x00FF_0000;
    let (report, document) = decode::run(&png, attempt).map_err(|e| format!("refused: {e:?}"))?;
    ensure(
        report.background_applied,
        "the composite must report background_applied",
    )?;
    let page = document.pages.first().ok_or("no page")?;
    let frame = page.frames.first().ok_or("no frame")?;
    let src = decode::Src {
        colour: 3,
        alpha: true,
        depth: 8,
        samples: pattern().iter().map(|&v| u32::from(v)).collect(),
    };
    ensure(
        frame.samples == decode::expected(&src, Layout::Rgb8, attempt.background),
        "the composited samples differ from the oracle",
    )
}

#[test]
fn col_1_a_target_colour_space_png_does_not_enable_is_an_internal_error() -> TestResult {
    let png = with_chunks(&[]);
    let mut attempt = Attempt::new(Layout::Rgba8);
    attempt.colour_space = 2;
    ensure(
        refused(&png, attempt)? == DecodeError::Internal,
        "a Display P3 target is not produced by this decoder: status 6",
    )
}
