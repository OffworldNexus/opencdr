//! WALL-1, IMG-5 and IMG-9: `VerifierParams` (32 bytes since #181) and the verifier's flags have one
//! canonical encoding. The golden words below are worked out by hand from `Params.bytes` and
//! `Params.flags` in `proofs/OpenCDR/IR/Spec.lean` and `docs/design/ir-proofs.md` §2.1 (little-endian
//! fields, bits as ADR-0002 decision 8 fixes them), never computed from this crate, so a wrong encoder
//! cannot pass its own test. Every non-canonical value is a typed refusal. The metadata mask and the
//! decoder's arguments are in `wall_1_meta_fields.rs`.

mod common;

use std::error::Error;

use common::params::RawParams;
use opencdr_ir::{
    CONTROL_WINDOW, ColorSpace, EncoderOptions, IrError, Layout, MetaField, MetaFields, MetaMode,
    VERIFIER_PARAMS_BYTES, VERIFIER_STATE_BYTES, VerifierFlags, VerifierParams, WINDOW_BYTES,
    WINDOW_FRAME_AT, WINDOW_STATE_AT,
};

type TestResult = Result<(), Box<dyn Error>>;

/// `Params.bytes` for sRGB, RGB8, a 2048 × 2048 box and 4,194,304 pixels; flags `0x0100`; no mask.
const RGB8_BOX_2048: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// `channels = auto` on the 2000 box: flags `0x0110` (bit 4, the alpha twin); no mask.
const RGB8_TWIN_BOX_2000: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0xD0, 0x07, 0x00, 0x00, 0xD0, 0x07, 0x00, 0x00, 0x01, 0x00, 0x10, 0x01,
    0x00, 0x09, 0x3D, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// `keep` with the `camera` mask (fields 1 and 2) on the 2000 box: flags `0x0102`, mask `0x0003`.
const KEEP_CAMERA_BOX_2000: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0xD0, 0x07, 0x00, 0x00, 0xD0, 0x07, 0x00, 0x00, 0x01, 0x00, 0x02, 0x01,
    0x00, 0x09, 0x3D, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Display P3, RGBA16, the whole 65,535 box: flags `0x0600`, pixels 65,535² = `0xFFFE_0001`; no mask.
