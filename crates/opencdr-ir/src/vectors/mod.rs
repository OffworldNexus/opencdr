//! Golden vectors of the Rust reference verifier (feature `testkit`, also under `cfg(test)`).
//!
//! Every [`Expect`] is written by hand from the spec (`proofs/OpenCDR/IR/Spec.lean`, `Text.lean`, `Abi.lean`) and
//! `docs/design/images-ir.md` §4.2–§4.7 and §8, and from `docs/design/ir-proofs.md` §2.1: no verdict here is
//! computed by running a verifier. The bytes come from the spec's wire forms (`bytes`). [`generated`] streams have
//! no expectation: they feed the differential and the fuzzer.

use crate::CONTROL_WINDOW;

mod band;
pub mod bytes;
mod fuzz_stream;
mod generated;
mod header;
mod hostile;
mod limits;
mod matrix;
mod meta_rules;
mod minimal;
mod params;
mod text_edges;
mod text_rules;

pub use band::band_vectors;
pub use bytes::P;
pub use fuzz_stream::check_stream;
pub use generated::{GROUP_FIELD_IDS, Generated, RESERVED_MASKS, Rng, generated, group_union};
pub use text_edges::text_streams;

/// The bytes the host copies for a frame: its first `min(len, 4096)` bytes. The one owner of that rule: the tests,
/// the differential and the fuzz body all read a frame's head through it.
#[must_use]
pub fn head_of(frame: &[u8]) -> &[u8] {
    frame.get(..frame.len().min(CONTROL_WINDOW)).unwrap_or(&[])
}

/// What a conforming verifier answers for a whole stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// Every frame is accepted and `End` completes the stream.
    Accept,
    /// Frames before this index are accepted, and the frame at this index is refused.
    RefuseAtFrame(usize),
    /// Every frame is accepted, and the stream is not complete at its end (`End` missing or short of pages).
    RefuseAtEnd,
}

/// One named stream: its parameter word, its frames as whole frames (prefix and body), and the verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vector {
    /// The vector's name, carrying its story id (`wall_1_…`, `img_4_…`).
    pub name: String,
    /// The 32-byte parameter word.
    pub params: [u8; 32],
    /// The frames, in order, each whole.
    pub frames: Vec<Vec<u8>>,
    /// The verdict, written by hand.
    pub expect: Expect,
}

/// A vector of `params` and `frames` with the given name and verdict.
pub(crate) fn vector(
    name: impl Into<String>,
    params: P,
    frames: Vec<Vec<u8>>,
    expect: Expect,
) -> Vector {
    Vector {
        name: name.into(),
        params: params.bytes(),
        frames,
        expect,
    }
}

/// Every named vector, in a fixed order: the minimal accepted streams, the hostile and accepted twins of the
/// header, parameter, frame and metadata rules, and the 14 × 14 field/mask matrix.
#[must_use]
pub fn named() -> Vec<Vector> {
    let mut all = minimal::all();
    all.extend(hostile::all());
    all.extend(header::all());
    all.extend(limits::all());
    all.extend(params::all());
    all.extend(meta_rules::all());
    all.extend(matrix::all());
    all
}
