//! IMG-8 and DX-2: the output of an alternative with no `output_format` is the first output the build offers that holds
//! its kind. The preference order is a named constant, and the offered set is injected here, so every ordering branch
//! is checked. With WebP offered, an image defaults to WebP and an animation to PNG (WebP holds one still until #316), and a
//! WebP-only setting keeps WebP. A
//! still that needs a depth WebP cannot hold is refused naming PNG as its remedy (DX-2). The first command of the
//! documentation (DX-1) is tested through the CLI, in host_3_process.rs.

use opencdr_policy::{BitDepth, Code, Format, Kind, Policy, output_refusal};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn img_8_the_preference_order_is_webp_png_jpeg_tiff() {
    assert_eq!(
        Format::PREFERENCE,
        [Format::Webp, Format::Png, Format::Jpeg, Format::Tiff]
    );
}

#[test]
fn img_8_the_default_is_the_first_offered_output_that_holds_the_kind() {
    // (kind, the outputs offered, the default). When no offered output holds the kind, the preferred head wins.
    let cases: &[(Kind, &[Format], Format)] = &[
        (Kind::Image, &[Format::Webp, Format::Png], Format::Webp),
        (Kind::Animation, &[Format::Webp, Format::Png], Format::Png),
        (Kind::Image, &[Format::Png], Format::Png),
        (Kind::Animation, &[Format::Png], Format::Png),
        (Kind::Image, &[Format::Jpeg], Format::Jpeg),
        (Kind::Image, &[Format::Tiff], Format::Tiff),
        (Kind::Pages, &[Format::Tiff], Format::Tiff),
        (
            Kind::Pages,
            &[Format::Webp, Format::Png, Format::Jpeg],
            Format::Tiff,
        ),
        (Kind::Animation, &[Format::Jpeg], Format::Webp),
        (Kind::Image, &[], Format::Webp),
        (Kind::Pages, &[], Format::Tiff),
    ];
    for &(kind, offered, want) in cases {
        let got = Format::resolved_default_for(kind, |format| offered.contains(&format));
        assert_eq!(got, want, "{kind:?} with {offered:?} offered");
    }
}

#[test]
fn img_8_the_build_offers_webp_and_png_so_an_image_defaults_to_webp_with_no_unoffered_preference()
-> TestResult {
    let image = Policy::builder().kind(Kind::Image).build()?;
    assert_eq!(image.output_format(), Format::Webp);
    assert_eq!(image.unoffered_preference(), None);
    // An animation defaults to PNG (APNG): WebP holds one still until #316 (see the test below).
    let animation = Policy::builder().kind(Kind::Animation).build()?;
    assert_eq!(animation.output_format(), Format::Png);
    assert_eq!(animation.unoffered_preference(), Some(Format::Webp));
    let pages = Policy::builder().kind(Kind::Pages).build()?;
    assert_eq!(pages.unoffered_preference(), None);
    Ok(())
}

#[test]
fn img_8_an_animation_defaults_to_png_and_an_explicit_webp_animation_is_refused_naming_png()
-> TestResult {
    // The animated WebP muxer (#316) is not in this build: WebP holds one still, so an animation defaults to PNG (APNG),
    // and an explicit WebP animation is output-not-available with PNG as the one output that holds it.
    let defaulted = Policy::builder().kind(Kind::Animation).build()?;
    assert_eq!(defaulted.output_format(), Format::Png);
    assert_eq!(output_refusal(&defaulted), None);
    let explicit = Policy::from_pairs([("kind", "animation"), ("output_format", "webp")])?;
    let rejection =
        output_refusal(&explicit).ok_or("webp must be refused for an animation until #316")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("output_format"));
    assert_eq!(rejection.allowed(), &[Format::Png]);
    Ok(())
}

#[test]
fn img_8_a_named_output_is_never_reported_as_defaulted() -> TestResult {
    let policy = Policy::from_pairs([("kind", "image"), ("output_format", "png")])?;
    assert_eq!(policy.output_format(), Format::Png);
    assert_eq!(policy.unoffered_preference(), None);
    Ok(())
}

#[test]
fn img_8_a_sixteen_bit_still_without_an_output_format_keeps_webp_and_is_refused_naming_png()
-> TestResult {
    // The default follows the kind only (ADR-0002 decision 6, amendment #295): WebP is 8-bit, so the refusal names PNG.
    let policy = Policy::builder()
        .kind(Kind::Image)
        .bit_depth(BitDepth::Sixteen)
        .build()?;
    assert_eq!(policy.output_format(), Format::Webp);
    let rejection = output_refusal(&policy).ok_or("16-bit WebP must be refused")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("bit_depth"));
    assert_eq!(rejection.allowed(), &[Format::Png]);
    Ok(())
}

#[test]
fn img_8_pages_have_no_offered_output_so_they_keep_tiff_and_are_refused_naming_nothing()
-> TestResult {
    let policy = Policy::builder().kind(Kind::Pages).build()?;
    assert_eq!(policy.output_format(), Format::Tiff);
    assert_eq!(policy.unoffered_preference(), None);
    let rejection = output_refusal(&policy).ok_or("pages must be refused until TIFF is offered")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("output_format"));
    assert!(rejection.allowed().is_empty());
    Ok(())
}

#[test]
fn img_8_an_unoffered_output_is_refused_and_names_the_offered_outputs_that_hold_the_kind()
-> TestResult {
    let policy = Policy::from_pairs([("kind", "image"), ("output_format", "jpeg")])?;
    let rejection =
        output_refusal(&policy).ok_or("jpeg must be refused while it is not offered")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("output_format"));
    assert_eq!(rejection.allowed(), &[Format::Webp, Format::Png]);
    assert_eq!(
        rejection.change(),
        "--output-format webp, or --output-format png"
    );
    Ok(())
}

#[test]
fn img_8_an_explicit_webp_is_offered_and_needs_no_refusal() -> TestResult {
    let policy = Policy::from_pairs([("kind", "image"), ("output_format", "webp")])?;
    assert_eq!(policy.output_format(), Format::Webp);
    assert_eq!(output_refusal(&policy), None);
    Ok(())
}

#[test]
fn dx_2_a_quality_or_lossless_with_no_output_format_is_webp_and_accepted() -> TestResult {
    for (key, value) in [("quality", "85"), ("lossless", "true")] {
        let defaulted = Policy::from_pairs([("kind", "image"), (key, value)])?;
        assert_eq!(defaulted.output_format(), Format::Webp, "{key} keeps WebP");
        assert_eq!(defaulted.unoffered_preference(), None);
        assert_eq!(output_refusal(&defaulted), None, "{key} with WebP offered");
    }
    Ok(())
}

#[test]
fn dx_2_a_quality_or_lossless_with_png_is_a_usage_error_naming_webp() -> TestResult {
    for (key, value) in [("quality", "85"), ("lossless", "true")] {
        let error = Policy::from_pairs([("kind", "image"), ("output_format", "png"), (key, value)])
            .err()
            .ok_or("a WebP setting with png must be a usage error")?;
        assert_eq!(error.key(), Some(key));
    }
    Ok(())
}
