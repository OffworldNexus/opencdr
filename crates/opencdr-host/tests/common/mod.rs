//! The integration tests' view of the host's fixtures. The fixtures live once, in `opencdr_host::testkit`, which is
//! enabled for these tests by the crate's dev-dependency on itself. Nothing is duplicated here.

#![allow(
    dead_code,
    reason = "each test binary uses a different subset of these fixtures"
)]

pub mod exif;
pub mod png;
pub mod verify;

pub use opencdr_host::testkit::*;
use opencdr_policy::{Kind, Policy};

/// The default policy of `kind`, with every budget the test builder sets. A policy the builder refuses is a message.
///
/// # Errors
///
/// A message naming the refusal when the policy cannot be built.
pub fn ensure_policy(kind: Kind) -> Result<Policy, String> {
    builder(kind).build().map_err(|e| format!("{e:?}"))
}
