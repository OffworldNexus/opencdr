//! One frame of the wire: its 8-byte prefix, its typed body and the canonical encoding of both
//! (ADR-0002 §1, design §4.4). A frame does not know its place in the stream; `document` does.

use crate::constants::{
    IR_VERSION, KIND_IMAGE, KNOWN_TAGS, MAGIC, TAG_BEGIN, TAG_END, TAG_FRAME_START, TAG_HEADER,
    TAG_META, TAG_ROWS,
};
use crate::error::IrError;
use crate::layout::{ColorSpace, Layout};
use crate::meta::MetaEntry;
use crate::wire::{Reader, expect_body, push_bytes, u32_len};

/// The `ImageHeader` body: the page's fitted geometry and layout, and the counts it declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageHeader {
    /// Page width in pixels: the fitted, oriented output size.
    pub width: u32,
    /// Page height in pixels: the fitted, oriented output size.
    pub height: u32,
    /// Pixel layout of the document.
    pub layout: Layout,
    /// Colour space of the document.
    pub color_space: ColorSpace,
    /// Frames the page declares.
    pub frame_count: u32,
    /// Loop count of the animation, `0` meaning forever.
    pub loop_count: u32,
    /// Metadata entries the document declares; `0` in every later page's header.
    pub meta_count: u32,
    /// Pages the document declares; `0` in every later page's header.
    pub page_count: u32,
}

/// One frame of the wire. `Rows` borrows its samples from the bytes it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame<'a> {
    /// `Begin`: the magic, the IR version and the kind. The first frame of every stream.
    Begin,
    /// `ImageHeader`: opens every page.
    Header(ImageHeader),
    /// `Meta`: one typed metadata entry, after the first header only.
    Meta(MetaEntry),
    /// `FrameStart`: opens one animation frame.
    FrameStart {
        /// Delay of the frame in milliseconds.
        delay_ms: u32,
    },
    /// `Rows`: one band of samples. Its length is derived from the page's header.
    Rows(&'a [u8]),
    /// `End`: the last frame of every stream.
    End,
}

impl<'a> Frame<'a> {
    /// The frame's tag.
    #[must_use]
    pub fn tag(&self) -> u32 {
        match self {
            Self::Begin => TAG_BEGIN,
            Self::Header(_) => TAG_HEADER,
            Self::Meta(_) => TAG_META,
            Self::FrameStart { .. } => TAG_FRAME_START,
            Self::Rows(_) => TAG_ROWS,
            Self::End => TAG_END,
        }
    }

    /// Reads the frame at the start of `input`, which must carry the tag `expected`, and returns it
    /// with the bytes after it. `rows_len` is the body length that the page's header derives for a
    /// `Rows` frame; it is ignored for every other tag. A `Rows` body is borrowed from `input`.
    ///
    /// The tag is checked before the body length is read: a tag outside IR v1 is `UnknownTag`, and a
    /// defined tag other than `expected` is `UnexpectedFrame`, whatever length the prefix declares.
    /// Only then is the body taken, and a body longer than the input is `Truncated`, so no
    /// allocation follows a length that the input cannot back.
    pub fn read_expected(
        input: &'a [u8],
        expected: u32,
        rows_len: u64,
    ) -> Result<(Self, &'a [u8]), IrError> {
        let mut reader = Reader::new(input);
        let tag = reader.u32()?;
        let body_len = reader.u32()?;
        if !KNOWN_TAGS.contains(&tag) {
            return Err(IrError::UnknownTag);
        }
        if tag != expected {
            return Err(IrError::UnexpectedFrame { tag });
        }
        let body = reader.take(usize::try_from(body_len).map_err(|_| IrError::Truncated)?)?;
        Ok((Self::from_body(tag, body, rows_len)?, reader.into_rest()))
    }

    /// Appends the canonical bytes of this frame: the tag, the body length, then the body.
    pub fn encode(&self, out: &mut Vec<u8>) -> Result<(), IrError> {
        if let Self::Rows(samples) = self {
            return put_frame(out, TAG_ROWS, samples);
        }
        let body = self.body()?;
        put_frame(out, self.tag(), &body)
    }

    fn from_body(tag: u32, body: &'a [u8], rows_len: u64) -> Result<Self, IrError> {
        Ok(match tag {
            TAG_BEGIN => {
                expect_body(tag, body, 8)?;
                let mut reader = Reader::new(body);
                if reader.array::<4>()? != MAGIC {
                    return Err(IrError::BadMagic);
                }
                if reader.u16()? != IR_VERSION {
                    return Err(IrError::UnsupportedVersion);
                }
                if reader.u16()? != KIND_IMAGE {
                    return Err(IrError::UnsupportedKind);
                }
                Self::Begin
            }
            TAG_HEADER => {
                expect_body(tag, body, 28)?;
                Self::Header(ImageHeader::decode(body)?)
            }
            TAG_META => Self::Meta(MetaEntry::decode(body)?),
            TAG_FRAME_START => {
                expect_body(tag, body, 4)?;
                Self::FrameStart {
                    delay_ms: Reader::new(body).u32()?,
                }
            }
            TAG_ROWS => {
                expect_body(tag, body, rows_len)?;
                Self::Rows(body)
            }
            TAG_END => {
                expect_body(tag, body, 0)?;
                Self::End
            }
            _ => return Err(IrError::UnknownTag),
        })
    }

    fn body(&self) -> Result<Vec<u8>, IrError> {
        let mut body = Vec::new();
        match self {
            Self::Begin => {
                push_bytes(&mut body, &MAGIC)?;
                push_bytes(&mut body, &IR_VERSION.to_le_bytes())?;
                push_bytes(&mut body, &KIND_IMAGE.to_le_bytes())?;
            }
            Self::Header(header) => header.encode(&mut body)?,
            Self::Meta(entry) => entry.encode_body(&mut body)?,
            Self::FrameStart { delay_ms } => push_bytes(&mut body, &delay_ms.to_le_bytes())?,
            Self::Rows(samples) => push_bytes(&mut body, samples)?,
            Self::End => {}
        }
        Ok(body)
    }
}

impl ImageHeader {
    fn decode(body: &[u8]) -> Result<Self, IrError> {
        let mut reader = Reader::new(body);
        Ok(Self {
            width: reader.u32()?,
            height: reader.u32()?,
            layout: Layout::from_code(reader.u16()?)?,
            color_space: ColorSpace::from_code(reader.u16()?)?,
            frame_count: reader.u32()?,
            loop_count: reader.u32()?,
            meta_count: reader.u32()?,
            page_count: reader.u32()?,
        })
    }

    fn encode(&self, out: &mut Vec<u8>) -> Result<(), IrError> {
        push_bytes(out, &self.width.to_le_bytes())?;
        push_bytes(out, &self.height.to_le_bytes())?;
        push_bytes(out, &self.layout.code().to_le_bytes())?;
        push_bytes(out, &self.color_space.code().to_le_bytes())?;
        push_bytes(out, &self.frame_count.to_le_bytes())?;
        push_bytes(out, &self.loop_count.to_le_bytes())?;
        push_bytes(out, &self.meta_count.to_le_bytes())?;
        push_bytes(out, &self.page_count.to_le_bytes())
    }
}

fn put_frame(out: &mut Vec<u8>, tag: u32, body: &[u8]) -> Result<(), IrError> {
    push_bytes(out, &tag.to_le_bytes())?;
    push_bytes(out, &u32_len(body.len())?.to_le_bytes())?;
    push_bytes(out, body)
}
