//! Shared test support for the encoder's test binaries. Each binary uses a subset, hence the `dead_code` allow.
//! The valid-IR generator and the PNG reader live in the testkit, which every image test and fuzz target shares.

#![allow(
    dead_code,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the test fixtures build their own inputs, never hostile ones: each is checked by the test that reads it"
)]

pub mod decode;
pub mod pngs;
pub mod run;
pub mod walk;

#[allow(
    unused_imports,
    reason = "each binary uses a subset of the shared readers"
)]
pub use opencdr_testkit::{ir_gen, oracle};

/// The result of a test: a failure names what differed.
pub type TestResult = Result<(), String>;

/// `Err` with `message` unless `condition` holds.
pub fn ensure(condition: bool, message: impl Into<String>) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}
