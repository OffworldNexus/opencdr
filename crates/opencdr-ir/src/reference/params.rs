//! The reference's parameter record: the 32 wire bytes read exactly as `Spec.lean` admits them (`Params.ok`,
//! `Params.bytes`, ir-proofs §2.1) and as `proofs/OpenCDR/IR/Verifier/Layout.lean` decodes them.
//!
//! [`crate::VerifierParams`] is the wire owner for the host and the fixtures, and it refuses a zero side and a zero
//! `max_pixels` at the first step. The shipped verifier and the spec admit both and refuse the first header instead
//! (LESSONS, #133), so the reference keeps its own record: a differential compares verdicts per frame, and the
//! refusal must land on the same frame. Every other rule is the wire owner's: the flags, the colour space and the
//! metadata mask are read through the owners' own constructors.

use crate::{ColorSpace, IR_VERSION, KIND_IMAGE, MAX_SIDE, MetaFields, VerifierFlags};

/// The parameter word's length.
const WORD_BYTES: usize = 32;

/// The parameters of one attempt as the reference reads them. Built only by [`RefParams::from_bytes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RefParams {
    max_width: u32,
    max_height: u32,
    color_space: ColorSpace,
    flags: VerifierFlags,
    max_pixels: u64,
    meta_fields: MetaFields,
}

impl RefParams {
    /// Reads the 32 parameter bytes. `None` is a refusal: any length but 32, a version or kind other than 1,
    /// a side above `MAX_SIDE`, a colour space or flags word the owners refuse, a mask with bits 14 or 15, a non-zero
    /// byte 26 to 31, a mask that is empty exactly when the mode is not `none`, or a colour space the layout is too
    /// shallow for. A zero side and a zero `max_pixels` are admitted here: the header refuses them.
    pub(super) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let word = <&[u8; WORD_BYTES]>::try_from(bytes).ok()?;
        let version = u16::from_le_bytes(field::<2>(word, 0)?);
        let kind = u16::from_le_bytes(field::<2>(word, 2)?);
        let max_width = u32::from_le_bytes(field::<4>(word, 4)?);
        let max_height = u32::from_le_bytes(field::<4>(word, 8)?);
        let colour = ColorSpace::from_code(u16::from_le_bytes(field::<2>(word, 12)?)).ok()?;
        let flags = VerifierFlags::from_u16(u16::from_le_bytes(field::<2>(word, 14)?)).ok()?;
        let max_pixels = u64::from_le_bytes(field::<8>(word, 16)?);
        let meta_fields = MetaFields::from_wire(u16::from_le_bytes(field::<2>(word, 24)?)).ok()?;
        if version != IR_VERSION
            || kind != KIND_IMAGE
            || max_width > MAX_SIDE
            || max_height > MAX_SIDE
            || field::<6>(word, 26)? != [0; 6]
            || !flags.metadata_mask_ok(meta_fields)
            || colour.check_fits(flags.layout()).is_err()
        {
            return None;
        }
        Some(Self {
            max_width,
            max_height,
            color_space: colour,
            flags,
            max_pixels,
            meta_fields,
        })
    }

    /// The largest page width (`maxWidth`).
    pub(super) const fn max_width(self) -> u32 {
        self.max_width
    }

    /// The largest page height (`maxHeight`).
    pub(super) const fn max_height(self) -> u32 {
        self.max_height
    }

    /// The colour space every page carries.
    pub(super) const fn color_space(self) -> ColorSpace {
        self.color_space
    }

    /// The flags word.
    pub(super) const fn flags(self) -> VerifierFlags {
        self.flags
    }

    /// The largest `width × height` of one page.
    pub(super) const fn max_pixels(self) -> u64 {
        self.max_pixels
    }

    /// The metadata field mask.
    pub(super) const fn meta_fields(self) -> MetaFields {
        self.meta_fields
    }
}

/// The `N` bytes at `at` of the word, or `None` when the word is too short (never, for a 32-byte word, but the
/// read stays checked).
fn field<const N: usize>(word: &[u8; WORD_BYTES], at: usize) -> Option<[u8; N]> {
    word.get(at..)?.first_chunk::<N>().copied()
}
