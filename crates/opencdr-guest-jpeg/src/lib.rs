//! OpenCDR JPEG guest (ADR-0002 decisions 6 and 7; trust gate C1 to C17): the wasm module that encodes one verified IR stream
//! as one baseline JPEG through the guest SDK's `read` and `write` imports.
//!
//! The encoder is `opencdr-jpeg-writer`, a pure crate with no `unsafe` code. This crate adds only the wasm entry (`entry`),
//! which exists on wasm32 alone: the native build compiles the pin and the pure core, so the tests run the same writer the
//! module links.

#![deny(unsafe_code)]
#![warn(missing_docs)]

#[cfg(all(target_arch = "wasm32", feature = "encoder"))]
mod entry;

#[cfg(feature = "encoder")]
pub use opencdr_jpeg_writer::ENCODER_PIN;
#[cfg(feature = "encoder")]
pub use opencdr_jpeg_writer::{EncodeError, encode};
