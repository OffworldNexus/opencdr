//! The wire prefix every frame starts with: its tag and its body length, both `u32` little-endian (design §4.4).
//! These are the only readers of a raw prefix outside the canonical frame reader, so the tools and the encoder
//! share them rather than each re-reading eight bytes.

/// The bytes of a frame prefix: the tag and the body length.
pub const PREFIX_BYTES: usize = 8;

/// The tag and the body length of the frame whose prefix starts `bytes`, or `None` when `bytes` is shorter than a
/// prefix. The length is the body's alone; the frame occupies `PREFIX_BYTES` more.
#[must_use]
pub fn split_prefix(bytes: &[u8]) -> Option<(u32, u32)> {
    let [t0, t1, t2, t3, l0, l1, l2, l3, ..] = *bytes else {
        return None;
    };
    Some((
        u32::from_le_bytes([t0, t1, t2, t3]),
        u32::from_le_bytes([l0, l1, l2, l3]),
    ))
}

/// The total length of the frame that starts `bytes` (its prefix and its body), or `None` when the prefix is cut
/// short or the length overflows `usize`. It does not check that the bytes hold that many.
#[must_use]
pub fn frame_len(bytes: &[u8]) -> Option<usize> {
    let (_, body) = split_prefix(bytes)?;
    usize::try_from(body).ok()?.checked_add(PREFIX_BYTES)
}
