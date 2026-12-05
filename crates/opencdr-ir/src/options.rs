//! The decoder's and the encoder's `options` words (ADR-0001 decision 3, design §4.2).
//!
//! The decoder's word carries the verifier's flags and colour space, so [`DecoderOptions::from_params`]
//! takes them from the very [`VerifierParams`] the attempt verifies with: the two cannot disagree.
//! [`DecoderOptions::from_u64`] and [`EncoderOptions::from_u64`] are wire parsers for golden vectors,
//! hostile guests and the verifier differential. The host core takes both options from the
//! `AttemptParams` that `opencdr-policy` builds.

use crate::error::IrError;
use crate::flags::VerifierFlags;
use crate::layout::ColorSpace;
use crate::params::VerifierParams;

/// Options bits 34 to 39, which are bits 2 to 7 of the word's fifth byte: reserved, zero.
const OPTION_RESERVED_BYTE: u8 = 0b1111_1100;
/// Options bit 32 (bit 0 of the fifth byte): reject a page over its box instead of fitting it.
const OPTION_OVERSIZE_REJECT: u8 = 0b0000_0001;
/// Options bit 33 (bit 1 of the fifth byte): reject a source with alpha the layout cannot carry.
const OPTION_BACKGROUND_REJECT: u8 = 0b0000_0010;
/// The largest background colour, `0xRRGGBB`, which the word carries in bits 40 to 63.
const BACKGROUND_MAX: u32 = 0x00FF_FFFF;

/// The decoder's `options` word: bits 0 to 15 the verifier's flags, bits 16 to 31 the colour space,
/// bit 32 oversize reject, bit 33 background reject, bits 34 to 39 reserved (zero), bits 40 to 63 the
/// background colour `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecoderOptions {
    flags: VerifierFlags,
    color_space: ColorSpace,
    oversize_reject: bool,
    background_reject: bool,
    background_rgb: u32,
}

impl DecoderOptions {
    /// The decoder's options for the attempt `params` verifies. The flags and the colour space are
    /// read from `params`, so they match the verifier's by construction.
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
        })
    }

    /// The options word.
    #[must_use]
    pub fn to_u64(self) -> u64 {
        u64::from(self.flags.to_u16())
            | (u64::from(self.color_space.code()) << 16)
            | (u64::from(self.oversize_reject) << 32)
            | (u64::from(self.background_reject) << 33)
            | (u64::from(self.background_rgb) << 40)
    }

    /// Reads an options word, refusing every non-canonical one.
    ///
    /// # Errors
    ///
    /// `ReservedOptionBits` for any of bits 34 to 39, then the errors of
    /// [`VerifierFlags::from_u16`] and [`ColorSpace::from_code`], and `ColourTooShallow` when the
    /// colour space does not fit the layout.
    pub fn from_u64(bits: u64) -> Result<Self, IrError> {
        let [
            flag_lo,
            flag_hi,
            colour_lo,
            colour_hi,
            high,
            back_lo,
            back_mid,
            back_hi,
        ] = bits.to_le_bytes();
        if high & OPTION_RESERVED_BYTE != 0 {
            return Err(IrError::ReservedOptionBits);
        }
        let flags = VerifierFlags::from_u16(u16::from_le_bytes([flag_lo, flag_hi]))?;
        let color_space = ColorSpace::from_code(u16::from_le_bytes([colour_lo, colour_hi]))?;
        color_space.check_fits(flags.layout())?;
        Ok(Self {
            flags,
            color_space,
            oversize_reject: high & OPTION_OVERSIZE_REJECT != 0,
            background_reject: high & OPTION_BACKGROUND_REJECT != 0,
            background_rgb: u32::from_le_bytes([back_lo, back_mid, back_hi, 0]),
        })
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
