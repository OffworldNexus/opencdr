//! The decoder's and the encoder's `options` words, and the decoder's arguments (ADR-0001 decisions 3
//! and 6, ADR-0002 decision 8, design §4.2).
//!
//! The decoder's word carries the verifier's flags and colour space, and its sixth argument carries the
//! verifier's field mask. [`DecoderOptions::from_params`] copies all three from the very
//! [`VerifierParams`] the attempt verifies with, so the decoder and the verifier cannot disagree.
//! [`DecoderArgs`] is the host's side of the call, and [`DecoderOptions::from_wire`] is the guest's:
//! the guest parses the two values it was given and refuses what the host could not have produced.
//! [`EncoderOptions::from_u64`] is a wire parser for golden vectors and hostile guests. The host core
//! takes its options from the `AttemptParams` that `opencdr-policy` builds.

use crate::error::IrError;
use crate::flags::VerifierFlags;
use crate::layout::ColorSpace;
use crate::meta_fields::MetaFields;
use crate::params::VerifierParams;

/// Options bits 34 to 39, which are bits 2 to 7 of the word's fifth byte. Bits 34 to 36 are the tone-mapping code,
/// of which only `0` is valid in 0.1.x (`1` to `3` are reserved for HDR, owner decision #258; `4` to `7` are unknown),
/// and bits 37 to 39 are reserved. Any bit of the byte set is `ReservedOptionBits`, which a decoder reports as
/// status `6`.
const OPTION_RESERVED_BYTE: u8 = 0b1111_1100;
/// Options bit 32 (bit 0 of the fifth byte): reject a page over its box instead of fitting it.
const OPTION_OVERSIZE_REJECT: u8 = 0b0000_0001;
/// Options bit 33 (bit 1 of the fifth byte): reject a source with alpha the layout cannot carry.
const OPTION_BACKGROUND_REJECT: u8 = 0b0000_0010;
/// The largest background colour, `0xRRGGBB`, which the word carries in bits 40 to 63.
const BACKGROUND_MAX: u32 = 0x00FF_FFFF;

/// The decoder's options: bits 0 to 15 the verifier's flags, bits 16 to 31 the colour space, bit 32
/// oversize reject, bit 33 background reject, bits 34 to 36 the tone-mapping code (`0` only in 0.1.x), bits 37 to 39 reserved (zero), bits 40 to 63 the
/// background colour `0xRRGGBB`. The field mask is not in the word: it is the decoder's sixth argument
/// (see [`DecoderArgs`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecoderOptions {
    flags: VerifierFlags,
    color_space: ColorSpace,
    oversize_reject: bool,
    background_reject: bool,
    background_rgb: u32,
    meta_fields: MetaFields,
}

impl DecoderOptions {
    /// The decoder's options for the attempt `params` verifies. The flags, the colour space and the
    /// field mask are read from `params`, so they match the verifier's by construction.
    ///
    /// # Errors
    ///
    /// `BackgroundOutOfRange` for a colour above `0xFFFFFF`.
    pub fn from_params(
        params: &VerifierParams,
        oversize_reject: bool,
        background_reject: bool,
        background_rgb: u32,
    ) -> Result<Self, IrError> {
        if background_rgb > BACKGROUND_MAX {
            return Err(IrError::BackgroundOutOfRange);
        }
        Ok(Self {
            flags: params.flags(),
            color_space: params.color_space(),
            oversize_reject,
            background_reject,
            background_rgb,
            meta_fields: params.meta_fields(),
        })
    }

    /// The guest's side: parses the options word and the sixth argument, refusing anything the host
    /// could not have produced.
    ///
    /// # Errors
    ///
    /// `ReservedMetaFieldBits` for a negative mask or one above `0x3FFF`, `ReservedOptionBits` for any
    /// of bits 34 to 39, `MetaModeMaskMismatch` when the mask is empty under a keeping mode or non-empty
    /// under `none`, then the errors of [`VerifierFlags::from_u16`] and [`ColorSpace::from_code`], and
    /// `ColourTooShallow` when the colour space does not fit the layout.
    pub fn from_wire(options: u64, meta_fields: i32) -> Result<Self, IrError> {
        let meta_fields = MetaFields::from_arg(meta_fields)?;
        let [
            flag_lo,
            flag_hi,
            colour_lo,
            colour_hi,
            high,
            back_lo,
            back_mid,
            back_hi,
        ] = options.to_le_bytes();
        if high & OPTION_RESERVED_BYTE != 0 {
            return Err(IrError::ReservedOptionBits);
        }
        let flags = VerifierFlags::from_u16(u16::from_le_bytes([flag_lo, flag_hi]))?;
        let color_space = ColorSpace::from_code(u16::from_le_bytes([colour_lo, colour_hi]))?;
        color_space.check_fits(flags.layout())?;
        if !flags.metadata_mask_ok(meta_fields) {
            return Err(IrError::MetaModeMaskMismatch);
        }
        Ok(Self {
            flags,
            color_space,
            oversize_reject: high & OPTION_OVERSIZE_REJECT != 0,
            background_reject: high & OPTION_BACKGROUND_REJECT != 0,
            background_rgb: u32::from_le_bytes([back_lo, back_mid, back_hi, 0]),
            meta_fields,
        })
    }

