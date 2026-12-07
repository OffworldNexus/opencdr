//! OpenCDR image IR v1: the frame types and the one canonical byte form of each frame.
//!
//! [`parse`] accepts only canonical shapes, and [`serialise`] writes only those. Parsing enforces:
//! the `Begin` … `End` framing and its order; `Begin`'s magic, version and kind; the body length
//! of every frame, where each `Rows` body is derived from its page's header (band count and row
//! size); every declared count consumed exactly, with later headers carrying zero counts; known
//! layout, colour-space and metadata codes (reserved colour spaces are refused); metadata in
//! ascending, unique field order; no bytes after `End`; and non-zero page geometry, without which
//! no band length can be derived.
//!
//! Value and range rules (dimensions, pixel and fitting limits, delays, loop counts, dates,
//! rationals, coordinates), the text predicate, the per-field text caps, the 4096-byte control
//! window and the policy's bounds belong to the shipped verifier, a Lean module run as WASM. This
//! crate carries those values as written, so that verifier can judge them.
//!
//! [`parse`] materialises a whole document, so memory is about the stream's length. It is for tests
//! and tools: cap the stream length before calling it. Encoders read frame by frame with
//! [`Frame::read_expected`], which borrows each `Rows` body from the input. The Rust reference
//! verifier (the `reference` module) does the same; it exists only in `testkit` and test builds.
//!
//! The verifier's parameters ([`VerifierParams`]), its flags and the decoder and encoder options
//! share this crate's one encoding. Their constructors (`new`, `from_bytes`, `from_wire`) are wire and
//! fixture builders for golden vectors, hostile guests and the verifier differential. The host core
//! never builds them from a policy: `opencdr-policy`'s `Policy::attempt_params` is the one
//! constructor it uses, and that is where a kind is paired with its output.
//!
//! ```text
//! stream    = Begin FirstPage Page{page_count - 1} End
//! FirstPage = ImageHeader Meta{meta_count} Frame{frame_count}
//! Page      = ImageHeader Frame{frame_count}
//! Frame     = FrameStart Rows{band count}
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod constants;
mod document;
mod error;
mod flags;
mod frame;
mod layout;
mod meta;
mod meta_fields;
mod options;
mod params;
mod prefix;
#[cfg(any(test, feature = "testkit"))]
pub mod reference;
pub mod tables;
#[cfg(any(test, feature = "testkit"))]
pub mod vectors;
mod wire;

pub use prefix::{PREFIX_BYTES, frame_len, split_prefix};

pub use constants::{
    BAND_BYTES, CONTROL_WINDOW, IR_VERSION, KIND_IMAGE, MAGIC, MAX_DELAY_MS, MAX_SIDE,
    META_FIELD_COUNT, TAG_BEGIN, TAG_END, TAG_FRAME_START, TAG_HEADER, TAG_META, TAG_ROWS,
    VERIFIER_PARAMS_BYTES, VERIFIER_STATE_BYTES, WINDOW_BYTES, WINDOW_FRAME_AT, WINDOW_STATE_AT,
};
pub use document::{AnimFrame, Document, Page, parse, serialise};
pub use error::IrError;
pub use flags::{MetaMode, VerifierFlags};
pub use frame::{Frame, ImageHeader};
pub use layout::{ColorSpace, Geometry, Layout};
pub use meta::{MetaEntry, MetaField, MetaKind, MetaValue};
pub use meta_fields::MetaFields;
pub use options::{DecoderArgs, DecoderOptions, EncoderOptions};
pub use params::VerifierParams;
