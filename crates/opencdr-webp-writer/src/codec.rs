//! The two codecs, each called once per still with a picture the guards have admitted. Lossy is `webp-lossy` (VP8, with
//! an `ALPH` chunk only when the picture has alpha); lossless is `image-webp` (VP8L, a simple `RIFF` container). Neither
//! codec is given metadata, so neither writes `ICCP`, `EXIF` or `XMP`; neither writes `ANIM` or `ANMF`.

use image_webp::{ColorType, WebPEncoder};

use crate::error::EncodeError;
use crate::guard::{Mode, Shape};

/// Encodes the picture `bytes` (exactly `shape.len` bytes of 8-bit RGB or RGBA samples) under `mode`.
///
/// # Errors
///
/// [`EncodeError::Internal`] when the codec returns an error. The guards have already ruled out every input the codecs
/// assert on, so an error here is the codec's own refusal, never an input the writer should have passed.
pub(crate) fn encode(mode: Mode, shape: Shape, bytes: &[u8]) -> Result<Vec<u8>, EncodeError> {
    match mode {
        Mode::Lossless => lossless(shape, bytes),
        Mode::Lossy { quality } => lossy(quality, shape, bytes),
    }
}

/// VP8 through `webp-lossy` at `quality`; RGBA goes through its alpha path, which writes an `ALPH` chunk only when some
/// pixel is not opaque.
fn lossy(quality: u8, shape: Shape, bytes: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let encoder = webp_lossy::Encoder::new(webp_lossy::Config::new(f32::from(quality)));
    let out = if shape.alpha {
        encoder.encode_rgba(shape.width, shape.height, bytes)
    } else {
        encoder.encode_rgb(shape.width, shape.height, bytes)
    };
    out.map_err(|_| EncodeError::Internal)
}

/// VP8L through `image-webp`, into a `Vec` the caller owns.
fn lossless(shape: Shape, bytes: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let color = if shape.alpha {
        ColorType::Rgba8
    } else {
        ColorType::Rgb8
    };
    let mut out = Vec::new();
    WebPEncoder::new(&mut out)
        .encode(bytes, shape.width, shape.height, color)
        .map_err(|_| EncodeError::Internal)?;
    Ok(out)
}
