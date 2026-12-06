//! The PNG writer of the tests, shared with the host and the fuzz targets through the testkit: the decoder's
//! fixtures are the testkit's bytes, written once.

#[allow(
    unused_imports,
    reason = "each test binary uses a subset of the writer"
)]
pub use opencdr_testkit::pngs::*;
