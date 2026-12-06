//! OpenCDR PNG and APNG guest (ADR-0002 decisions 6 and 7, design §4.2 and §4.3, §4.4).
//!
//! One crate, two roles, selected by features (ADR-0002 decision 7: the encoder artefact never links `png`):
//!
//! - `encoder` (the default): reads one verified IR stream through the `read` import and writes one PNG, or one APNG,
//!   through `write` ([`encode()`]). It links `opencdr-zlib` and no PNG reader.
//! - `decoder`: reads one PNG through `read` and writes one verified IR stream through `write` ([`decode::decode`]).
//!   It links the `png` crate, the decoder's only dependency, and the pixel arithmetic of `opencdr-pixels`.
//!
//! Each role is a pure core with the host calls as closures, so the same code runs natively under test and inside
//! the wasm module, where `entry` holds the only exports. Build each module with exactly its own features:
//! `cargo tree -p opencdr-guest-png --no-default-features --features encoder -e normal` shows no `png` and no
//! `flate2`.
//!
//! The guest has no capability beyond its two imports. Every length it derives from a stream or a file is checked
//! before it sizes a buffer, and a refusal is a typed status, never a panic or a trap.

#![deny(unsafe_code)]
#![warn(missing_docs)]

#[cfg(feature = "decoder")]
pub mod decode;
#[cfg(feature = "encoder")]
pub mod encode;
#[cfg(all(target_arch = "wasm32", any(feature = "encoder", feature = "decoder")))]
mod entry;

#[cfg(feature = "encoder")]
pub use encode::{EncodeError, encode};

/// The identity the PNG encoder is pinned under: its name and version, as a host's pin table and `Disarmed.encoder`
/// carry them (ADR-0002 decision 7). The version is the crate's own, so it moves with the module. Every host and test
/// names the encoder through this one constant.
pub const ENCODER_PIN: (&str, &str) = ("png-inhouse", env!("CARGO_PKG_VERSION"));

/// The identity the PNG decoder is pinned under, in the host's pin table (ADR-0001 decision 10). The decoder's identity
/// is never reported in a result; the pin names the module the host loaded. Every host and test names the decoder
/// through this one constant.
pub const DECODER_PIN: (&str, &str) = ("png-inhouse-decode", env!("CARGO_PKG_VERSION"));
