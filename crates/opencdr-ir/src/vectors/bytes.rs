//! Byte builders for the golden vectors. They write the spec's wire forms directly (little-endian fields, the
//! eight-byte frame prefix, the 32-byte parameter word), so a vector's bytes and its expectation both come from the
//! spec, never from a verifier. Malformed shapes are built with the same functions, field by field.

use crate::{TAG_BEGIN, TAG_END, TAG_FRAME_START, TAG_HEADER, TAG_META, TAG_ROWS};

/// The `Begin` magic, `"OCIR"`.
pub const MAGIC: [u8; 4] = *b"OCIR";

/// Flags bit 0: animation permitted.
pub const ANIM: u16 = 0x0001;
/// Flags bits 1–2, metadata mode `keep` (code 1).
pub const KEEP: u16 = 0x0002;
/// Flags bits 1–2, metadata mode `external` (code 2).
pub const EXTERNAL: u16 = 0x0004;
/// Flags bit 3: multi-page permitted.
pub const PAGES: u16 = 0x0008;
/// Flags bit 4: the alpha twin is accepted too.
pub const ALPHA: u16 = 0x0010;

/// Flags bits 8–15: the layout code.
#[must_use]
pub const fn layout(code: u16) -> u16 {
    code << 8
}

/// One frame: its tag, its body length and the body.
#[must_use]
pub fn raw(tag: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len().saturating_add(8));
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(body);
    out
}

/// A `Begin` with the given magic, IR version and kind.
#[must_use]
pub fn begin_with(magic: [u8; 4], version: u16, kind: u16) -> Vec<u8> {
    let mut body = magic.to_vec();
    body.extend_from_slice(&version.to_le_bytes());
    body.extend_from_slice(&kind.to_le_bytes());
    raw(TAG_BEGIN, &body)
}

/// The canonical `Begin`: `"OCIR"`, IR version 1, the image kind.
#[must_use]
pub fn begin() -> Vec<u8> {
    begin_with(MAGIC, 1, 1)
}

/// The canonical `End`.
#[must_use]
pub fn end() -> Vec<u8> {
    raw(TAG_END, &[])
}

/// A `FrameStart` with the given delay in milliseconds.
#[must_use]
pub fn frame_start(delay_ms: u32) -> Vec<u8> {
    raw(TAG_FRAME_START, &delay_ms.to_le_bytes())
}

/// A `Rows` frame with the given sample bytes.
#[must_use]
pub fn rows(samples: &[u8]) -> Vec<u8> {
    raw(TAG_ROWS, samples)
}

/// A `Rows` frame of `len` sample bytes (any byte is a valid sample).
#[must_use]
pub fn rows_of(len: usize) -> Vec<u8> {
    rows(&vec![0x7F; len])
}

/// A `Meta` frame: a field id, then the value bytes exactly as the field's type lays them out.
#[must_use]
pub fn meta(field: u16, value: &[u8]) -> Vec<u8> {
    let mut body = field.to_le_bytes().to_vec();
    body.extend_from_slice(value);
    raw(TAG_META, &body)
}

/// A text value: `byte_len u16`, then the bytes.
#[must_use]
pub fn text(bytes: &[u8]) -> Vec<u8> {
    let mut out = u16::try_from(bytes.len())
        .unwrap_or(u16::MAX)
        .to_le_bytes()
        .to_vec();
    out.extend_from_slice(bytes);
    out
}

/// A `Meta` frame of a text field.
#[must_use]
pub fn text_meta(field: u16, bytes: &[u8]) -> Vec<u8> {
    meta(field, &text(bytes))
}

/// The fields of an `ImageHeader` (28 bytes). The layout and colour space are raw wire codes, so a vector can
/// name a code the spec does not enable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hdr {
    /// Page width.
    pub width: u32,
    /// Page height.
    pub height: u32,
    /// Layout code.
    pub layout: u16,
    /// Colour-space code.
    pub color: u16,
    /// Frames the page declares.
    pub frames: u32,
    /// Loop count.
    pub loop_count: u32,
    /// Metadata entries the document declares (first header only).
    pub metas: u32,
    /// Pages the document declares (first header only).
    pub pages: u32,
}