    /// The options word (the field mask is not in it).
    #[must_use]
    pub fn to_u64(self) -> u64 {
        u64::from(self.flags.to_u16())
            | (u64::from(self.color_space.code()) << 16)
            | (u64::from(self.oversize_reject) << 32)
            | (u64::from(self.background_reject) << 33)
            | (u64::from(self.background_rgb) << 40)
    }

    /// The host's side of the call: the options word and the sixth argument, both from these options.
    #[must_use]
    pub fn args(self) -> DecoderArgs {
        DecoderArgs {
            options: self.to_u64(),
            meta_fields: i32::from(self.meta_fields.to_wire()),
        }
    }

    /// The verifier's flags, bits 0 to 15.
    #[must_use]
    pub const fn flags(self) -> VerifierFlags {
        self.flags
    }

    /// The colour space, bits 16 to 31.
    #[must_use]
    pub const fn color_space(self) -> ColorSpace {
        self.color_space
    }

    /// Whether a page over its box is refused rather than fitted (bit 32).
    #[must_use]
    pub const fn oversize_reject(self) -> bool {
        self.oversize_reject
    }

    /// Whether a source with alpha the layout cannot carry is refused (bit 33).
    #[must_use]
    pub const fn background_reject(self) -> bool {
        self.background_reject
    }

    /// The background colour, `0xRRGGBB` (bits 40 to 63).
    #[must_use]
    pub const fn background_rgb(self) -> u32 {
        self.background_rgb
    }

    /// The field mask the decoder may emit: the verifier's own mask.
    #[must_use]
    pub const fn meta_fields(self) -> MetaFields {
        self.meta_fields
    }
}

/// The arguments `opencdr_decode` takes from the host beyond its dimensions: the options word and the
/// field mask, the sixth argument (`meta_fields: i32`, ADR-0001 decision 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecoderArgs {
    options: u64,
    meta_fields: i32,
}

impl DecoderArgs {
    /// The `options` argument.
    #[must_use]
    pub const fn options(self) -> u64 {
        self.options
    }

    /// The `meta_fields` argument: bit `id − 1` per field, bits 14 to 31 zero.
    #[must_use]
    pub const fn meta_fields(self) -> i32 {
        self.meta_fields
    }
}

/// The encoder's `options` word: bit 0 lossless encoding, bit 1 write the metadata into the output.
/// Every other bit is zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncoderOptions {
    lossless: bool,
    write_metadata: bool,
}

impl EncoderOptions {
    /// The encoder's options of one attempt.
    #[must_use]
    pub const fn new(lossless: bool, write_metadata: bool) -> Self {
        Self {
            lossless,
            write_metadata,
        }
    }

    /// The options word.
    #[must_use]
    pub fn to_u64(self) -> u64 {
        u64::from(self.lossless) | (u64::from(self.write_metadata) << 1)
    }

    /// Reads an options word.
    ///
    /// # Errors
    ///
    /// `ReservedOptionBits` for any bit above bit 1.
    pub const fn from_u64(bits: u64) -> Result<Self, IrError> {
        if bits & !0b11 != 0 {
            return Err(IrError::ReservedOptionBits);
        }
        Ok(Self::new(bits & 0b01 != 0, bits & 0b10 != 0))
    }

    /// Whether the encoder writes losslessly (bit 0).
    #[must_use]
    pub const fn lossless(self) -> bool {
        self.lossless
    }

    /// Whether the encoder writes the metadata into the output (bit 1).
    #[must_use]
    pub const fn write_metadata(self) -> bool {
        self.write_metadata
    }
}
