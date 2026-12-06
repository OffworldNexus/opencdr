//! OpenCDR guest SDK (ADR-0001 decisions 2 and 9, design §4.2): what a decoder or an encoder guest
//! writes against, so one SDK serves every format.
//!
//! The guest has two imports, `read` and `write`, both taking `u64` arguments. The SDK wraps them:
//!
//! - [`read_at`] fills a buffer from one input offset, looping over the host's short counts;
//! - [`FrameWriter`] writes one complete IR v1 frame per host call, encoded by `opencdr-ir`;
//! - [`decoder`] and [`encoder`] are the closed status sets an entry point returns, owned by
//!   `opencdr-core`.
//!
//! The logic takes its host calls as closures, so it runs natively under test with in-memory
//! buffers. On `wasm32` the real imports are exposed as `host_read` and `host_write`. The raw
//! `extern` declarations live in one module, the only place where `unsafe` is allowed.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod error;
#[cfg(target_arch = "wasm32")]
mod ffi;
mod read;
mod writer;

pub use error::GuestError;
#[cfg(target_arch = "wasm32")]
pub use ffi::{read as host_read, write as host_write};
pub use opencdr_core::status::{decoder, encoder};
pub use opencdr_ir::{
    ColorSpace, DecoderArgs, DecoderOptions, EncoderOptions, Frame, ImageHeader, Layout, MetaEntry,
    MetaFields, MetaMode, VerifierFlags,
};
pub use read::read_at;
pub use writer::FrameWriter;
