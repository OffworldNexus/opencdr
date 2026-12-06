//! The Unicode tables of the metadata text predicate (images-ir §4.7, ADR-0004 decision 9).
//!
//! `v1` is generated from the pinned UCD 18.0.0 by `tools/gen_ucd_tables.py`; `make tables-check`
//! proves it current and cross-checked against an independent reading. [`text::class`] is the one public
//! owner: it classifies a code point the way the spec does, before the position rules apply.

mod lookup;
pub mod text;
mod v1;

/// The joining type of a code point (`DerivedJoiningType.txt`). `U` when no row lists it.
#[allow(dead_code)] // read by the generated `v1::JOINING` cross-check only, until the Rust reference (#133)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joining {
    /// Non-joining.
    U,
    /// Left joining.
    L,
    /// Right joining.
    R,
    /// Dual joining.
    D,
    /// Join causing.
    C,
    /// Transparent.
    T,
}
