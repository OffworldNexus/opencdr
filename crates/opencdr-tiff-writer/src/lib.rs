//! The in-house baseline TIFF writer (ADR-0002 decision 7; the trust gate of `docs/research/2026-12-06-tiff-encoder-trust-gate.md`,
//! conditions TC1 to TC10).
//!
//! Classic TIFF only, little-endian (`II`, 42). Every integer is written with `to_le_bytes` and every row is copied
//! unchanged, so the samples the verified IR holds are the file's samples. The output is append-only: a page's IFD comes
//! before its strips, and the IFD's next pointer names the end of the page, so the sink never seeks. One strip is one IR
//! band. A strip is Adobe Deflate (tag 8) through `opencdr-zlib`, or raw (tag 1). No `unsafe` code, no build script, and
//! no proc-macro: `make forbid-gate` checks the whole tree.
//!
//! [`TiffWriter`] is the pure writer: a sink, two injected limits and one page at a time. [`encode`] is the IR-fed
//! encoder the guest runs: one verified document in, one TIFF out, Deflate per strip.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod encode_ir;
mod error;
mod ifd;
mod limits;
mod out;
mod source;
mod spec;
mod strips;
mod writer;

pub use encode_ir::encode;
pub use error::{EncodeError, WriteError};
pub use limits::{HOLD_MAX, WriterLimits};
pub use spec::{Compression, PageSpec};
pub use writer::TiffWriter;

/// The encoder's name and version, as a `Disarmed` result pins it (ADR-0002 decision 6). The Deflate tree's versions
/// are pinned in `opencdr-zlib`.
pub const ENCODER_PIN: (&str, &str) = ("tiff-inhouse", env!("CARGO_PKG_VERSION"));
