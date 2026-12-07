//! The body of the reference verifier's fuzz target (`fuzz/fuzz_targets/verify_reference.rs`) and of its stable smoke
//! test (`crates/opencdr-ir/tests/fuzz_verify_reference_smoke.rs`), in one place so a seed that fails in one fails in the
//! other. One input names one stream: its parameter word and its frames come from a valid document of [`generated`],
//! then the input's bytes choose the parameter source, the metadata word class and a few frame edits.
//!
//! The body runs the reference the way the host does: each frame's head through [`super::head_of`], and the caller
//! stops at the first refusal. A panic anywhere in the reference fails the caller.
//!
//! It checks one property, T4 (accept implies canonical), and only a partial form of it. When every frame and `end`
//! accept, `parse` must read the stream and `serialise` must write the same bytes back. Both are this crate's own
//! reader and writer, not an independent oracle, so the check shows that an accepted stream round-trips through the
//! owner's frame reader and writer; it does not show that the spec's `parse` agrees (`docs/design/ir-reference-verifier.md`).
//! Messages name the property and the frame index, never input bytes.

use super::generated::{Generated, RESERVED_MASKS, generated};
use super::head_of;
use crate::reference::{ReferenceVerifier, State};
use crate::{parse, serialise};

/// The most frame edits one input makes. A valid document with a few edits is the mutation the generator makes, and it
/// keeps enough streams valid to reach the canonical-encoding oracle.
const MAX_EDITS: usize = 2;

/// Judges one fuzz input. `Ok(true)` when the stream was accepted end to end, so T4 was checked; `Ok(false)` when
/// a frame or `end` refused it.
///
/// # Errors
///
/// The first property the input violates, with the frame index where it failed.
pub fn check_stream(data: &[u8]) -> Result<bool, String> {
    let base = generated(seed_of(data), 1)
        .into_iter()
        .next()
        .ok_or_else(|| "the generator gave no stream".to_owned())?;
    let Generated { params, frames } = mutate_from(data, base);
    judge(&params, &frames)
}

/// The generator seed of an input: every byte folds into the state.
fn seed_of(data: &[u8]) -> u64 {
    data.iter().fold(0x9E37_79B9_7F4A_7C15_u64, |state, byte| {
        state.rotate_left(5) ^ u64::from(*byte)
    })
}

/// The byte at `at`, or `0` past the end.
fn byte_at(bytes: &[u8], at: usize) -> u8 {
    bytes.get(at).copied().unwrap_or(0)
}

/// The stream an input names. The first byte picks the parameter source: the document's own word (0), the document's
/// word with a metadata word drawn from the input (1), an arbitrary 32-byte word (2), or the document's word with its
/// first 24 bytes drawn from the input (3). The rest is read three bytes at a time as at most [`MAX_EDITS`] frame edits.
fn mutate_from(data: &[u8], base: Generated) -> Generated {
    let Generated {
        mut params,
        mut frames,
    } = base;
    let (selector, rest) = data
        .split_first()
        .map_or((0, data), |(first, tail)| (*first, tail));
    match selector % 4 {
        1 => {
            let word = fourth_word(rest);
            for (slot, byte) in params.iter_mut().skip(24).zip(word.to_le_bytes()) {
                *slot = byte;
            }
        }
        2 => params = std::array::from_fn(|index| byte_at(rest, index)),
        3 => {
            for (index, slot) in params.iter_mut().enumerate().take(24) {
                *slot = byte_at(rest, index);
            }
        }
        _ => {}
    }
    for chunk in rest.as_chunks::<3>().0.iter().take(MAX_EDITS) {
        edit(&mut frames, chunk);
    }
    Generated { params, frames }
}

/// The metadata word an input names: empty, a single bit, a reserved value or the input's own eight bytes.
fn fourth_word(rest: &[u8]) -> u64 {
    let class = byte_at(rest, 0);
    let value = u64::from_le_bytes(std::array::from_fn(|index| {
        byte_at(rest, index.saturating_add(1))
    }));
    match class % 4 {
        0 => 0,
        1 => 1_u64 << u32::from(class / 4).checked_rem(14).unwrap_or(0),
        2 => RESERVED_MASKS
            .get(
                usize::from(class / 4)
                    .checked_rem(RESERVED_MASKS.len())
                    .unwrap_or(0),
            )
            .copied()
            .unwrap_or(u64::MAX),
        _ => value,
    }
}

/// One frame edit from three input bytes: which frame, which byte, and the operation (a flip, a truncation, a removal,
/// a duplication). An empty stream has nothing to edit.
fn edit(frames: &mut Vec<Vec<u8>>, chunk: &[u8]) {
    let (Some(&which), Some(&at), Some(&op)) = (chunk.first(), chunk.get(1), chunk.get(2)) else {
        return;
    };
    let count = frames.len();
    let Some(index) = usize::from(which).checked_rem(count) else {
        return;
    };
    match op % 4 {
        0 => {
            let flipped = frames.get_mut(index).and_then(|frame| {
                let position = usize::from(at).checked_rem(frame.len())?;
                frame.get_mut(position)
            });
            if let Some(byte) = flipped {
                *byte ^= op | 1;
            }
        }
        1 => {
            if let Some(frame) = frames.get_mut(index) {
                frame.pop();
            }
        }
        2 => {
            if count > 1 {
                frames.remove(index);
            }
        }
        _ => {
            if let Some(copy) = frames.get(index).cloned() {
                frames.insert(index, copy);
            }
        }
    }
}

/// Runs the reference over the frames the way the host does, then checks T4 when the stream is accepted.
fn judge(params: &[u8; 32], frames: &[Vec<u8>]) -> Result<bool, String> {
    let mut state = State::start();
    for frame in frames {
        let len = u64::try_from(frame.len()).unwrap_or(u64::MAX);
        match ReferenceVerifier::step(params, &state, head_of(frame), len) {
            Some(next) => state = next,
            None => return Ok(false),
        }
    }
    if !ReferenceVerifier::end(params, &state) {
        return Ok(false);
    }
    let stream = frames.concat();
    let document = parse(&stream)
        .map_err(|error| format!("an accepted stream is refused by parse: {error:?}"))?;
    let bytes = serialise(&document)
        .map_err(|error| format!("an accepted stream does not serialise: {error:?}"))?;
    if bytes == stream {
        Ok(true)
    } else {
        Err("an accepted stream is not canonical: serialise(parse) differs".to_owned())
    }
}
