//! `VerifierParams` v1: the 32 bytes the verifier reads at the start of an attempt's window (ADR-0001
//! decision 6, ADR-0002 decision 8, design §4.2), little-endian: `ir_version u16` @0, `kind u16` @2,
//! `max_width u32` @4, `max_height u32` @8, `color_space u16` @12, `flags u16` @14, `max_pixels u64` @16,
//! `meta_fields u16` @24 (the [`MetaFields`] mask), and six zero bytes @26. `ir_version` and `kind` are
//! the constants of IR v1 and are fixed by construction.
//!
//! [`VerifierParams::new`] and [`VerifierParams::from_bytes`] are wire and fixture builders (golden
//! vectors, hostile guests, the verifier differential). The host core never builds parameters from a
//! policy itself: `opencdr-policy`'s `Policy::attempt_params` is the one constructor it uses, and that
//! is where the kind and output pairing is checked. A value of this type is always canonical: each
//! field is checked when it is built and again on every read from bytes.

use crate::constants::{IR_VERSION, KIND_IMAGE, MAX_SIDE, VERIFIER_PARAMS_BYTES};
use crate::error::IrError;
use crate::flags::VerifierFlags;
use crate::layout::ColorSpace;
use crate::meta_fields::MetaFields;

/// `VerifierParams` v1 (see the module documentation). Read it through its accessors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifierParams {
    ir_version: u16,
    kind: u16,
    max_width: u32,
    max_height: u32,
    color_space: ColorSpace,
    flags: VerifierFlags,
    max_pixels: u64,
    meta_fields: MetaFields,
}

impl VerifierParams {
    /// The parameters of one attempt. `max_pixels` bounds each page (`width × height`), not a total.
    /// `meta_fields` is the mask of `Meta` fields the attempt may carry: empty exactly under metadata
    /// mode `none`.
    ///
    /// # Errors
    ///
    /// `SideOutOfRange` for a side of 0 or above `MAX_SIDE`, `PixelsOutOfRange` for `max_pixels` of 0,
    /// `ColourTooShallow` when the layout's sample depth is below the colour space's minimum, and
    /// `MetaModeMaskMismatch` when the mask is empty under a keeping mode or non-empty under `none`.
    pub fn new(
        max_width: u32,
        max_height: u32,
        color_space: ColorSpace,
        flags: VerifierFlags,
        max_pixels: u64,
        meta_fields: MetaFields,
    ) -> Result<Self, IrError> {
        if !(1..=MAX_SIDE).contains(&max_width) || !(1..=MAX_SIDE).contains(&max_height) {
            return Err(IrError::SideOutOfRange);
        }
        if max_pixels == 0 {
            return Err(IrError::PixelsOutOfRange);
        }
        color_space.check_fits(flags.layout())?;
        if !flags.metadata_mask_ok(meta_fields) {
            return Err(IrError::MetaModeMaskMismatch);
        }
        Ok(Self {
            ir_version: IR_VERSION,
            kind: KIND_IMAGE,
            max_width,
            max_height,
            color_space,
            flags,
            max_pixels,
            meta_fields,
        })
    }

