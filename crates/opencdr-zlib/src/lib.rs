//! OpenCDR zlib: the one Deflate tree of the encoder artefacts (ADR-0002 decision 7, design §4.9).
//!
//! The PNG writer (IDAT and fdAT data) and the TIFF writer (Deflate strips) both compress through
//! [`ZlibWriter`]: a zlib stream at compression level 6, written as RFC 1950 requires (a two-byte header,
//! one raw DEFLATE stream from `miniz_oxide`, and the Adler-32 trailer computed here with `adler2`).
//! Compressed bytes leave through a caller-supplied sink as they are produced, so a PNG writer can cut
//! its `IDAT` chunks while compressing and the stream is never held whole.
//!
//! The crate has no I/O, no globals and no `unsafe`. Its only heap use is the compressor state, which
//! miniz allocates once in [`ZlibWriter::new`] at a size fixed by its own constants, so the memory it
//! takes does not depend on how much data is written.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

extern crate alloc;

mod error;
mod writer;

pub use error::ZlibError;
pub use writer::ZlibWriter;

/// The compression level of every stream this crate writes (design §4.9, `level 6`).
pub const LEVEL: u8 = 6;
