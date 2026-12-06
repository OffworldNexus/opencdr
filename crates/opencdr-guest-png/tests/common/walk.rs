//! Byte walkers for the tests: the PNG chunk list (with each CRC checked) and the IR frame prefixes, which the
//! hostile tests patch. Neither interprets a body beyond its length.

// Test support: offsets are computed from lengths the walker has just read, and each access is checked by the
// `get` that precedes it. The lints that would flag this arithmetic are for production code.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

/// One PNG chunk as the file holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// The four-byte type.
    pub ty: [u8; 4],
    /// The chunk body.
    pub data: Vec<u8>,
    /// Whether the stored CRC equals the CRC of the type and the body.
    pub crc_ok: bool,
}

/// Walks the chunk list of a PNG or APNG.
///
/// # Errors
///
/// A message when the signature is wrong or a chunk runs past the end.
pub fn png_chunks(bytes: &[u8]) -> Result<Vec<Chunk>, String> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.get(..8) != Some(SIGNATURE.as_slice()) {
        return Err("the signature is wrong".into());
    }
    let mut chunks = Vec::new();
    let mut at = 8_usize;
    while at < bytes.len() {
        let len_bytes = bytes.get(at..at + 4).ok_or("a chunk length is cut short")?;
        let len = usize::try_from(u32::from_be_bytes(
            <[u8; 4]>::try_from(len_bytes).map_err(|e| format!("{e}"))?,
        ))
        .map_err(|e| format!("{e}"))?;
        let ty_at = at + 4;
        let data_at = ty_at + 4;
        let crc_at = data_at + len;
        let ty = <[u8; 4]>::try_from(
            bytes
                .get(ty_at..data_at)
                .ok_or("a chunk type is cut short")?,
        )
        .map_err(|e| format!("{e}"))?;
        let data = bytes
            .get(data_at..crc_at)
            .ok_or("a chunk body runs past the file")?
            .to_vec();
        let stored = bytes
            .get(crc_at..crc_at + 4)
            .ok_or("a chunk CRC is cut short")?;
        let crc_ok = stored == opencdr_crc(&ty, &data).to_be_bytes();
        chunks.push(Chunk { ty, data, crc_ok });
        at = crc_at + 4;
    }
    Ok(chunks)
}

/// The CRC-32 of a chunk's type and body. It is a second implementation on purpose, independent of the encoder's
/// table-driven `encode/crc.rs` (and of the testkit's): the oracle must not share the encoder's code, or a CRC bug
/// would hide in both. It is bit by bit, with no table.
#[must_use]
pub fn opencdr_crc(ty: &[u8], data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in ty.iter().chain(data.iter()) {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The offsets, tags and body lengths of the IR frames of `stream`, read from their prefixes alone.
///
/// # Errors
///
/// A message when a prefix runs past the end of the stream.
pub fn ir_frames(stream: &[u8]) -> Result<Vec<(u32, usize, u32)>, String> {
    let mut frames = Vec::new();
    let mut at = 0_usize;
    while at < stream.len() {
        let prefix = stream
            .get(at..at + 8)
            .ok_or("a frame prefix is cut short")?;
        let tag =
            u32::from_le_bytes(<[u8; 4]>::try_from(&prefix[..4]).map_err(|e| format!("{e}"))?);
        let len =
            u32::from_le_bytes(<[u8; 4]>::try_from(&prefix[4..]).map_err(|e| format!("{e}"))?);
        frames.push((tag, at, len));
        at = at
            .checked_add(8)
            .and_then(|head| head.checked_add(usize::try_from(len).ok()?))
            .ok_or("a frame runs past the stream")?;
    }
    Ok(frames)
}

/// Overwrites the little-endian `u32` at `at` of `stream`.
///
/// # Errors
///
/// A message when `at` is past the end.
pub fn poke_u32(stream: &mut [u8], at: usize, value: u32) -> Result<(), String> {
    let slot = stream
        .get_mut(at..at + 4)
        .ok_or("the patch is past the stream")?;
    slot.copy_from_slice(&value.to_le_bytes());
    Ok(())
}
