//! The integration tests' view of the host's fixtures. The fixtures live once, in `opencdr_host::testkit`, which is
//! enabled for these tests by the crate's dev-dependency on itself. Nothing is duplicated here.

#![allow(
    dead_code,
    reason = "each test binary uses a different subset of these fixtures"
)]

pub use opencdr_host::testkit::*;
