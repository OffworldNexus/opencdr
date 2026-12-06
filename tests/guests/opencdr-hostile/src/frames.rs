//! Frame bytes for the hostile scenarios. The honest control is written by the canonical IR writer; every other frame is
//! built here, byte by byte, because the point of those scenarios is a frame the canonical writer would never produce:
//! a wrong length, a wrong tag, a short body, a frame outside the frame size.

/// `Begin` (`OCIR`, version 1, kind 1).
pub const TAG_BEGIN: u32 = 0x0001;
/// `End`.
pub const TAG_END: u32 = 0x0002;
/// `ImageHeader`.
pub const TAG_HEADER: u32 = 0x0101;
/// `Meta`.
pub const TAG_META: u32 = 0x0102;
/// `FrameStart`.
pub const TAG_FRAME_START: u32 = 0x0103;
/// `Rows`.
pub const TAG_ROWS: u32 = 0x0104;

/// A frame whose prefix declares `declared` bytes of body, followed by `body` exactly as given.
#[must_use]
pub fn raw_frame(tag: u32, declared: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&declared.to_le_bytes());
    out.extend_from_slice(body);
    out
}

/// A frame whose prefix declares exactly the length of `body`.
#[must_use]
pub fn frame(tag: u32, body: &[u8]) -> Vec<u8> {
    let declared = u32::try_from(body.len()).unwrap_or(u32::MAX);
    raw_frame(tag, declared, body)
}

/// The `Begin` frame, canonical.
#[must_use]
pub fn begin() -> Vec<u8> {
    let mut body = b"OCIR".to_vec();
    body.extend_from_slice(&1_u16.to_le_bytes());
    body.extend_from_slice(&1_u16.to_le_bytes());
    frame(TAG_BEGIN, &body)
}

/// The fields of an `ImageHeader` body, in wire order.
#[derive(Debug, Clone, Copy)]
pub struct Header {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The layout code.
    pub layout: u16,
    /// The colour-space code.
    pub colour: u16,
    /// The frame count.
    pub frames: u32,
    /// The loop count.
    pub loops: u32,
    /// The metadata count.
    pub metas: u32,
    /// The page count.
    pub pages: u32,
}

impl Header {
    /// A still page of `width × height` in `layout`, sRGB, one frame, one page, no metadata.
    #[must_use]
    pub const fn still(width: u32, height: u32, layout: u16) -> Self {
        Self {
            width,
            height,
            layout,
            colour: 1,
            frames: 1,
            loops: 0,
            metas: 0,
            pages: 1,
        }
    }

    /// The `ImageHeader` frame.
    #[must_use]
    pub fn frame(self) -> Vec<u8> {
        let mut body = Vec::with_capacity(28);
        body.extend_from_slice(&self.width.to_le_bytes());
        body.extend_from_slice(&self.height.to_le_bytes());
        body.extend_from_slice(&self.layout.to_le_bytes());
        body.extend_from_slice(&self.colour.to_le_bytes());
        body.extend_from_slice(&self.frames.to_le_bytes());
        body.extend_from_slice(&self.loops.to_le_bytes());
        body.extend_from_slice(&self.metas.to_le_bytes());
        body.extend_from_slice(&self.pages.to_le_bytes());
        frame(TAG_HEADER, &body)
    }
}

/// A `FrameStart` frame with no delay.
#[must_use]
pub fn frame_start() -> Vec<u8> {
    frame(TAG_FRAME_START, &0_u32.to_le_bytes())
}

/// A `Rows` frame of `len` bytes of a fixed pattern.
#[must_use]
pub fn rows(len: usize) -> Vec<u8> {
    let body: Vec<u8> = (0..len)
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    frame(TAG_ROWS, &body)
}

/// The `End` frame.
#[must_use]
pub fn end() -> Vec<u8> {
    frame(TAG_END, &[])
}

/// A `Meta` frame of `field` with `payload` as its value bytes.
#[must_use]
pub fn meta(field: u16, payload: &[u8]) -> Vec<u8> {
    let mut body = field.to_le_bytes().to_vec();
    body.extend_from_slice(payload);
    frame(TAG_META, &body)
}

/// The payload of a text field: its byte length as `u16`, then the bytes.
#[must_use]
pub fn text(bytes: &[u8]) -> Vec<u8> {
    let mut out = u16::try_from(bytes.len())
        .unwrap_or(u16::MAX)
        .to_le_bytes()
        .to_vec();
    out.extend_from_slice(bytes);
    out
}

/// The bytes of one sample frame of `layout` for a 2 × 2 page, as a canonical stream (`Begin`, header, frame start,
/// rows, `End`) with each frame as its own vector, so a scenario can reorder or cut it.
#[must_use]
pub fn two_by_two(layout: u16, channels_bytes: usize) -> Vec<Vec<u8>> {
    vec![
        begin(),
        Header::still(2, 2, layout).frame(),
        frame_start(),
        rows(4 * channels_bytes),
        end(),
    ]
}
