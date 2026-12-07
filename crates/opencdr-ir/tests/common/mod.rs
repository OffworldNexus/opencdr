//! Byte builders shared by the IR suites. They write frames that the canonical writer refuses on
//! purpose, so every malformed shape is built exactly as a hostile stream would carry it.
#![allow(
    dead_code,
    reason = "each suite uses a different subset of these builders"
)]

pub mod params;
pub mod reference;

use std::error::Error;

use opencdr_ir::{
    Frame, Geometry, IR_VERSION, IrError, KIND_IMAGE, Layout, MAGIC, TAG_BEGIN, TAG_END,
    TAG_FRAME_START, TAG_HEADER, TAG_META, TAG_ROWS,
};

/// A recognisable payload that a malformed stream can carry. No error text may echo it.
pub const SECRET: &[u8] = b"SECRETPAYLOAD";

/// `len` deterministic sample bytes, so that a band or frame can be checked byte for byte.
pub fn pattern(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| seed.wrapping_add(u8::try_from(i % 251).unwrap_or(0)))
        .collect()
}

/// The samples of one frame of a `width × height` page in `layout`.
pub fn sample_len(width: u32, height: u32, layout: Layout) -> Result<usize, Box<dyn Error>> {
    Ok(usize::try_from(
        Geometry::new(width, height, layout)?.sample_bytes()?,
    )?)
}

/// The canonical bytes of one frame, as the writer emits it.
pub fn encode(frame: &Frame<'_>) -> Result<Vec<u8>, IrError> {
    let mut out = Vec::new();
    frame.encode(&mut out)?;
    Ok(out)
}

/// The `(tag, body length)` of each frame in `bytes`, in order. It walks the prefixes only.
pub fn frame_list(bytes: &[u8]) -> Result<Vec<(u32, usize)>, Box<dyn Error>> {
    let mut frames = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let tag = u32::from_le_bytes(rest.get(..4).ok_or("tag")?.try_into()?);
        let len = usize::try_from(u32::from_le_bytes(
            rest.get(4..8).ok_or("length")?.try_into()?,
        ))?;
        frames.push((tag, len));
        let step = len.checked_add(8).ok_or("length overflow")?;
        rest = rest.get(step..).ok_or("body past the end")?;
    }
    Ok(frames)
}

/// A frame with an arbitrary tag and body, for shapes the writer will not produce.
pub fn raw(tag: u32, body: &[u8]) -> Vec<u8> {
    let mut out = tag.to_le_bytes().to_vec();
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(body);
    out
}

/// The body of `Begin` with the given magic, version and kind.
pub fn begin_body(magic: [u8; 4], version: u16, kind: u16) -> Vec<u8> {
    let mut body = magic.to_vec();
    body.extend_from_slice(&version.to_le_bytes());
    body.extend_from_slice(&kind.to_le_bytes());
    body
}

/// A valid `Begin`.
pub fn begin() -> Vec<u8> {
    raw(TAG_BEGIN, &begin_body(MAGIC, IR_VERSION, KIND_IMAGE))
}

/// A valid `End`.
pub fn end() -> Vec<u8> {
    raw(TAG_END, &[])
}

/// A `FrameStart` with the given delay.
pub fn frame_start(delay_ms: u32) -> Vec<u8> {
    raw(TAG_FRAME_START, &delay_ms.to_le_bytes())
}

/// A `Rows` frame with the given samples.
pub fn rows(samples: &[u8]) -> Vec<u8> {
    raw(TAG_ROWS, samples)
}

/// A `Meta` frame: a field id, then the value bytes.
pub fn meta(field: u16, value: &[u8]) -> Vec<u8> {
    let mut body = field.to_le_bytes().to_vec();
    body.extend_from_slice(value);
    raw(TAG_META, &body)
}

/// A `Meta` frame of a text field.
pub fn text_meta(field: u16, text: &[u8]) -> Vec<u8> {
    let mut value = u16::try_from(text.len())
        .unwrap_or(u16::MAX)
        .to_le_bytes()
        .to_vec();
    value.extend_from_slice(text);
    meta(field, &value)
}

/// The fields of an `ImageHeader`; the layout and colour space are raw wire codes.
pub struct Hdr {
    pub width: u32,
    pub height: u32,
    pub layout: u16,
    pub color_space: u16,
    pub frames: u32,
    pub metas: u32,
    pub pages: u32,
}

impl Hdr {
    /// A valid single-frame, single-page header of sRGB pixels in `layout`.
    pub fn new(width: u32, height: u32, layout: u16) -> Self {
        Self {
            width,
            height,
            layout,
            color_space: 1,
            frames: 1,
            metas: 0,
            pages: 1,
        }
    }
}

/// An `ImageHeader` frame with `loop_count` 0.
pub fn header(hdr: &Hdr) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&hdr.width.to_le_bytes());
    body.extend_from_slice(&hdr.height.to_le_bytes());
    body.extend_from_slice(&hdr.layout.to_le_bytes());
    body.extend_from_slice(&hdr.color_space.to_le_bytes());
    body.extend_from_slice(&hdr.frames.to_le_bytes());
    body.extend_from_slice(&0u32.to_le_bytes());
    body.extend_from_slice(&hdr.metas.to_le_bytes());
    body.extend_from_slice(&hdr.pages.to_le_bytes());
    raw(TAG_HEADER, &body)
}
