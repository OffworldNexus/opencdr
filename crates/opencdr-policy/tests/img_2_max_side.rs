//! IMG-2 and IMG-8: the largest side a page can have is its output's own (ADR-0002 decision 6, amendment #209): lossy WebP
//! 16,383, lossless WebP 16,384, every other output the IR's `MAX_SIDE`. A named box larger than that is clamped, and the
//! clamped box is what the verifier receives through `attempt_params`.

use opencdr_policy::{Format, Kind, Policy};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn img_8_each_output_caps_the_default_box_at_its_own_largest_side() -> TestResult {
    // (output, lossless, the side): PNG holds the IR's maximum, lossy WebP 16,383, lossless WebP 16,384.
    let cases = [
        (Format::Png, false, 65_535_u32),
        (Format::Webp, false, 16_383),
        (Format::Webp, true, 16_384),
    ];
    for (output, lossless, side) in cases {
        let mut builder = Policy::builder().kind(Kind::Image).output_format(output);
        if output == Format::Webp {
            builder = builder.lossless(lossless);
        }
        let caps = builder.build()?.page_caps();
        assert_eq!(
            (caps.max_width, caps.max_height),
            (side, side),
            "{output:?} lossless={lossless}"
        );
        assert_eq!(caps.max_pixels, u64::from(side) * u64::from(side));
    }
    Ok(())
}

#[test]
fn img_8_lossless_alone_selects_the_lossless_webp_side_of_16384() -> TestResult {
    let policy = Policy::builder().kind(Kind::Image).lossless(true).build()?;
    assert_eq!(policy.output_format(), Format::Webp);
    let caps = policy.page_caps();
    assert_eq!((caps.max_width, caps.max_height), (16_384, 16_384));
    Ok(())
}

#[test]
fn img_2_an_explicit_box_larger_than_the_output_side_is_clamped_and_its_pixel_cap_follows()
-> TestResult {
    let lossy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Webp)
        .max_dimensions(20_000, 100)
        .build()?
        .page_caps();
    assert_eq!(
        (lossy.max_width, lossy.max_height, lossy.max_pixels),
        (16_383, 100, 16_383 * 100)
    );
    let lossless = Policy::builder()
        .kind(Kind::Image)
        .lossless(true)
        .max_dimensions(20_000, 100)
        .build()?
        .page_caps();
    assert_eq!(
        (lossless.max_width, lossless.max_height, lossless.max_pixels),
        (16_384, 100, 16_384 * 100)
    );
    let png = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .max_dimensions(20_000, 100)
        .build()?
        .page_caps();
    assert_eq!(
        (png.max_width, png.max_height, png.max_pixels),
        (20_000, 100, 2_000_000)
    );
    Ok(())
}

#[test]
fn img_2_a_box_within_the_output_side_is_kept_as_named() -> TestResult {
    let caps = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Webp)
        .max_dimensions(2_048, 2_048)
        .build()?
        .page_caps();
    assert_eq!((caps.max_width, caps.max_height), (2_048, 2_048));
    assert_eq!(caps.max_pixels, 2_048 * 2_048);
    Ok(())
}

#[test]
fn img_2_the_clamped_box_is_the_verifier_box_of_the_attempt() -> TestResult {
    let lossy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Webp)
        .max_dimensions(65_535, 65_535)
        .build()?
        .attempt_params()?
        .verifier();
    assert_eq!(
        (lossy.max_width(), lossy.max_height(), lossy.max_pixels()),
        (16_383, 16_383, 16_383 * 16_383)
    );
    let lossless = Policy::builder()
        .kind(Kind::Image)
        .lossless(true)
        .build()?
        .attempt_params()?
        .verifier();
    assert_eq!(
        (lossless.max_width(), lossless.max_height()),
        (16_384, 16_384)
    );
    Ok(())
}
