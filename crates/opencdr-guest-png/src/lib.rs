//! OpenCDR PNG and APNG encoder guest (ADR-0002 decisions 6 and 7, design §4.2 and §4.4).
//!
//! The guest reads one verified IR stream through the `read` import and writes one PNG, or one APNG, through
//! `write`. It has no capability beyond those two imports. [`encode()`] takes the two host calls as closures,
//! so the same code runs natively under test and inside the wasm module (the `entry` module, the only place
//! with the export).
//!
//! The encoder trusts only what the verifier accepted, and still guards every length it derives from the
//! stream (C3). A guard that fires is a bug in the verifier or the policy: it ends as `internal-error`, never
//! as a panic or a trap. Memory follows the band (at most `BAND_BYTES` of samples) and the zlib state, never
//! the image height or a declared count.
//!
//! The output holds exactly `IHDR`, `sRGB`, `acTL` and `fcTL` (animation only), `IDAT` or `fdAT` image data,
//! and `IEND`. No other chunk is ever written.
//!
//! Layout of the crate: `encode/**` is the pure encoder; the `decode/**` side arrives with the PNG decoder
//! (issue #25) in this same crate.

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub mod encode;
#[cfg(target_arch = "wasm32")]
mod entry;

pub use encode::{EncodeError, encode};

/// The identity this encoder is pinned under: its name and version, as a host's pin table and `Disarmed.encoder`
/// carry them (ADR-0002 decision 7). The version is the crate's own, so it moves with the module. Host tests depend
/// on this crate for this constant alone.
pub const PIN: (&str, &str) = ("png-inhouse", env!("CARGO_PKG_VERSION"));
