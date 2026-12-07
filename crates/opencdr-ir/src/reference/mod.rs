//! The Rust reference verifier: an independent implementation of the step contract of the shipped verifier
//! (ADR-0001 decision 6, `docs/design/images-ir.md` §4.2). It is the differential oracle, the fuzz target and the
//! mutation subject of the IR, never shipped in a guest, with no I/O and no `unsafe`.
//!
//! It is written from `proofs/OpenCDR/IR/{Spec,Text,Wire,Abi}.lean` and `docs/design/images-ir.md` §4.2–§4.7,
//! never from the verifier's own modules. It reuses this crate's wire owners: `Frame::read_expected` for the frame
//! grammar, `VerifierFlags`, `MetaFields`, `ColorSpace` and `Geometry` for their fields, and the generated Unicode
//! tables. Its parameter word is read by its own `RefParams`, which follows `Spec.lean` (see `params.rs`), not by
//! `VerifierParams`. It adds what the design makes the verifier's: value ranges, the text predicate, the 4,096-byte
//! control window, the params rules, and the stream's counts and phases.
//!
//! [`ReferenceVerifier::step`] takes the parameter bytes, the state, the frame's first bytes and the frame's length.
//! It returns the next state, or `None` for a refusal; the caller keeps its state either way.

mod machine;
mod meta;
mod params;
mod state;
mod text;

pub use state::State;

use crate::{BAND_BYTES, CONTROL_WINDOW, Frame, PREFIX_BYTES, TAG_ROWS, split_prefix};
use params::RefParams;

/// The largest frame the host admits: a prefix and one band of the widest layout (`max_ir_frame_bytes`).
const MAX_FRAME: u64 = PREFIX_BYTES as u64 + BAND_BYTES;

/// The reference verifier. It holds no state: its functions are pure, so it is a namespace.
#[derive(Debug, Clone, Copy)]
pub struct ReferenceVerifier;

impl ReferenceVerifier {
    /// One step over a frame of `frame_len` bytes, given its first `min(frame_len, 4096)` bytes as `frame_head`.
    /// `Some(next)` accepts the frame; `None` refuses it, and the state stays as the caller holds it.
    ///
    /// The parameters are re-read on every step (32 bytes, canonical or refused). A `Rows` frame is judged by its
    /// prefix and length alone, since its samples carry no grammar. Any other frame must fit the 4,096-byte window
    /// whole.
    #[must_use]
    pub fn step(params: &[u8], state: &State, frame_head: &[u8], frame_len: u64) -> Option<State> {
        let params = RefParams::from_bytes(params)?;
        let frame = window(frame_head, frame_len)?;
        let (tag, body_len) = split_prefix(frame)?;
        if u64::from(body_len).checked_add(PREFIX_BYTES as u64)? != frame_len {
            return None;
        }
        if tag == TAG_ROWS {
            return machine::rows(state, body_len);
        }
        if frame_len > u64::try_from(CONTROL_WINDOW).ok()? {
            return None;
        }
        let (decoded, rest) = Frame::read_expected(frame, tag, 0).ok()?;
        if !rest.is_empty() {
            return None;
        }
        machine::control(&params, state, &decoded)
    }

    /// Whether the stream may end here: `End` was accepted and every declared page is in.
    #[must_use]
    pub fn end(params: &[u8], state: &State) -> bool {
        RefParams::from_bytes(params).is_some() && state.is_done()
    }
}

/// The bytes the step reads: exactly `min(frame_len, 4096)` of the head, and only for a frame length the host admits.
fn window(head: &[u8], frame_len: u64) -> Option<&[u8]> {
    if !(PREFIX_BYTES as u64..=MAX_FRAME).contains(&frame_len) {
        return None;
    }
    let control = u64::try_from(CONTROL_WINDOW).ok()?;
    let needed = usize::try_from(frame_len.min(control)).ok()?;
    head.get(..needed)
}
