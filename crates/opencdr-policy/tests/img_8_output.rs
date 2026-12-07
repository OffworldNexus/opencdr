//! IMG-8, IMG-9 and IMG-12: the encoder is chosen and named by the kind, quality with a lossless,
//! PNG or TIFF output is a usage error, channels, depth and colour space come out as requested,
//! and any request an output cannot hold is refused from the policy alone, naming the setting and
//! the enabled outputs that could hold it.

use opencdr_ir::ColorSpace;
use opencdr_policy::{
    Background, BitDepth, Channels, Code, Format, Kind, Policy, UsageReason, output_refusal,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn usage_reason(result: Result<Policy, opencdr_policy::UsageError>) -> Result<UsageReason, String> {
    match result {
        Err(error) => Ok(error.reason()),
        Ok(policy) => Err(format!("expected a usage error, got {policy:?}")),
    }
}

#[test]
fn img_8_quality_with_pages_says_to_omit_it_and_never_names_webp() -> TestResult {
    let error = Policy::from_pairs([("kind", "pages"), ("quality", "85")])
        .err()
        .ok_or("quality with pages must be a usage error")?;
    assert_eq!(error.valid(), &["omit quality: pages are written as TIFF"]);
    assert!(!error.to_string().contains("webp"));
    Ok(())
}

#[test]
fn img_8_default_output_follows_the_kind_and_what_this_build_offers() -> TestResult {
    // WebP and PNG are offered: an image takes WebP (the first offered output that holds it, DX-1); an animation takes
    // PNG, since WebP holds one still until #316; pages have no offered output and stay TIFF, which is refused.
    let image = Policy::builder().kind(Kind::Image).build()?;
    let animation = Policy::builder().kind(Kind::Animation).build()?;
    let pages = Policy::builder().kind(Kind::Pages).build()?;
    assert_eq!(image.output_format(), Format::Webp);
    assert_eq!(animation.output_format(), Format::Png);
    assert_eq!(pages.output_format(), Format::Tiff);
    Ok(())
}

#[test]
fn img_8_webp_quality_default_is_seventy() -> TestResult {
    let policy = Policy::builder().kind(Kind::Image).build()?;
    assert_eq!(policy.quality(), 70);
    assert!(!policy.lossless());
    Ok(())
}

#[test]
fn img_8_lossless_webp_is_accepted_without_a_quality() -> TestResult {
    let policy = Policy::from_pairs([("kind", "image"), ("lossless", "true")])?;
    assert!(policy.lossless());
    assert_eq!(policy.output_format(), Format::Webp);
    Ok(())
}

#[test]
fn img_8_quality_with_lossless_is_a_usage_error_naming_quality() {
    let result = Policy::from_pairs([("kind", "image"), ("quality", "85"), ("lossless", "true")]);
    assert_eq!(usage_reason(result), Ok(UsageReason::QualityWithLossless));
}

#[test]
fn img_8_quality_with_png_output_is_a_usage_error_naming_the_valid_output() -> TestResult {
    let error = Policy::from_pairs([
        ("kind", "image"),
        ("output_format", "png"),
        ("quality", "85"),
    ])
    .err()
    .ok_or("quality with png must be a usage error")?;
    assert_eq!(error.reason(), UsageReason::QualityWithOutput);
    assert_eq!(error.key(), Some("quality"));
    assert_eq!(error.valid(), &["webp (lossy)", "jpeg"]);
    Ok(())
}

#[test]
fn img_8_quality_with_a_pages_alternative_is_a_usage_error_because_its_output_is_tiff() {
    let result = Policy::from_pairs([("kind", "pages"), ("quality", "85")]);
    assert_eq!(usage_reason(result), Ok(UsageReason::QualityWithOutput));
}

#[test]
fn img_8_lossless_with_tiff_implied_by_pages_is_a_usage_error() {
    let result = Policy::from_pairs([("kind", "pages"), ("lossless", "false")]);
    assert_eq!(usage_reason(result), Ok(UsageReason::LosslessWithOutput));
}

#[test]
fn img_8_the_encoder_named_by_the_policy_is_the_one_refusals_are_checked_against() -> TestResult {
    let policy = Policy::from_pairs([("kind", "animation"), ("output_format", "png")])?;
    assert_eq!(output_refusal(&policy), None);
    Ok(())
}

#[test]
fn img_9_sixteen_bit_webp_is_refused_and_names_bit_depth_with_the_outputs_that_can_hold_it()
-> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Webp)
        .bit_depth(BitDepth::Sixteen)
        .build()?;
    let rejection = output_refusal(&policy).ok_or("16-bit webp must be refused")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("bit_depth"));
    assert_eq!(rejection.allowed(), &[Format::Png]);
    Ok(())
}

