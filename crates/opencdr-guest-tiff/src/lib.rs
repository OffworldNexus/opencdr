//! OpenCDR TIFF guest (ADR-0002 decision 7, trust gate TC1 to TC10 and GO-1): the wasm module that encodes one verified IR
//! stream as one classic little-endian TIFF through the guest SDK's `read` and `write` imports.
//!
//! The writer is `opencdr-tiff-writer`, a pure crate with no `unsafe` code. This crate adds only the wasm entry
//! (`entry`), which exists on wasm32 alone: the native build compiles the pin and nothing else, so the module's tests and
//! the host run the same writer the module links.

#![deny(unsafe_code)]
#![warn(missing_docs)]

#[cfg(target_arch = "wasm32")]
mod entry;

pub use opencdr_tiff_writer::ENCODER_PIN;
