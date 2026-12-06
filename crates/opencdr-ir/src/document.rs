//! A whole document as its one canonical stream: `Begin`, the first page (its header, the metadata,
//! its frames), each later page, then `End` (ADR-0002 §1, design §4.4).
//!
//! `parse` reads exactly the frames that the counts declare and no more, and it sizes no buffer
//! from a count: memory follows the bytes present. `serialise` refuses every document that `parse`
//! could not read back to the same bytes.

use crate::constants::{TAG_BEGIN, TAG_END, TAG_FRAME_START, TAG_HEADER, TAG_META, TAG_ROWS};
use crate::error::IrError;
use crate::frame::{Frame, ImageHeader};
use crate::layout::{ColorSpace, Geometry, Layout};
use crate::meta::MetaEntry;
use crate::wire::{push_bytes, push_one, u32_len};

/// One animation frame of a page: its delay, and its samples with every band concatenated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnimFrame {
    /// Delay in milliseconds; `0` for a page of one frame.
    pub delay_ms: u32,
    /// The samples of the whole frame, band after band: `height × width × C` bytes.
    pub samples: Vec<u8>,
}

/// One page: its fitted geometry, layout and colour space, and its frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Page width in pixels.
    pub width: u32,
    /// Page height in pixels.
    pub height: u32,
    /// Pixel layout, the same on every page of a document.
    pub layout: Layout,
    /// Colour space, the same on every page of a document.
    pub color_space: ColorSpace,
    /// Loop count of the animation, `0` meaning forever.
    pub loop_count: u32,
    /// The frames of the page, in order.
    pub frames: Vec<AnimFrame>,
}

/// A document: its metadata, carried once by the first page, and its pages in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Metadata entries, in ascending field-id order.
    pub metadata: Vec<MetaEntry>,
    /// The pages, at least one.
    pub pages: Vec<Page>,
}

/// Reads the canonical stream of one whole document. Every byte must belong to a frame that the
/// grammar places, in the order it places it, with the body length its tag and geometry fix.
///
/// This materialises the document: every `Rows` body is copied into its frame, so memory is about
/// the length of `stream`. It is for tests and tools. Cap the stream's length before calling it.
/// Encoders and the Rust reference verifier read frame by frame with [`Frame::read_expected`]
/// instead, which borrows each `Rows` body from the input.
pub fn parse(stream: &[u8]) -> Result<Document, IrError> {
    let mut cursor = Cursor { rest: stream };
    cursor.take(TAG_BEGIN, 0)?;
    let first = cursor.header()?;
    if first.page_count == 0 {
        return Err(IrError::NoPages);
    }
    let mut document = Document {
        metadata: Vec::new(),
        pages: Vec::new(),
    };
    for index in 0..u64::from(first.page_count) {
        let header = if index == 0 {
            read_metadata(&mut cursor, &mut document.metadata, first.meta_count)?;
            first
        } else {
            later_header(&mut cursor)?
        };
        push_one(&mut document.pages, read_page(&mut cursor, &header)?)?;
    }
    cursor.take(TAG_END, 0)?;
    if cursor.rest.is_empty() {
        Ok(document)
    } else {
        Err(IrError::TrailingBytes)
    }
}

/// Writes the one canonical stream of `document`. Anything that `parse` could not read back to the
/// same document is refused: no pages, metadata out of order, samples that do not match their
/// geometry, and counts or lengths that do not fit their wire fields.
pub fn serialise(document: &Document) -> Result<Vec<u8>, IrError> {
    if document.pages.is_empty() {
        return Err(IrError::NoPages);
    }
    check_metadata_order(&document.metadata)?;
    let meta_count = u32_len(document.metadata.len())?;
    let page_count = u32_len(document.pages.len())?;
    let mut out = Vec::new();
    Frame::Begin.encode(&mut out)?;
    for (index, page) in document.pages.iter().enumerate() {
        let counts = if index == 0 {
            (meta_count, page_count)
        } else {
            (0, 0)
        };
        let metadata: &[MetaEntry] = if index == 0 { &document.metadata } else { &[] };
        write_page(&mut out, page, counts, metadata)?;
    }
    Frame::End.encode(&mut out)?;
    Ok(out)
}

