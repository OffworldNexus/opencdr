//! WebP test support (dev and build only, never shipped): the decoder every WebP output is read with, the RIFF chunk walker
//! the output allow-list is checked with, and the SHA-256 the golden values are written in.
//!
//! The decoder is `image-webp`'s, the same pin the writer encodes lossless with, called on its own: it shares no code
//! with the writer's lossy path. The second, independent reader is libwebp through Pillow ([`crate::webp_oracle`]).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "the decoder's sizes come from the decoder and the walker checks every length against the file before it reads"
)]

use std::io::Cursor;

use image_webp::WebPDecoder;
use sha2::{Digest, Sha256};

/// A decoded still: its size, its channel count (3 or 4) and its packed 8-bit samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Channels per pixel: 3 for RGB, 4 for RGBA.
    pub channels: usize,
    /// The samples, packed row by row.
    pub samples: Vec<u8>,
}

/// Decodes the still `webp` holds with `image-webp`.
///
/// # Errors
///
/// A message when the decoder refuses the file, or its output size is not a whole number of 3- or 4-channel pixels.
pub fn decode(webp: &[u8]) -> Result<Decoded, String> {
    let mut decoder = WebPDecoder::new(Cursor::new(webp)).map_err(|error| format!("{error:?}"))?;
    let (width, height) = decoder.dimensions();
    let size = decoder
        .output_buffer_size()
        .ok_or("the decoder gives no buffer size")?;
    let mut samples = vec![0_u8; size];
    decoder
        .read_image(&mut samples)
        .map_err(|error| format!("{error:?}"))?;
    let pixels = usize::try_from(u64::from(width) * u64::from(height))
        .map_err(|_| "the picture is too large to check")?;
    let channels = size.checked_div(pixels).unwrap_or(0);
    if !(channels == 3 || channels == 4) || channels * pixels != size {
        return Err(format!("{size} bytes is not a 3- or 4-channel picture"));
    }
    Ok(Decoded {
        width,
        height,
        channels,
        samples,
    })
}

/// The chunk ids of a RIFF WebP in file order, after checking the `RIFF` and `WEBP` headers, the RIFF size, and that every
/// chunk (with its pad byte) lies inside the file.
///
/// # Errors
///
/// A message naming the first header or chunk that does not hold together.
pub fn riff_chunks(webp: &[u8]) -> Result<Vec<[u8; 4]>, String> {
    if webp.get(0..4) != Some(b"RIFF".as_slice()) || webp.get(8..12) != Some(b"WEBP".as_slice()) {
        return Err("the file is not a RIFF WebP".into());
    }
    let riff_size = usize::try_from(le_u32(webp, 4)?).map_err(|_| "the RIFF size is too large")?;
    if riff_size.checked_add(8) != Some(webp.len()) {
        return Err("the RIFF size does not match the file".into());
    }
    let mut ids = Vec::new();
    let mut at = 12_usize;
    while at < webp.len() {
        let id: [u8; 4] = webp
            .get(at..at + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or("a chunk id runs past the file")?;
        let size = usize::try_from(le_u32(webp, at + 4)?).map_err(|_| "a chunk is too large")?;
        let padded = size + (size & 1);
        at = at
            .checked_add(8)
            .and_then(|start| start.checked_add(padded))
            .ok_or("a chunk runs past the file")?;
        if at > webp.len() {
            return Err("a chunk runs past the file".into());
        }
        ids.push(id);
    }
    Ok(ids)
}

/// The little-endian `u32` at `at`, or a message when the file ends first.
fn le_u32(bytes: &[u8], at: usize) -> Result<u32, String> {
    let raw: [u8; 4] = bytes
        .get(at..at + 4)
        .and_then(|raw| raw.try_into().ok())
        .ok_or("a header runs past the file")?;
    Ok(u32::from_le_bytes(raw))
}

/// The SHA-256 of `bytes`, as lowercase hexadecimal: the form the golden values are written in.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
