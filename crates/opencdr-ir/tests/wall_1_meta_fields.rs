//! WALL-1 and IMG-4: the metadata field mask (#181). The mask is `VerifierParams.meta_fields`, the decoder's
//! sixth argument and the policy's groups reduced to field bits. The mask word and the reserved bytes are
//! refused, the mode and the mask must agree, and the decoder's options and arguments are copied from the
//! very parameters they are built from. The golden layout of the parameters is in `wall_1_verifier_params.rs`.

mod common;

use std::error::Error;

use common::params::RawParams;
use opencdr_ir::{
    ColorSpace, DecoderOptions, IrError, Layout, MetaField, MetaFields, MetaMode, VerifierFlags,
    VerifierParams,
};

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn wall_1_mask_word_bits_14_and_15_and_reserved_bytes_are_typed_refusals() -> TestResult {
    // Bits 14 and 15 of the mask word are reserved.
    for meta in [0x4000, 0x8000, 0xC000] {
        let reserved = RawParams {
            meta,
            ..RawParams::canonical(0x0102)
        };
        assert_eq!(
            VerifierParams::from_bytes(&reserved.bytes()).err(),
            Some(IrError::ReservedMetaFieldBits),
            "mask word {meta:#06x}"
        );
    }
    // Bytes 26 to 31 are reserved: each one refused on its own.
    for index in 0..6 {
        let mut reserved = [0_u8; 6];
        if let Some(byte) = reserved.get_mut(index) {
            *byte = 1;
        }
        let params = RawParams {
            reserved,
            ..RawParams::canonical(0x0100)
        };
        assert_eq!(
            VerifierParams::from_bytes(&params.bytes()).err(),
            Some(IrError::ReservedParamsBytes),
            "byte {} of the params is reserved",
            26 + index
        );
    }
    Ok(())
}

#[test]
fn wall_1_mode_and_mask_must_agree_at_construction_and_at_from_bytes() -> TestResult {
    // Keep with an empty mask, and mode none with a mask bit: refused by the bytes and by the constructor.
    let keep_without_mask = RawParams::canonical(0x0102);
    assert_eq!(
        VerifierParams::from_bytes(&keep_without_mask.bytes()).err(),
        Some(IrError::MetaModeMaskMismatch),
        "keep with an empty mask"
    );
    let none_with_mask = RawParams {
        meta: 0x0001,
        ..RawParams::canonical(0x0100)
    };
    assert_eq!(
        VerifierParams::from_bytes(&none_with_mask.bytes()).err(),
        Some(IrError::MetaModeMaskMismatch),
        "mode none with a mask"
    );
    let rgb8 = VerifierFlags::new(false, MetaMode::None, false, false, Layout::Rgb8)?;
    assert_eq!(
        VerifierParams::new(2048, 2048, ColorSpace::Srgb, rgb8, 1, MetaFields::ALL).err(),
        Some(IrError::MetaModeMaskMismatch),
        "construction refuses the same pair"
    );
    Ok(())
}

#[test]
fn wall_1_the_mask_is_zero_exactly_under_mode_none_over_every_flags_and_mask_pair() -> TestResult {
    // Every canonical flags word (120) against every 14-bit mask (16,384): a pair is accepted exactly
    // when the mask is zero under mode none and non-zero under keep and external. Per mode there are 40
    // flags words (32 without the twin bit, 8 with it), so the accepted pairs are 40 + 2 × 40 × 16,383.
    let mut words = Vec::new();
    for bits in 0..=u16::MAX {
        if let Ok(flags) = VerifierFlags::from_u16(bits) {
            words.push(flags);
        }
    }
    assert_eq!(words.len(), 120);
    let mut accepted: u64 = 0;
    for flags in words {
        for mask in 0..=0x3FFF_u16 {
            let fields = MetaFields::from_wire(mask)?;
            if VerifierParams::new(2048, 2048, ColorSpace::Srgb, flags, 4_194_304, fields).is_ok() {
                accepted += 1;
            }
        }
    }
    assert_eq!(accepted, 40 + 2 * 40 * 16_383);
    Ok(())
}

