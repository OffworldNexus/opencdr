//! OpenCDR WebP guest (#30, slice 1): the wasm module that encodes one verified IR still as one RIFF WebP through the guest
//! SDK's `read` and `write` imports.
//!
//! The writer is `opencdr-webp-writer`, a pure crate with no `unsafe` code, linked by the `encoder` feature. This crate adds
//! only the wasm entry (`entry`, on wasm32 with the `encoder` feature) and the pin. The pin does not need the feature, so the
//! host, the public crate and their tests name the encoder without linking a codec. The decoder role is not in this crate
//! yet: slice 2 of #30 adds it.

#![deny(unsafe_code)]
#![warn(missing_docs)]

#[cfg(all(target_arch = "wasm32", feature = "encoder"))]
mod entry;

/// The writer the module links, re-exported so the native build (the tests and the host's oracles) runs the same code the
/// module does.
#[cfg(feature = "encoder")]
pub use opencdr_webp_writer::{EncodeError, encode};

/// The identity the WebP encoder is pinned under: its name, and its version as the crate declares it with the two codecs'
/// versions the trust gate pins (`webp-lossy` 0.2.0, `image-webp` 0.2.5, checked by `make forbid-gate`). Every host and test
/// names the encoder through this one constant (ADR-0002 decision 6).
pub const ENCODER_PIN: (&str, &str) = (
    "webp-inhouse",
    concat!(
        env!("CARGO_PKG_VERSION"),
        " (webp-lossy 0.2.0, image-webp 0.2.5)"
    ),
);
