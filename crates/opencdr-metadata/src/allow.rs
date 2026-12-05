//! The allow-list of metadata fields: a set of the closed IR table's fields. Nothing outside the set
//! is read, so its values are never decoded, bounded or kept.

use opencdr_ir::MetaField;

/// The number of fields in the closed table: ids 1 to [`FIELD_COUNT`], one bit each.
pub(crate) const FIELD_COUNT: usize = 14;

/// Every field of the closed table, one bit per id.
const ALL_BITS: u16 = (1 << FIELD_COUNT) - 1;

/// A set of metadata fields a decoder may read and keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowList {
    bits: u16,
}

impl AllowList {
    /// Every field of the closed table: the most a decoder may keep.
    #[must_use]
    pub const fn all() -> Self {
        Self { bits: ALL_BITS }
    }

    /// Exactly the given fields. Duplicates are harmless.
    #[must_use]
    pub fn only(fields: &[MetaField]) -> Self {
        let bits = fields
            .iter()
            .filter_map(|field| bit(*field))
            .fold(0_u16, |set, flag| set | flag);
        Self { bits }
    }

    /// Whether the list allows `field`.
    #[must_use]
    pub fn contains(&self, field: MetaField) -> bool {
        bit(field).is_some_and(|flag| (self.bits & flag) != 0)
    }
}

/// The bit of a field: `1 << (id - 1)`. Ids are 1 to [`FIELD_COUNT`], so every field has one.
fn bit(field: MetaField) -> Option<u16> {
    let shift = u32::from(field.code().saturating_sub(1));
    1_u16.checked_shl(shift)
}
