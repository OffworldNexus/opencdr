//! The integration tests' shared support. The host's fixtures (WAT guests, frames, policy and host builders) live in
//! `opencdr_host::testkit`, which these tests enable through the crate's dev-dependency on itself. The image tests'
//! fixtures of their own live in `png` and `tiff` here, and the artefacts (guest modules, verifier) in `opencdr_testkit`.

#![allow(
    dead_code,
    reason = "each test binary uses a different subset of these fixtures"
)]

pub mod exif;
pub mod jpeg;
pub mod png;
pub mod tiff;
pub mod verify;

pub use opencdr_host::testkit::*;
use std::time::Duration;

use opencdr_policy::{Kind, Limits, Policy};

/// The limits of a run of an encoder through `Host::encode_ir`: every budget an encoder reads, with the output cap and the
/// memory cap as given.
#[must_use]
pub fn encoder_limits(max_output_bytes: u64, max_memory: u64) -> Limits {
    Limits {
        max_input_bytes: Some(1 << 20),
        max_ir_bytes: Some(1 << 30),
        max_output_bytes: Some(max_output_bytes),
        max_memory: Some(max_memory),
        max_fuel: Some(1 << 36),
        max_time: Some(Duration::from_secs(120)),
    }
}

/// The default policy of `kind`, with every budget the test builder sets. A policy the builder refuses is a message.
///
/// # Errors
///
/// A message naming the refusal when the policy cannot be built.
pub fn ensure_policy(kind: Kind) -> Result<Policy, String> {
    builder(kind).build().map_err(|e| format!("{e:?}"))
}
