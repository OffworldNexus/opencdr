//! OpenCDR JPEG guest (ADR-0002 decisions 6 and 7; trust gate C1 to C17; docs/design/images-ir.md section 4.3): one crate,
//! two roles. The encoder writes one baseline JPEG from one verified IR stream through the guest SDK's `read` and `write`
//! imports; its writer is `opencdr-jpeg-writer`, a pure crate with no `unsafe` code. The decoder reads one JPEG through
//! the same imports and decodes it with libjpeg-turbo, a C static library the module links. Its only `unsafe` code is
//! the carve-out `decode::ffi` (the allocator the C library uses, the read callback it pulls input through, and the
//! declarations of its shim). Slice 2a builds the decoder's header path; slice 2b writes the IR.
//!
//! The wasm entries exist on wasm32 alone. The native build compiles the pure parts, so the tests run the same code
//! the module links.

#![deny(unsafe_code)]
#![warn(missing_docs)]

#[cfg(feature = "decoder")]
pub mod decode;
#[cfg(all(target_arch = "wasm32", any(feature = "encoder", feature = "decoder")))]
mod entry;

#[cfg(feature = "encoder")]
pub use opencdr_jpeg_writer::ENCODER_PIN;
#[cfg(feature = "encoder")]
pub use opencdr_jpeg_writer::{EncodeError, encode};

/// The identity the JPEG decoder is pinned under, in the host's pin table (ADR-0001 decision 10): the name and version of
/// the module's libjpeg-turbo build. The decoder's identity is never reported in a result; the pin names the module the
/// host loaded. Every host and test names the decoder through this one constant.
#[cfg(feature = "decoder")]
pub const DECODER_PIN: (&str, &str) = ("jpeg-libjpeg-turbo-decode", env!("CARGO_PKG_VERSION"));
