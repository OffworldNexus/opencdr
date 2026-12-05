//! IMG-9: an attempt's verifier parameters and decoder and encoder options carry exactly the
//! channels, bit depth, colour space, metadata and box the policy asked for, and the alpha twin
//! only where the channels say `auto`. The golden words are those of `proofs/OpenCDR/IR/Spec.lean`,
//! worked out by hand (the `opencdr-ir` golden test uses the same words).

use opencdr_ir::{ColorSpace, Layout};
use opencdr_policy::{
    AttemptParams, Background, BitDepth, Channels, Code, Format, Kind, MetaGroup, MetaMode,
    MetadataMode, Oversize, Policy,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `Params.bytes` for sRGB, RGB8, the 2048 × 2048 box and 4,194,304 pixels; flags `0x0100`.
const RGB8_BOX_2048: [u8; 24] = [
    0x01, 0x00, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// `auto` channels on the 2000 box: flags `0x0110`, the twin bit set.
const TWIN_BOX_2000: [u8; 24] = [
    0x01, 0x00, 0x01, 0x00, 0xD0, 0x07, 0x00, 0x00, 0xD0, 0x07, 0x00, 0x00, 0x01, 0x00, 0x10, 0x01,
    0x00, 0x09, 0x3D, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Display P3, RGBA16 through PNG, the whole box: flags `0x0600`.
const RGBA16_P3_FULL_BOX: [u8; 24] = [
    0x01, 0x00, 0x01, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x02, 0x00, 0x00, 0x06,
    0x01, 0x00, 0xFE, 0xFF, 0x00, 0x00, 0x00, 0x00,
];

/// The attempt of a policy built from these four keys, through PNG or WebP as given.
fn attempt(
    kind: Kind,
    output: Format,
    channels: Channels,
    depth: BitDepth,
) -> Result<AttemptParams, Box<dyn std::error::Error>> {
    Ok(Policy::builder()
        .kind(kind)
        .output_format(output)
        .channels(channels)
        .bit_depth(depth)
        .build()?
        .attempt_params()?)
}

#[test]
fn img_9_the_policy_words_are_the_spec_golden_words() -> TestResult {
    let plain = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Rgb)
        .max_dimensions(2048, 2048)
        .build()?
        .attempt_params()?;
    assert_eq!(plain.verifier().to_bytes(), RGB8_BOX_2048);
    // White background, no oversize rejection, sRGB: 0xFFFFFF at bits 40-63, colour 1 at bit 16.
    assert_eq!(plain.decoder().to_u64(), 0xFFFF_FF00_0001_0100);
    assert_eq!(plain.encoder().to_u64(), 0, "lossy WebP, no metadata");

    let twin = Policy::builder()
        .kind(Kind::Image)
        .max_dimensions(2000, 2000)
        .build()?
        .attempt_params()?;
    assert_eq!(twin.verifier().to_bytes(), TWIN_BOX_2000);
    assert_eq!(twin.decoder().to_u64(), 0xFFFF_FF00_0001_0110);

    let wide = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .channels(Channels::Rgba)
        .bit_depth(BitDepth::Sixteen)
        .color_space(ColorSpace::DisplayP3)
        .build()?
        .attempt_params()?;
    assert_eq!(wide.verifier().to_bytes(), RGBA16_P3_FULL_BOX);
    assert_eq!(
        wide.encoder().to_u64(),
        1,
        "PNG is lossless by construction"
    );
    Ok(())
}

#[test]
fn img_9_auto_sets_the_twin_only_on_an_rgb_base() -> TestResult {
    let auto8 = attempt(Kind::Image, Format::Webp, Channels::Auto, BitDepth::Eight)?;
    assert_eq!(auto8.verifier().flags().layout(), Layout::Rgb8);
    assert!(auto8.verifier().flags().alpha_optional());

    let auto16 = attempt(Kind::Image, Format::Png, Channels::Auto, BitDepth::Sixteen)?;
    assert_eq!(auto16.verifier().flags().layout(), Layout::Rgb16);
    assert!(auto16.verifier().flags().alpha_optional());

    for (channels, depth, layout) in [
        (Channels::Rgb, BitDepth::Eight, Layout::Rgb8),
        (Channels::Rgba, BitDepth::Eight, Layout::Rgba8),
        (Channels::Gray, BitDepth::Eight, Layout::Gray8),
        (Channels::GrayAlpha, BitDepth::Eight, Layout::GrayAlpha8),
        (Channels::Gray, BitDepth::Sixteen, Layout::Gray16),
        (Channels::GrayAlpha, BitDepth::Sixteen, Layout::GrayAlpha16),
    ] {
        let explicit = attempt(Kind::Image, Format::Png, channels, depth)?;
        assert_eq!(explicit.verifier().flags().layout(), layout);
        assert!(
            !explicit.verifier().flags().alpha_optional(),
            "explicit {} sets no twin bit",
            layout.code()
        );
    }
    Ok(())
}

#[test]
fn img_9_display_p3_reaches_the_verifier_and_the_decoder() -> TestResult {
    let p3 = Policy::builder()
        .kind(Kind::Image)
        .color_space(ColorSpace::DisplayP3)
        .build()?
        .attempt_params()?;
    assert_eq!(p3.verifier().color_space(), ColorSpace::DisplayP3);
    assert_eq!(p3.decoder().color_space(), ColorSpace::DisplayP3);
    assert_eq!((p3.decoder().to_u64() >> 16) & 0xFFFF, 2);
    Ok(())
}

#[test]
fn img_9_metadata_keep_and_external_set_their_own_bits() -> TestResult {
    let keep = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Rgb)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Camera])
        .build()?
        .attempt_params()?;
    assert_eq!(keep.verifier().flags().metadata(), MetaMode::Keep);
    assert_eq!(keep.verifier().flags().to_u16() & 0x0006, 0b0010);
    assert!(
        keep.encoder().write_metadata(),
        "keep writes into the output"
    );

    let external = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Rgb)
        .metadata(MetadataMode::External)
        .metadata_groups([MetaGroup::Camera])
        .build()?
        .attempt_params()?;
    assert_eq!(external.verifier().flags().metadata(), MetaMode::External);
    assert!(
        !external.encoder().write_metadata(),
        "external returns the fields typed, beside a clean file"
    );
    Ok(())
}

