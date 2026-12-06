//! Toy verifier-like crate for the Charon/Aeneas spike (scratch only, not in the repo).
#![no_std]
#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    Truncated,
    TooManyFrames,
    BadTag,
    NonCanonical,
    TrailingBytes,
}

pub const MAX_FRAMES: u32 = 1024;
const TAG_PIXEL: u8 = 1;
const TAG_SKIP: u8 = 2;

/// Header: u32 little-endian frame count, then `count` frames of two bytes: tag, value.
/// Canonical: value must be 0..=127. Trailing bytes are rejected.
/// Variant 2: no `return` inside the loop (Aeneas rejects early returns in loops).
pub fn verify(input: &[u8]) -> Result<u32, Reject> {
    let count = read_count(input)?;
    if count > MAX_FRAMES {
        return Err(Reject::TooManyFrames);
    }
    let end = walk_frames(input, count)?;
    if end != input.len() {
        return Err(Reject::TrailingBytes);
    }
    Ok(count)
}

fn walk_frames(input: &[u8], count: u32) -> Result<usize, Reject> {
    let mut pos: usize = 4;
    let mut i: u32 = 0;
    let mut failed: Option<Reject> = None;
    while i < count {
        match frame_at(input, pos) {
            Ok(next) => {
                pos = next;
            }
            Err(e) => {
                failed = Some(e);
                break;
            }
        }
        i += 1;
    }
    match failed {
        Some(e) => Err(e),
        None => Ok(pos),
    }
}

fn frame_at(input: &[u8], pos: usize) -> Result<usize, Reject> {
    let tag = match input.get(pos) {
        Some(t) => *t,
        None => return Err(Reject::Truncated),
    };
    match tag {
        TAG_PIXEL | TAG_SKIP => {}
        _ => return Err(Reject::BadTag),
    }
    let value = match input.get(pos + 1) {
        Some(v) => *v,
        None => return Err(Reject::Truncated),
    };
    if value > 127 {
        return Err(Reject::NonCanonical);
    }
    Ok(pos + 2)
}

fn read_count(input: &[u8]) -> Result<u32, Reject> {
    match (input.get(0), input.get(1), input.get(2), input.get(3)) {
        (Some(a), Some(b), Some(c), Some(d)) => Ok(u32::from_le_bytes([*a, *b, *c, *d])),
        _ => Err(Reject::Truncated),
    }
}