impl Hdr {
    /// A first header of one still frame on one page, sRGB.
    #[must_use]
    pub const fn still(width: u32, height: u32, layout: u16) -> Self {
        Self {
            width,
            height,
            layout,
            color: 1,
            frames: 1,
            loop_count: 0,
            metas: 0,
            pages: 1,
        }
    }

    /// A later page's header: one still frame, and the zero counts a later header must carry.
    #[must_use]
    pub const fn later(width: u32, height: u32, layout: u16) -> Self {
        Self {
            pages: 0,
            ..Self::still(width, height, layout)
        }
    }

    /// The `ImageHeader` frame.
    #[must_use]
    pub fn frame(self) -> Vec<u8> {
        let mut body = Vec::with_capacity(28);
        body.extend_from_slice(&self.width.to_le_bytes());
        body.extend_from_slice(&self.height.to_le_bytes());
        body.extend_from_slice(&self.layout.to_le_bytes());
        body.extend_from_slice(&self.color.to_le_bytes());
        body.extend_from_slice(&self.frames.to_le_bytes());
        body.extend_from_slice(&self.loop_count.to_le_bytes());
        body.extend_from_slice(&self.metas.to_le_bytes());
        body.extend_from_slice(&self.pages.to_le_bytes());
        raw(TAG_HEADER, &body)
    }
}

/// The 32-byte `VerifierParams` word: the fields of the spec, with the metadata mask as a full `u64` at offset 24,
/// so a value above 14 bits fills the reserved bytes 26 to 31 and is refused as such.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P {
    /// The `ir_version` word (offset 0).
    pub version: u16,
    /// The `kind` word (offset 2).
    pub kind: u16,
    /// The largest page width (offset 4).
    pub max_width: u32,
    /// The largest page height (offset 8).
    pub max_height: u32,
    /// The colour-space code (offset 12).
    pub color: u16,
    /// The flags word (offset 14).
    pub flags: u16,
    /// The largest `width × height` of one page (offset 16).
    pub max_pixels: u64,
    /// The metadata field mask word and the six reserved bytes after it (offset 24).
    pub meta: u64,
}

impl P {
    /// Parameters for a page of at most 16 × 16 pixels, sRGB, 256 pixels, no metadata, with the given flags.
    #[must_use]
    pub const fn with_flags(flags: u16) -> Self {
        Self {
            version: 1,
            kind: 1,
            max_width: 16,
            max_height: 16,
            color: 1,
            flags,
            max_pixels: 256,
            meta: 0,
        }
    }

    /// The 32 bytes of the word.
    #[must_use]
    pub fn bytes(self) -> [u8; 32] {
        let mut out = Vec::with_capacity(32);
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&self.kind.to_le_bytes());
        out.extend_from_slice(&self.max_width.to_le_bytes());
        out.extend_from_slice(&self.max_height.to_le_bytes());
        out.extend_from_slice(&self.color.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&self.max_pixels.to_le_bytes());
        out.extend_from_slice(&self.meta.to_le_bytes());
        <[u8; 32]>::try_from(out.as_slice()).unwrap_or([0; 32])
    }
}

/// The metadata-capable parameters of a gray 16 × 16 page: keep, every field admitted.
#[must_use]
pub const fn keep_all() -> P {
    P {
        meta: 0x3FFF,
        ..P::with_flags(KEEP | layout(3))
    }
}

/// The value bytes of a rational: numerator then denominator, both `u32`.
#[must_use]
pub fn rational(numerator: u32, denominator: u32) -> Vec<u8> {
    let mut out = numerator.to_le_bytes().to_vec();
    out.extend_from_slice(&denominator.to_le_bytes());
    out
}