#[test]
fn img_9_grey_webp_is_refused_and_names_channels() -> TestResult {
    let policy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Webp)
        .channels(Channels::Gray)
        .build()?;
    let rejection = output_refusal(&policy).ok_or("grey webp must be refused")?;
    assert_eq!(rejection.key(), Some("channels"));
    assert_eq!(rejection.allowed(), &[Format::Png]);
    Ok(())
}

#[test]
fn img_9_pages_are_refused_until_tiff_ships_and_no_output_is_listed() -> TestResult {
    let policy = Policy::builder().kind(Kind::Pages).build()?;
    let rejection = output_refusal(&policy).ok_or("pages must be refused in this release")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("output_format"));
    assert!(rejection.allowed().is_empty());
    assert_eq!(rejection.change(), "none in this release");
    Ok(())
}

#[test]
fn img_9_png_holds_sixteen_bit_grey_alpha_animation() -> TestResult {
    let policy = Policy::from_pairs([
        ("kind", "animation"),
        ("output_format", "png"),
        ("channels", "gray-alpha"),
        ("bit_depth", "16"),
    ])?;
    assert_eq!(output_refusal(&policy), None);
    Ok(())
}

#[test]
fn img_9_srgb_and_eight_bit_are_the_defaults() -> TestResult {
    let policy = Policy::builder().kind(Kind::Image).build()?;
    assert_eq!(policy.color_space(), ColorSpace::Srgb);
    assert_eq!(policy.bit_depth(), BitDepth::Eight);
    assert_eq!(policy.channels(), Channels::Auto);
    Ok(())
}

#[test]
fn img_9_display_p3_is_accepted_on_request() -> TestResult {
    let policy = Policy::from_pairs([("kind", "image"), ("color_space", "display-p3")])?;
    assert_eq!(policy.color_space(), ColorSpace::DisplayP3);
    Ok(())
}

#[test]
fn img_9_png_refuses_display_p3_from_the_policy_alone_and_names_srgb() -> TestResult {
    // The refusal is the capability of this build (no `cICP`/`iCCP` writer yet), so it is decided before any decoder.
    let policy = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .color_space(ColorSpace::DisplayP3)
        .build()?;
    let rejection = output_refusal(&policy).ok_or("PNG with Display P3 must be refused")?;
    assert_eq!(rejection.code(), Code::OutputNotAvailable);
    assert_eq!(rejection.key(), Some("color_space"));
    assert!(rejection.allowed().is_empty());
    let text = rejection.to_string();
    assert!(
        text.contains("--color-space srgb"),
        "the change names sRGB: {text}"
    );
    Ok(())
}

#[test]
fn img_9_png_holds_srgb_and_webp_holds_display_p3() -> TestResult {
    let png = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .color_space(ColorSpace::Srgb)
        .build()?;
    assert!(output_refusal(&png).is_none(), "PNG holds sRGB");
    assert!(
        Format::Webp.holds_colour(ColorSpace::DisplayP3),
        "WebP holds Display P3"
    );
    Ok(())
}

#[test]
fn img_9_reserved_colour_space_is_a_usage_error_listing_the_enabled_ones() -> TestResult {
    let error = Policy::from_pairs([("kind", "image"), ("color_space", "rec2020")])
        .err()
        .ok_or("a reserved colour space must be a usage error")?;
    assert_eq!(error.reason(), UsageReason::ReservedValue);
    assert_eq!(error.valid(), &["srgb", "display-p3"]);
    Ok(())
}

#[test]
fn img_12_background_is_white_by_default_and_reject_is_a_choice() -> TestResult {
    let flattened = Policy::builder().kind(Kind::Image).build()?;
    assert_eq!(flattened.background(), Background::Colour(0x00FF_FFFF));
    let strict = Policy::from_pairs([("kind", "image"), ("background", "reject")])?;
    assert_eq!(strict.background(), Background::Reject);
    Ok(())
}

#[test]
fn img_12_alpha_is_kept_when_the_output_can_hold_it() -> TestResult {
    let policy = Policy::from_pairs([
        ("kind", "image"),
        ("channels", "rgba"),
        ("output_format", "png"),
    ])?;
    assert_eq!(output_refusal(&policy), None);
    let automatic = Policy::from_pairs([("kind", "image"), ("output_format", "png")])?;
    assert_eq!(output_refusal(&automatic), None);
    Ok(())
}

#[test]
fn img_12_grey_alpha_on_webp_is_refused_and_names_channels() -> TestResult {
    let policy = Policy::from_pairs([
        ("kind", "image"),
        ("output_format", "webp"),
        ("channels", "gray-alpha"),
    ])?;
    let rejection = output_refusal(&policy).ok_or("grey-alpha webp must be refused")?;
    assert_eq!(rejection.key(), Some("channels"));
    assert_eq!(rejection.allowed(), &[Format::Png]);
    Ok(())
}