const RGBA16_P3_FULL_BOX: [u8; 32] = [
    0x01, 0x00, 0x01, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x00, 0x02, 0x00, 0x00, 0x06,
    0x01, 0x00, 0xFE, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[test]
fn wall_1_golden_words_of_the_lean_params_encoding() -> TestResult {
    let rgb8 = VerifierFlags::new(false, MetaMode::None, false, false, Layout::Rgb8)?;
    let plain = VerifierParams::new(
        2048,
        2048,
        ColorSpace::Srgb,
        rgb8,
        4_194_304,
        MetaFields::NONE,
    )?;
    assert_eq!(plain.to_bytes(), RGB8_BOX_2048);
    assert_eq!(VerifierParams::from_bytes(&RGB8_BOX_2048)?, plain);

    let twin_flags = VerifierFlags::new(false, MetaMode::None, false, true, Layout::Rgb8)?;
    let twin = VerifierParams::new(
        2000,
        2000,
        ColorSpace::Srgb,
        twin_flags,
        4_000_000,
        MetaFields::NONE,
    )?;
    assert_eq!(twin.to_bytes(), RGB8_TWIN_BOX_2000);
    assert_eq!(VerifierParams::from_bytes(&RGB8_TWIN_BOX_2000)?, twin);

    let keep = VerifierFlags::new(false, MetaMode::Keep, false, false, Layout::Rgb8)?;
    let camera = MetaFields::from_fields([MetaField::CameraMake, MetaField::CameraModel]);
    let kept = VerifierParams::new(2000, 2000, ColorSpace::Srgb, keep, 4_000_000, camera)?;
    assert_eq!(kept.to_bytes(), KEEP_CAMERA_BOX_2000);
    assert_eq!(VerifierParams::from_bytes(&KEEP_CAMERA_BOX_2000)?, kept);
    assert_eq!(kept.meta_fields(), camera);

    let wide_flags = VerifierFlags::new(false, MetaMode::None, false, false, Layout::Rgba16)?;
    let wide = VerifierParams::new(
        65_535,
        65_535,
        ColorSpace::DisplayP3,
        wide_flags,
        0xFFFE_0001,
        MetaFields::NONE,
    )?;
    assert_eq!(wide.to_bytes(), RGBA16_P3_FULL_BOX);
    assert_eq!(VerifierParams::from_bytes(&RGBA16_P3_FULL_BOX)?, wide);
    Ok(())
}

#[test]
fn wall_1_the_verifier_window_is_params_then_state_then_one_frame() -> TestResult {
    // The window the verifier reads: parameters at 0, state at 32, the control frame at 96, 4,192 bytes.
    // The host core and the verifier module share these constants (ADR-0001 decision 6, #181).
    assert_eq!(VERIFIER_PARAMS_BYTES, 32);
    assert_eq!(VERIFIER_STATE_BYTES, 64);
    assert_eq!(CONTROL_WINDOW, 4_096);
    assert_eq!(WINDOW_STATE_AT, VERIFIER_PARAMS_BYTES);
    assert_eq!(WINDOW_FRAME_AT, 32 + 64);
    assert_eq!(WINDOW_BYTES, 4_192);
    assert_eq!(WINDOW_BYTES, WINDOW_FRAME_AT + CONTROL_WINDOW);
    Ok(())
}

#[test]
fn wall_1_a_non_canonical_params_word_is_a_typed_refusal() -> TestResult {
    let mut long = RawParams::canonical(0x0100).bytes();
    long.push(0);
    assert_eq!(
        VerifierParams::from_bytes(&long).err(),
        Some(IrError::ParamsLength)
    );
    let short: Vec<u8> = RawParams::canonical(0x0100)
        .bytes()
        .into_iter()
        .take(31)
        .collect();
    assert_eq!(
        VerifierParams::from_bytes(&short).err(),
        Some(IrError::ParamsLength)
    );
    assert_eq!(
        VerifierParams::from_bytes(
            &RawParams {
                ir_version: 2,
                ..RawParams::canonical(0x0100)
            }
            .bytes()
        )
        .err(),
        Some(IrError::UnsupportedVersion)
    );
    assert_eq!(
        VerifierParams::from_bytes(
            &RawParams {
                kind: 2,
                ..RawParams::canonical(0x0100)
            }
            .bytes()
        )
        .err(),
        Some(IrError::UnsupportedKind)
    );
    for side in [0, 65_536] {
        let width = RawParams {
            width: side,
            ..RawParams::canonical(0x0100)
        };
        assert_eq!(
            VerifierParams::from_bytes(&width.bytes()).err(),
            Some(IrError::SideOutOfRange),
            "width {side}"
        );
        let height = RawParams {
            height: side,
            ..RawParams::canonical(0x0100)
        };
        assert_eq!(
            VerifierParams::from_bytes(&height.bytes()).err(),
            Some(IrError::SideOutOfRange),
            "height {side}"
        );
    }
    let no_pixels = RawParams {
        pixels: 0,
        ..RawParams::canonical(0x0100)
    };
    assert_eq!(
        VerifierParams::from_bytes(&no_pixels.bytes()).err(),
        Some(IrError::PixelsOutOfRange)
    );
    Ok(())
}

#[test]
fn wall_1_unknown_colour_spaces_and_flags_are_typed_refusals() -> TestResult {
    for (colour, expected) in [
        (0, IrError::UnknownColourSpace),
        (3, IrError::ReservedColourSpace),
        (8, IrError::ReservedColourSpace),
        (9, IrError::UnknownColourSpace),
    ] {
        let params = RawParams {
            colour,
            ..RawParams::canonical(0x0100)
        };
        assert_eq!(
            VerifierParams::from_bytes(&params.bytes()).err(),
            Some(expected),
            "colour space {colour}"
        );
    }
    // Bits 5, 6 and 7 are reserved: each refused alone, and with a canonical layout beside it.
    for (flags, what) in [
        (0x0120, "bit 5"),
        (0x0140, "bit 6 beside layout 1"),
        (0x0040, "bit 6 alone"),
        (0x0180, "bit 7"),
    ] {
        assert_eq!(
            VerifierParams::from_bytes(&RawParams::canonical(flags).bytes()).err(),
            Some(IrError::UnknownFlags),
            "{what} is reserved"
        );
    }
    assert_eq!(
        VerifierParams::from_bytes(&RawParams::canonical(0x0106).bytes()).err(),
        Some(IrError::UnknownMetaMode),
        "metadata 3 is no mode"
    );
    assert_eq!(
        VerifierParams::from_bytes(&RawParams::canonical(0x0000).bytes()).err(),
        Some(IrError::UnknownLayout),
        "layout 0"
    );
    assert_eq!(
        VerifierParams::from_bytes(&RawParams::canonical(0x0900).bytes()).err(),
        Some(IrError::UnknownLayout),
        "layout 9"
    );
    Ok(())
}

#[test]
fn wall_1_every_canonical_flags_word_round_trips_and_only_120_exist() -> TestResult {
    // Exhaustive over all 65,536 words: a word is canonical exactly when it reads, and every
    // canonical word writes back to itself. Canonical = 8 layouts × 3 metadata modes × 2 × 2
    // (animation, pages) without the twin bit, plus the twin bit on the two RGB layouts.
    let mut canonical_words = 0_u32;
    for bits in 0..=u16::MAX {
        if let Ok(flags) = VerifierFlags::from_u16(bits) {
            assert_eq!(flags.to_u16(), bits, "word {bits:#06x} must round-trip");
            canonical_words += 1;
        }
    }
    assert_eq!(canonical_words, 120);
    Ok(())
}

#[test]
fn img_9_the_alpha_twin_is_admitted_only_on_rgb8_and_rgb16() -> TestResult {
    for layout in [Layout::Rgb8, Layout::Rgb16] {
        VerifierFlags::new(false, MetaMode::None, false, true, layout)?;
    }
    for layout in [
        Layout::Rgba8,
        Layout::Gray8,
        Layout::GrayAlpha8,
        Layout::Rgba16,
        Layout::Gray16,
        Layout::GrayAlpha16,
    ] {
        assert_eq!(
            VerifierFlags::new(false, MetaMode::None, false, true, layout).err(),
            Some(IrError::AlphaTwinLayout),
            "layout {} has no twin",
            layout.code()
        );
    }
    // The gray layouts are never twins, with or without the flag, so `channels = gray` sets no
    // alpha bit.
    let gray = VerifierFlags::new(false, MetaMode::None, false, false, Layout::Gray8)?;
    assert_eq!(gray.to_u16() & 0x0010, 0);
    Ok(())
}

#[test]
fn img_5_pages_and_animation_set_exactly_their_own_bit() -> TestResult {
    let pages = VerifierFlags::new(false, MetaMode::None, true, false, Layout::Rgb8)?;
    assert_eq!(pages.to_u16() & 0x00FF, 0b0000_1000, "pages is bit 3 alone");
    let animation = VerifierFlags::new(true, MetaMode::None, false, false, Layout::Rgb8)?;
    assert_eq!(
        animation.to_u16() & 0x00FF,
        0b0000_0001,
        "animation is bit 0 alone"
    );
    assert_eq!(
        VerifierFlags::from_u16(0x0108)?,
        pages,
        "bit 3 reads back as pages"
    );
    Ok(())
}

#[test]
fn wall_1_encoder_options_golden_words_and_refusals() -> TestResult {
    assert_eq!(EncoderOptions::new(true, false).to_u64(), 0b01);
    assert_eq!(EncoderOptions::new(false, true).to_u64(), 0b10);
    assert_eq!(
        EncoderOptions::from_u64(0b11)?,
        EncoderOptions::new(true, true)
    );
    assert_eq!(
        EncoderOptions::from_u64(0b100).err(),
        Some(IrError::ReservedOptionBits)
    );
    Ok(())
}
