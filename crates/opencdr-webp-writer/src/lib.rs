//! The in-house WebP writer (the WebP trust gate of #30, slice 1, pass A: the pure writer and its native tests).
//!
//! [`encode`] is the IR-fed encoder the guest will run: one verified still in, one RIFF WebP out. The still is read
//! band by band into one buffer sized from the verified header, then handed to one codec: `webp-lossy` (VP8, with an
//! `ALPH` chunk when the picture has alpha) for a lossy still, `image-webp` (VP8L) for a lossless one. Neither codec is
//! given metadata, so the output carries only the `RIFF`, `VP8X`, `ALPH`, `VP8 ` and `VP8L` chunks (the output
//! allow-list, C12). An animation is refused for now (slice 3).
//!
//! Both codecs assert on some inputs instead of returning errors, so every limit they break is checked here first (C3):
//! see the `guard` module. No `unsafe` code, no build script and no proc-macro: `make forbid-gate` checks the whole tree.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod codec;
mod encode_ir;
mod error;
mod guard;
mod pixels;
mod source;

pub use encode_ir::encode;
pub use error::EncodeError;