/// A forward-only view of the stream that reads the frame the grammar expects next.
struct Cursor<'a> {
    rest: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn take(&mut self, expected: u32, rows_len: u64) -> Result<Frame<'a>, IrError> {
        let (frame, rest) = Frame::read_expected(self.rest, expected, rows_len)?;
        self.rest = rest;
        Ok(frame)
    }

    fn header(&mut self) -> Result<ImageHeader, IrError> {
        match self.take(TAG_HEADER, 0)? {
            Frame::Header(header) => Ok(header),
            other => Err(IrError::UnexpectedFrame { tag: other.tag() }),
        }
    }

    fn meta(&mut self) -> Result<MetaEntry, IrError> {
        match self.take(TAG_META, 0)? {
            Frame::Meta(entry) => Ok(entry),
            other => Err(IrError::UnexpectedFrame { tag: other.tag() }),
        }
    }

    fn frame_start(&mut self) -> Result<u32, IrError> {
        match self.take(TAG_FRAME_START, 0)? {
            Frame::FrameStart { delay_ms } => Ok(delay_ms),
            other => Err(IrError::UnexpectedFrame { tag: other.tag() }),
        }
    }

    fn rows(&mut self, len: u64) -> Result<&'a [u8], IrError> {
        match self.take(TAG_ROWS, len)? {
            Frame::Rows(samples) => Ok(samples),
            other => Err(IrError::UnexpectedFrame { tag: other.tag() }),
        }
    }
}

/// A later page's header: the document's counts are the first header's, so these must be zero.
fn later_header(cursor: &mut Cursor<'_>) -> Result<ImageHeader, IrError> {
    let header = cursor.header()?;
    if header.meta_count == 0 && header.page_count == 0 {
        Ok(header)
    } else {
        Err(IrError::NonCanonicalCount)
    }
}

fn read_metadata(
    cursor: &mut Cursor<'_>,
    out: &mut Vec<MetaEntry>,
    count: u32,
) -> Result<(), IrError> {
    for _ in 0..count {
        let entry = cursor.meta()?;
        if out
            .last()
            .is_some_and(|prev| prev.field().code() >= entry.field().code())
        {
            return Err(IrError::MetaOrder);
        }
        push_one(out, entry)?;
    }
    Ok(())
}

fn read_page(cursor: &mut Cursor<'_>, header: &ImageHeader) -> Result<Page, IrError> {
    let geometry = Geometry::new(header.width, header.height, header.layout)?;
    let mut frames = Vec::new();
    for _ in 0..header.frame_count {
        let delay_ms = cursor.frame_start()?;
        let mut samples = Vec::new();
        for len in geometry.bands() {
            let band = cursor.rows(len)?;
            push_bytes(&mut samples, band)?;
        }
        push_one(&mut frames, AnimFrame { delay_ms, samples })?;
    }
    Ok(Page {
        width: header.width,
        height: header.height,
        layout: header.layout,
        color_space: header.color_space,
        loop_count: header.loop_count,
        frames,
    })
}

fn write_page(
    out: &mut Vec<u8>,
    page: &Page,
    counts: (u32, u32),
    metadata: &[MetaEntry],
) -> Result<(), IrError> {
    let geometry = Geometry::new(page.width, page.height, page.layout)?;
    let header = ImageHeader {
        width: page.width,
        height: page.height,
        layout: page.layout,
        color_space: page.color_space,
        frame_count: u32_len(page.frames.len())?,
        loop_count: page.loop_count,
        meta_count: counts.0,
        page_count: counts.1,
    };
    Frame::Header(header).encode(out)?;
    for entry in metadata {
        Frame::Meta(entry.clone()).encode(out)?;
    }
    for frame in &page.frames {
        Frame::FrameStart {
            delay_ms: frame.delay_ms,
        }
        .encode(out)?;
        write_bands(out, geometry, &frame.samples)?;
    }
    Ok(())
}

/// Writes the bands of one frame. Each band's length comes from the geometry, and the bands must
/// use up every sample exactly.
fn write_bands(out: &mut Vec<u8>, geometry: Geometry, samples: &[u8]) -> Result<(), IrError> {
    let mut offset = 0usize;
    for band_len in geometry.bands() {
        let len = usize::try_from(band_len).map_err(|_| IrError::TooLarge)?;
        let end = offset.checked_add(len).ok_or(IrError::TooLarge)?;
        let band = samples.get(offset..end).ok_or(IrError::SamplesLength)?;
        Frame::Rows(band).encode(out)?;
        offset = end;
    }
    if offset == samples.len() {
        Ok(())
    } else {
        Err(IrError::SamplesLength)
    }
}

fn check_metadata_order(metadata: &[MetaEntry]) -> Result<(), IrError> {
    let mut previous: Option<u16> = None;
    for entry in metadata {
        let code = entry.field().code();
        if previous.is_some_and(|last| last >= code) {
            return Err(IrError::MetaOrder);
        }
        previous = Some(code);
    }
    Ok(())
}
