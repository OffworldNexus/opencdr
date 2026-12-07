//! IMG-8 and DX-2: the output of an alternative with no `output_format` is the first output the build offers that holds
//! its kind. The preference order is a named constant, and the offered set is injected here, so every ordering branch
//! is checked. A WebP-only setting keeps WebP, is refused while WebP is not offered, and its remedy runs (DX-2). The
//! first command of the documentation (DX-1) is tested through the CLI, in host_3_process.rs.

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
        (Kind::Animation, &[Format::Webp, Format::Png], Format::Webp),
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
fn img_8_a_defaulted_output_names_the_preferred_output_it_replaced() -> TestResult {
    let image = Policy::builder().kind(Kind::Image).build()?;
    assert_eq!(image.unoffered_preference(), Some(Format::Webp));
    let pages = Policy::builder().kind(Kind::Pages).build()?;
    assert_eq!(pages.unoffered_preference(), None);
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
fn img_8_a_sixteen_bit_still_without_an_output_format_takes_png_which_holds_it() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .bit_depth(BitDepth::Sixteen)
        .build()?;
    assert_eq!(policy.output_format(), Format::Png);
    assert_eq!(opencdr_policy::output_refusal(&policy), None);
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
fn img_8_an_explicit_webp_is_refused_and_names_png_as_the_remedy() -> TestResult {
    let policy = Policy::from_pairs([("kind", "image"), ("output_format", "webp")])?;
    let rejection =
        output_refusal(&policy).ok_or("webp must be refused while it is not offered")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("output_format"));
    assert_eq!(rejection.allowed(), &[Format::Png]);
    assert_eq!(rejection.change(), "--output-format png");
    Ok(())
}

#[test]
fn dx_2_a_quality_or_lossless_refusal_names_the_remedy_that_drops_the_setting() -> TestResult {
    for (key, value, remedy) in [
        ("quality", "85", "--output-format png and drop --quality"),
        (
            "lossless",
            "true",
            "--output-format png and drop --lossless",
        ),
    ] {
        // No output named: the default stays WebP, and the remedy drops the setting that needs it.
        let defaulted = Policy::from_pairs([("kind", "image"), (key, value)])?;
        assert_eq!(defaulted.output_format(), Format::Webp, "{key} keeps WebP");
        assert_eq!(defaulted.unoffered_preference(), None);
        let rejection = output_refusal(&defaulted)
            .ok_or("a WebP setting must be refused while WebP is not offered")?;
        assert_eq!(rejection.code(), Code::OutputNotAvailable);
        assert_eq!(rejection.key(), Some("output_format"));
        assert_eq!(rejection.allowed(), &[Format::Png]);
        assert_eq!(rejection.change(), remedy, "{key} without an output");

        // Explicit webp with the setting: the same remedy.
        let explicit =
            Policy::from_pairs([("kind", "image"), ("output_format", "webp"), (key, value)])?;
        let rejection = output_refusal(&explicit).ok_or("explicit webp must be refused")?;
        assert_eq!(rejection.change(), remedy, "{key} with explicit webp");
    }
    Ok(())
}