#[test]
fn wall_1_decoder_options_and_arguments_are_copied_from_the_params_and_refused_when_wrong()
-> TestResult {
    // sRGB, RGB8, fit onto white, no mask: the options word and a zero sixth argument.
    let rgb8 = VerifierFlags::new(false, MetaMode::None, false, false, Layout::Rgb8)?;
    let fit_params = VerifierParams::new(
        2048,
        2048,
        ColorSpace::Srgb,
        rgb8,
        4_194_304,
        MetaFields::NONE,
    )?;
    let fit = DecoderOptions::from_params(&fit_params, false, false, 0x00FF_FFFF)?;
    assert_eq!(fit.to_u64(), 0xFFFF_FF00_0001_0100);
    assert_eq!(fit.flags(), fit_params.flags());
    assert_eq!(fit.color_space(), fit_params.color_space());
    assert_eq!(fit.meta_fields(), MetaFields::NONE);
    assert_eq!(fit.args().options(), 0xFFFF_FF00_0001_0100);
    assert_eq!(fit.args().meta_fields(), 0);
    assert_eq!(DecoderOptions::from_wire(0xFFFF_FF00_0001_0100, 0)?, fit);

    // The same layout with the camera mask: the options word carries the keep bits and the sixth
    // argument carries the mask, both copied from the very params.
    let keep = VerifierFlags::new(false, MetaMode::Keep, false, false, Layout::Rgb8)?;
    let camera = MetaFields::from_fields([MetaField::CameraMake, MetaField::CameraModel]);
    let keep_params = VerifierParams::new(2000, 2000, ColorSpace::Srgb, keep, 4_000_000, camera)?;
    let kept = DecoderOptions::from_params(&keep_params, false, false, 0x00FF_FFFF)?;
    assert_eq!(kept.to_u64(), 0xFFFF_FF00_0001_0102);
    assert_eq!(kept.args().meta_fields(), 0x0003);
    assert_eq!(
        DecoderOptions::from_wire(0xFFFF_FF00_0001_0102, 0x0003)?,
        kept
    );
    assert_eq!(
        DecoderOptions::from_wire(0xFFFF_FF00_0001_0102, 0).err(),
        Some(IrError::MetaModeMaskMismatch),
        "keep with an empty mask"
    );
    assert_eq!(
        DecoderOptions::from_wire(0xFFFF_FF00_0001_0100, 0x0001).err(),
        Some(IrError::MetaModeMaskMismatch),
        "mode none with a mask"
    );
    assert_eq!(
        DecoderOptions::from_wire(0xFFFF_FF00_0001_0102, -1).err(),
        Some(IrError::ReservedMetaFieldBits),
        "a negative sixth argument"
    );
    assert_eq!(
        DecoderOptions::from_wire(0xFFFF_FF00_0001_0102, 0x4000).err(),
        Some(IrError::ReservedMetaFieldBits),
        "bit 14 of the sixth argument"
    );

    // RGBA16, Display P3, oversize and background rejected: bits 32 and 33, colour 2 at bit 17.
    let rgba16 = VerifierFlags::new(false, MetaMode::None, false, false, Layout::Rgba16)?;
    let wide_params = VerifierParams::new(
        2048,
        2048,
        ColorSpace::DisplayP3,
        rgba16,
        4_194_304,
        MetaFields::NONE,
    )?;
    let strict = DecoderOptions::from_params(&wide_params, true, true, 0)?;
    assert_eq!(strict.to_u64(), 0x0000_0003_0002_0600);
    assert_eq!(DecoderOptions::from_wire(0x0000_0003_0002_0600, 0)?, strict);

    for bit in 34..=39 {
        assert_eq!(
            DecoderOptions::from_wire(1_u64 << bit, 0).err(),
            Some(IrError::ReservedOptionBits),
            "options bit {bit} is reserved"
        );
    }
    assert_eq!(
        DecoderOptions::from_wire(0x0000_0000_0001_0120, 0).err(),
        Some(IrError::UnknownFlags),
        "the flags of the options are the verifier's"
    );
    assert_eq!(
        DecoderOptions::from_wire(0x0000_0000_0003_0100, 0).err(),
        Some(IrError::ReservedColourSpace),
        "colour space 3 is reserved"
    );
    assert_eq!(
        DecoderOptions::from_wire(0x0000_0000_0000_0100, 0).err(),
        Some(IrError::UnknownColourSpace),
        "colour space 0 is unknown"
    );
    assert_eq!(
        DecoderOptions::from_params(&fit_params, false, false, 0x0100_0000).err(),
        Some(IrError::BackgroundOutOfRange)
    );
    Ok(())
}