#[test]
fn img_9_background_and_oversize_reach_the_decoder_options() -> TestResult {
    let reject = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Rgb)
        .background(Background::Reject)
        .oversize(Oversize::Reject)
        .build()?
        .attempt_params()?;
    assert!(reject.decoder().background_reject());
    assert!(reject.decoder().oversize_reject());
    assert_eq!(reject.decoder().background_rgb(), 0);

    let colour = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Rgb)
        .background(Background::Colour(0x0012_3456))
        .build()?
        .attempt_params()?;
    assert!(!colour.decoder().background_reject());
    assert_eq!(colour.decoder().background_rgb(), 0x0012_3456);
    Ok(())
}

#[test]
fn img_9_bit_depth_and_channels_the_output_cannot_hold_are_refused() -> TestResult {
    let sixteen_webp = Policy::builder()
        .kind(Kind::Image)
        .bit_depth(BitDepth::Sixteen)
        .build()?
        .attempt_params()
        .err()
        .ok_or("16-bit WebP must not yield parameters")?;
    assert_eq!(sixteen_webp.code(), Code::OutputNotAvailable);
    assert_eq!(sixteen_webp.key(), Some("bit_depth"));

    let gray_webp = Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Gray)
        .build()?
        .attempt_params()
        .err()
        .ok_or("gray WebP must not yield parameters")?;
    assert_eq!(gray_webp.code(), Code::OutputNotAvailable);
    assert_eq!(gray_webp.key(), Some("channels"));
    Ok(())
}
