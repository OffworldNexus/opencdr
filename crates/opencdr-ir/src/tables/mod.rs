//! The Unicode tables of the metadata text predicate (images-ir §4.7, ADR-0004 decision 9).
//!
//! `v1` is generated from the pinned UCD 18.0.0 by `tools/gen_ucd_tables.py`; `make tables-check`
//! proves it current and cross-checked against an independent reading. [`text::class`] is the one public
//! owner: it classifies a code point the way the spec does, before the position rules apply.

mod lookup;
pub mod text;
pub(crate) mod v1;

/// The joining type of a code point (`DerivedJoiningType.txt`). `U` when no row lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Joining {
    /// Non-joining. The generated table lists no `U` row, so the reference's lookup default is its only constructor.
    #[cfg_attr(not(any(test, feature = "testkit")), allow(dead_code))]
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
