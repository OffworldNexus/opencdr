//! IMG-9: an attempt's verifier parameters and decoder and encoder options carry exactly the channels,
//! bit depth, colour space, metadata mode, field mask and box the policy asked for, and the alpha twin
//! only where the channels say `auto`. The golden words are those of `proofs/OpenCDR/IR/Spec.lean` and
//! `docs/design/ir-proofs.md` §2.1 (32 bytes since #181), worked out by hand; the `opencdr-ir` golden
//! test uses the same words.

use opencdr_ir::{ColorSpace, Layout};
use opencdr_policy::{
    AttemptParams, Background, BitDepth, Channels, Code, Format, Kind, MetaGroup, MetaMode,
    MetadataMode, Oversize, Policy,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `Params.bytes` for sRGB, RGB8, the 2048 × 2048 box and 4,194,304 pixels; flags `0x0100`; no mask.
const RGB8_BOX_2048: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// `auto` channels on the 2000 box: flags `0x0110`, the twin bit set; no mask.
const TWIN_BOX_2000: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0xD0, 0x07, 0x00, 0x00, 0xD0, 0x07, 0x00, 0x00, 0x01, 0x00, 0x10, 0x01,
    0x00, 0x09, 0x3D, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// `keep` with the `camera` group on the 2000 box, RGB8: flags `0x0102`, mask `0x0003` (fields 1 and 2).
const KEEP_CAMERA_BOX_2000: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0xD0, 0x07, 0x00, 0x00, 0xD0, 0x07, 0x00, 0x00, 0x01, 0x00, 0x02, 0x01,
    0x00, 0x09, 0x3D, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Display P3, RGBA16 through PNG, the whole box: flags `0x0600`; no mask.
const RGBA16_P3_FULL_BOX: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x02, 0x00, 0x00, 0x06,
    0x01, 0x00, 0xFE, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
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

/// The image policy that keeps the `camera` group, on the 2000 box, RGB8.
fn keep_camera() -> Result<AttemptParams, Box<dyn std::error::Error>> {
    Ok(Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .channels(Channels::Rgb)
        .max_dimensions(2000, 2000)
        .metadata(MetadataMode::Keep)
        .metadata_groups([MetaGroup::Camera])
        .build()?
        .attempt_params()?)
}

#[test]
fn img_9_the_policy_words_are_the_spec_golden_words() -> TestResult {
    let plain = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .channels(Channels::Rgb)
        .max_dimensions(2048, 2048)
        .build()?
        .attempt_params()?;
    assert_eq!(plain.verifier().to_bytes(), RGB8_BOX_2048);
    // White background, no oversize rejection, sRGB: 0xFFFFFF at bits 40-63, colour 1 at bit 16.
    assert_eq!(plain.decoder().to_u64(), 0xFFFF_FF00_0001_0100);
    assert_eq!(
        plain.decoder().args().meta_fields(),
        0,
        "no mask under mode none"
    );
    assert_eq!(plain.encoder().to_u64(), 1, "PNG is lossless, no metadata");

    let twin = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .max_dimensions(2000, 2000)
        .build()?
        .attempt_params()?;
    assert_eq!(twin.verifier().to_bytes(), TWIN_BOX_2000);
    assert_eq!(twin.decoder().to_u64(), 0xFFFF_FF00_0001_0110);

    // PNG with Display P3 is refused by the policy until the colour work adds the profile, so this golden word is
    // checked on the IR's own constructor, and the refusal is checked on the policy.
    let flags = opencdr_ir::VerifierFlags::new(
        false,
        opencdr_ir::MetaMode::None,
        false,
        false,
        Layout::Rgba16,
    )
    .map_err(|e| format!("{e:?}"))?;
    let wide = opencdr_ir::VerifierParams::new(
        opencdr_ir::MAX_SIDE,
        opencdr_ir::MAX_SIDE,
        ColorSpace::DisplayP3,
        flags,
        0xFFFE_0001,
        opencdr_ir::MetaFields::from_fields(std::iter::empty()),
    )
    .map_err(|e| format!("{e:?}"))?;
    assert_eq!(wide.to_bytes(), RGBA16_P3_FULL_BOX);
    let refused = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .channels(Channels::Rgba)
        .bit_depth(BitDepth::Sixteen)
        .color_space(ColorSpace::DisplayP3)
        .build()?
        .attempt_params();
    assert!(
        refused.is_err(),
        "PNG with Display P3 is refused until the colour work"
    );
    Ok(())
}

#[test]
fn img_9_keep_with_camera_carries_the_mask_into_the_verifier_and_the_decoder() -> TestResult {
    let kept = keep_camera()?;
    assert_eq!(kept.verifier().to_bytes(), KEEP_CAMERA_BOX_2000);
    assert_eq!(kept.verifier().meta_fields(), kept.decoder().meta_fields());
    assert_eq!(kept.decoder().to_u64(), 0xFFFF_FF00_0001_0102);
    let args = kept.decoder().args();
    assert_eq!(args.options(), kept.decoder().to_u64());
    assert_eq!(
        args.meta_fields(),
        0x0003,
        "the decoder's sixth argument is the mask"
    );
    assert_eq!(
        kept.encoder().to_u64(),
        3,
        "PNG is lossless; keep writes the metadata into the output"
    );
    Ok(())
}

#[test]
fn img_9_auto_sets_the_twin_only_on_an_rgb_base() -> TestResult {
    let auto8 = attempt(Kind::Image, Format::Png, Channels::Auto, BitDepth::Eight)?;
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
fn img_9_display_p3_is_refused_until_an_output_holds_it() -> TestResult {
    let refusal = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .color_space(ColorSpace::DisplayP3)
        .build()?
        .attempt_params()
        .err()
        .ok_or("PNG must not hold Display P3 in this build")?;
    assert_eq!(refusal.code(), Code::OutputNotAvailable);
    assert_eq!(refusal.key(), Some("color_space"));
    Ok(())
}

#[test]
fn img_9_metadata_modes_and_their_masks_are_set_together() -> TestResult {
    let keep = keep_camera()?;
    assert_eq!(keep.verifier().flags().metadata(), MetaMode::Keep);
    assert_eq!(keep.verifier().flags().to_u16() & 0x0006, 0b0010);
    assert_eq!(keep.verifier().meta_fields().to_wire(), 0x0003);
    assert!(
        keep.encoder().write_metadata(),
        "keep writes into the output"
    );
    let refusal = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .channels(Channels::Rgb)
        .metadata(MetadataMode::External)
        .metadata_groups([MetaGroup::Camera])
        .build()?
        .attempt_params()
        .err()
        .ok_or("external metadata must be refused: no sidecar in this release")?;
    assert_eq!(refusal.code(), Code::OutputNotAvailable);
    assert_eq!(refusal.key(), Some("metadata"));
    Ok(())
}

#[test]
fn img_9_background_and_oversize_reach_the_decoder_options() -> TestResult {
    let reject = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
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
        .output_format(Format::Png)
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
        .output_format(Format::Webp)
        .bit_depth(BitDepth::Sixteen)
        .build()?
        .attempt_params()
        .err()
        .ok_or("16-bit WebP must not yield parameters")?;
    assert_eq!(sixteen_webp.code(), Code::OutputNotAvailable);
    assert_eq!(sixteen_webp.key(), Some("bit_depth"));

    let gray_webp = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Webp)
        .channels(Channels::Gray)
        .build()?
        .attempt_params()
        .err()
        .ok_or("gray WebP must not yield parameters")?;
    assert_eq!(gray_webp.code(), Code::OutputNotAvailable);
    assert_eq!(gray_webp.key(), Some("channels"));
    Ok(())
}