    /// Reads the 32 parameter bytes, refusing every non-canonical value.
    ///
    /// # Errors
    ///
    /// `ParamsLength` for any other length, `UnsupportedVersion` for `ir_version` other than 1,
    /// `UnsupportedKind` for a kind other than the image kind, `ReservedMetaFieldBits` for bits 14 and 15
    /// of the mask, `ReservedParamsBytes` for a non-zero byte 26 to 31, then the errors of
    /// [`ColorSpace::from_code`], [`VerifierFlags::from_u16`] and [`VerifierParams::new`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, IrError> {
        if bytes.len() != VERIFIER_PARAMS_BYTES {
            return Err(IrError::ParamsLength);
        }
        let (ir_version, rest) = split::<2>(bytes)?;
        let (kind, rest) = split::<2>(rest)?;
        if u16::from_le_bytes(ir_version) != IR_VERSION {
            return Err(IrError::UnsupportedVersion);
        }
        if u16::from_le_bytes(kind) != KIND_IMAGE {
            return Err(IrError::UnsupportedKind);
        }
        let (width, rest) = split::<4>(rest)?;
        let (height, rest) = split::<4>(rest)?;
        let (colour, rest) = split::<2>(rest)?;
        let (flags, rest) = split::<2>(rest)?;
        let (pixels, rest) = split::<8>(rest)?;
        let (meta, rest) = split::<2>(rest)?;
        let (reserved, _) = split::<6>(rest)?;
        if reserved != [0; 6] {
            return Err(IrError::ReservedParamsBytes);
        }
        Self::new(
            u32::from_le_bytes(width),
            u32::from_le_bytes(height),
            ColorSpace::from_code(u16::from_le_bytes(colour))?,
            VerifierFlags::from_u16(u16::from_le_bytes(flags))?,
            u64::from_le_bytes(pixels),
            MetaFields::from_wire(u16::from_le_bytes(meta))?,
        )
    }

    /// The 32 parameter bytes, in the order of `Params.bytes` in `proofs/OpenCDR/IR/Spec.lean`. Each
    /// field is split into its fixed-size little-endian bytes and the arrays are laid out in order, so
    /// no write can be lost.
    #[must_use]
    pub fn to_bytes(self) -> [u8; VERIFIER_PARAMS_BYTES] {
        let [ir0, ir1] = self.ir_version.to_le_bytes();
        let [kind0, kind1] = self.kind.to_le_bytes();
        let [w0, w1, w2, w3] = self.max_width.to_le_bytes();
        let [h0, h1, h2, h3] = self.max_height.to_le_bytes();
        let [c0, c1] = self.color_space.code().to_le_bytes();
        let [f0, f1] = self.flags.to_u16().to_le_bytes();
        let [p0, p1, p2, p3, p4, p5, p6, p7] = self.max_pixels.to_le_bytes();
        let [m0, m1] = self.meta_fields.to_wire().to_le_bytes();
        [
            ir0, ir1, kind0, kind1, w0, w1, w2, w3, h0, h1, h2, h3, c0, c1, f0, f1, p0, p1, p2, p3,
            p4, p5, p6, p7, m0, m1, 0, 0, 0, 0, 0, 0,
        ]
    }

    /// The IR version, always 1.
    #[must_use]
    pub const fn ir_version(self) -> u16 {
        self.ir_version
    }

    /// The IR kind, always the image kind.
    #[must_use]
    pub const fn kind(self) -> u16 {
        self.kind
    }

    /// The largest page width.
    #[must_use]
    pub const fn max_width(self) -> u32 {
        self.max_width
    }

    /// The largest page height.
    #[must_use]
    pub const fn max_height(self) -> u32 {
        self.max_height
    }

    /// The colour space every page carries.
    #[must_use]
    pub const fn color_space(self) -> ColorSpace {
        self.color_space
    }

    /// The flags.
    #[must_use]
    pub const fn flags(self) -> VerifierFlags {
        self.flags
    }

    /// The largest `width × height` of one page.
    #[must_use]
    pub const fn max_pixels(self) -> u64 {
        self.max_pixels
    }

    /// The metadata field mask: the `Meta` field ids a frame may carry.
    #[must_use]
    pub const fn meta_fields(self) -> MetaFields {
        self.meta_fields
    }
}

/// Splits the next `N` bytes off `bytes`, returning them and the rest. Input that runs out is
/// `ParamsLength`, never a panic.
fn split<const N: usize>(bytes: &[u8]) -> Result<([u8; N], &[u8]), IrError> {
    let (head, tail) = bytes
        .split_first_chunk::<N>()
        .ok_or(IrError::ParamsLength)?;
    Ok((*head, tail))
}
