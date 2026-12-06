//! The metadata field mask: which `Meta` field ids may appear (ADR-0002 decision 5, ADR-0001 decision 6,
//! #181). Bit `id − 1` is set when `MetaField` `id` may appear. It is the only field mask in the
//! workspace: `VerifierParams` carries it, the decoder receives it as its sixth argument, and the
//! policy's metadata groups reduce to it. The IR knows field ids only, never groups.
//!
//! The mask is an upper bound: an in-mask field may be absent. It is zero exactly when the metadata
//! mode is `none`, a rule that [`crate::VerifierParams::new`] checks.

use crate::constants::META_FIELD_COUNT;
use crate::error::IrError;
use crate::meta::MetaField;

/// Bits 0 to 13: one per field id. Bits 14 and 15 are reserved.
const MASK: u16 = (1 << META_FIELD_COUNT) - 1;

/// A set of `Meta` field ids: the mask of the verifier's parameters and of the decoder's argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MetaFields {
    bits: u16,
}

impl MetaFields {
    /// No field: the mask of metadata mode `none`.
    pub const NONE: Self = Self { bits: 0 };

    /// Every field of the closed table: the largest mask.
    pub const ALL: Self = Self { bits: MASK };

    /// The mask of `fields`: their union, each field once.
    #[must_use]
    pub fn from_fields(fields: impl IntoIterator<Item = MetaField>) -> Self {
        let bits = fields
            .into_iter()
            .map(field_bit)
            .fold(0_u16, |set, bit| set | bit);
        Self { bits }
    }

    /// Reads the 16-bit wire word, refusing reserved bits 14 and 15.
    ///
    /// # Errors
    ///
    /// `ReservedMetaFieldBits` when bit 14 or bit 15 is set.
    pub const fn from_wire(bits: u16) -> Result<Self, IrError> {
        if bits & !MASK != 0 {
            return Err(IrError::ReservedMetaFieldBits);
        }
        Ok(Self { bits })
    }

    /// Reads the decoder's sixth argument, an `i32`. A negative value, or one with any bit above 13
    /// set, is `ReservedMetaFieldBits`.
    ///
    /// # Errors
    ///
    /// `ReservedMetaFieldBits` for a negative argument, a value above `0x3FFF`, or reserved bits.
    pub fn from_arg(value: i32) -> Result<Self, IrError> {
        let bits = u16::try_from(value).map_err(|_| IrError::ReservedMetaFieldBits)?;
        Self::from_wire(bits)
    }

    /// The 16-bit wire word: bit `id − 1` per field, bits 14 and 15 zero.
    #[must_use]
    pub const fn to_wire(self) -> u16 {
        self.bits
    }

    /// Whether the mask allows `field` to appear.
    #[must_use]
    pub fn contains(self, field: MetaField) -> bool {
        self.bits & field_bit(field) != 0
    }

    /// Whether the mask allows no field.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.bits == 0
    }

    /// The allowed fields in canonical order: ascending id, each once.
    pub fn iter(self) -> impl Iterator<Item = MetaField> {
        (1_u16..)
            .take(META_FIELD_COUNT)
            .filter_map(|code| MetaField::from_code(code).ok())
            .filter(move |field| self.contains(*field))
    }
}

/// The bit of a field: `1 << (id − 1)`. Every field has an id in `1..=14`, so the shift always
/// succeeds; the zero fallback is unreachable and would only make the field absent.
fn field_bit(field: MetaField) -> u16 {
    field
        .code()
        .checked_sub(1)
        .and_then(|shift| 1_u16.checked_shl(u32::from(shift)))
        .unwrap_or(0)
}
