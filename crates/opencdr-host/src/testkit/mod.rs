//! The shared test fixtures of the host: WAT decoders and encoders, golden frames, policy builders, host builders and
//! [`Host::encode_ir`], one encoder run through the real import linking, limiter and classification without the policy
//! gate. One owner for the fixtures that the crate's unit tests and its integration tests (and any downstream test) both
//! use. Compiled only for the crate's own tests (`cfg(test)`) or with the `testkit` feature, which every shipped build
//! leaves off.

mod builders;
mod encode;
mod guests;
pub mod ladder;

pub use builders::{TEST_ENCODER_NAME, TEST_ENCODER_VERSION};
pub use builders::{
    TestResult, golden_host, host, host_of, identify_bytes, import_fuel, standard_host,
    verifier_bytes, wat,
};
pub use encode::Encoded;
pub use guests::*;
