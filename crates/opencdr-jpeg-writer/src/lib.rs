//! The baseline JPEG writer (ADR-0002 decisions 6 and 7; the trust gate of `docs/research/2026-12-06-encoder-trust-gate.md`,
//! `jpeg-encoder` row: the writer-side conditions C2 to C14 and C16 that this crate and its gate meet).
//!
//! The output is a baseline, 4:2:0 (RGB) JFIF file with the standard tables and the crate's own JFIF `APP0`, and nothing
//! else: no progressive or optimised Huffman coding, no restart interval, no other application segment, no comment, no ICC
//! profile and no EXIF (C14). The writer never seeks; the sink is append-only and the crate streams one MCU row at a time,
//! so the memory follows the picture's width, never its height.
//!
//! [`encode`] is the IR-fed encoder the guest runs: one verified document in, one JPEG out. The crate's root forbids
//! `unsafe` code. It depends on `jpeg-encoder` with its `std` and `simd` features off (C8), so the only `unsafe` code the
//! encoder's tree could hold is the AVX2 code that feature would enable; `make forbid-gate` checks the tree (C16).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod encode_ir;
mod error;
mod plan;
mod rows;
mod sink;
mod source;

pub use encode_ir::encode;
pub use error::EncodeError;

/// The encoder's name and pinned version, as a `Disarmed` result names it (ADR-0002 decision 6). The version is the exact
/// pin of `jpeg-encoder` in `Cargo.toml`; a test checks it against the lock file.
pub const ENCODER_PIN: (&str, &str) = ("jpeg-encoder", "0.7.1");
