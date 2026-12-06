//! TIFF test support (dev and build only, never shipped): the independent reader every TIFF output is read with, and the
//! multi-page valid-IR generator the TIFF tests and the fuzz target share.
//!
//! The reader walks the IFD chain and decodes each page's strips. It shares no code with `opencdr-tiff-writer`: it reads
//! the bytes the file holds and checks every offset and count against the file's length before it reads.
//! Deflate strips are inflated with `miniz_oxide`, the same crate `opencdr-zlib` compresses through, by a separate call.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the reader's arithmetic is over counts it has checked against the file's length, and the generator sizes its own pages"
)]

use std::collections::HashSet;

use opencdr_ir::{AnimFrame, ColorSpace, Document, Layout, Page};

use crate::ir_gen::{self, Rng};
use crate::tiff_oracle::{Case, Expect};

/// One IFD entry of a SHORT (`3`) or LONG (`4`) type, with its values in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The tag.
    pub tag: u16,
    /// The field type: `3` SHORT or `4` LONG.
    pub kind: u16,
    /// The number of values.
    pub count: u32,
    /// The values, widened to `u64`.
    pub values: Vec<u64>,
}

/// One image file directory: its offset in the file and its entries in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ifd {
    /// The offset of the directory in the file.
    pub offset: u64,
    /// The entries, in the order the file lists them.
    pub entries: Vec<Entry>,
}

impl Ifd {
    /// The entry of `tag`, when the directory has one.
    #[must_use]
    pub fn entry(&self, tag: u16) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.tag == tag)
    }

    /// The tags of the directory, in file order.
    #[must_use]
    pub fn tags(&self) -> Vec<u16> {
        self.entries.iter().map(|entry| entry.tag).collect()
    }

    /// The values of `tag`.
    fn values(&self, tag: u16) -> Result<&[u64], String> {
        self.entry(tag)
            .map(|entry| entry.values.as_slice())
            .ok_or_else(|| format!("the directory has no tag {tag}"))
    }

    /// The single value of `tag`.
    fn scalar(&self, tag: u16) -> Result<u64, String> {
        match self.values(tag)? {
            [value] => Ok(*value),
            _ => Err(format!("tag {tag} does not hold one value")),
        }
    }
}

/// Walks the IFD chain of a classic little-endian TIFF from its header.
///
/// # Errors
///
/// A message when the header is not `II` 42, the chain loops, a directory or an entry runs past the file, or an entry is
/// not a SHORT or a LONG.
pub fn walk(bytes: &[u8]) -> Result<Vec<Ifd>, String> {
    if slice(bytes, 0, 4)? != [0x49, 0x49, 0x2A, 0x00].as_slice() {
        return Err("the header is not little-endian classic TIFF".into());
    }
    let mut offset = u64::from(le_u32(slice(bytes, 4, 4)?)?);
    let mut seen = HashSet::new();
    let mut ifds = Vec::new();
    while offset != 0 {
        if !seen.insert(offset) {
            return Err("the IFD chain loops".into());
        }
        let (ifd, next) = read_ifd(bytes, offset)?;
        ifds.push(ifd);
        offset = u64::from(next);
    }
    Ok(ifds)
}

/// One decoded page: its geometry, its bits per sample, and its samples as the file holds them (little-endian), every
/// strip inflated and joined in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Samples per pixel.
    pub channels: u16,
    /// Bits per sample.
    pub bits: u16,
    /// The compression tag: `1` raw, `8` Adobe Deflate.
    pub compression: u16,
    /// The page's samples.
    pub samples: Vec<u8>,
}

/// Decodes every page of a TIFF: walks the chain, then inflates or copies each strip and checks the total.
///
/// # Errors
///
/// A message for any walk error, a missing or inconsistent tag, a strip past the file, an unknown compression, a strip
/// that does not inflate, or a sample total that the page's geometry does not give.
pub fn decode_pages(bytes: &[u8]) -> Result<Vec<Decoded>, String> {
    walk(bytes)?
        .iter()
        .map(|ifd| decode_page(bytes, ifd))
        .collect()
}

/// The strip decoder of one directory.
fn decode_page(bytes: &[u8], ifd: &Ifd) -> Result<Decoded, String> {
    let width = u32::try_from(ifd.scalar(256)?).map_err(|_| "the width is above 32 bits")?;
    let height = u32::try_from(ifd.scalar(257)?).map_err(|_| "the height is above 32 bits")?;
    let channels =
        u16::try_from(ifd.scalar(277)?).map_err(|_| "the channel count is above 16 bits")?;
    let compression =
        u16::try_from(ifd.scalar(259)?).map_err(|_| "the compression is above 16 bits")?;
    let bits_values = ifd.values(258)?;
    let bits = *bits_values.first().ok_or("BitsPerSample is empty")?;
    if bits_values.iter().any(|value| *value != bits) {
        return Err("BitsPerSample differs between samples".into());
    }
    let bits = u16::try_from(bits).map_err(|_| "BitsPerSample is above 16 bits")?;
    let offsets = ifd.values(273)?;
    let counts = ifd.values(279)?;
    if offsets.len() != counts.len() {
        return Err("the strip offsets and counts differ in number".into());
    }
    let mut samples = Vec::new();
    for (offset, count) in offsets.iter().zip(counts) {
        let raw = slice(bytes, *offset, *count)?;
        match compression {
            1 => samples.extend_from_slice(raw),
            8 => samples.extend(inflate(raw)?),
            other => return Err(format!("compression {other} is not read")),
        }
    }
    let expected = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|pixels| pixels.checked_mul(u64::from(channels)))
        .and_then(|samples| samples.checked_mul(u64::from(bits) / 8))
        .ok_or("the page is too large to check")?;
    if samples.len() as u64 != expected {
        return Err(format!(
            "the strips hold {} bytes, the geometry needs {expected}",
            samples.len()
        ));
    }
    Ok(Decoded {
        width,
        height,
        channels,
        bits,
        compression,
        samples,
    })
}

/// Inflates one Deflate strip (a zlib stream).
///
/// # Errors
///
/// A message when the stream does not inflate.
pub fn inflate(raw: &[u8]) -> Result<Vec<u8>, String> {
    miniz_oxide::inflate::decompress_to_vec_zlib(raw)
        .map_err(|error| format!("a strip does not inflate: {error:?}"))
}

/// A valid multi-page document of one random layout, shared by every page as the IR requires: `1..=max_pages` pages,
/// each with sides from `1` to `max_side`, one frame, sRGB.
///
/// # Errors
///
/// A message when the generated sizes do not fit the platform.
pub fn multi_page(rng: &mut Rng, max_side: u64, max_pages: u64) -> Result<Document, String> {
    let layout = ir_gen::LAYOUTS
        .get(usize::try_from(rng.below(8)).unwrap_or(0))
        .copied()
        .unwrap_or(Layout::Rgb8);
    let count = rng.below(max_pages).saturating_add(1);
    let mut pages = Vec::new();
    for _ in 0..count {
        let width =
            u32::try_from(rng.below(max_side).saturating_add(1)).map_err(|e| format!("{e}"))?;
        let height =
            u32::try_from(rng.below(max_side).saturating_add(1)).map_err(|e| format!("{e}"))?;
        let samples = ir_gen::samples(rng, width, height, layout)?;
        pages.push(Page {
            width,
            height,
            layout,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples,
            }],
        });
    }
    Ok(Document {
        metadata: Vec::new(),
        pages,
    })
}

/// The directory at `offset`, and the next pointer after it.
fn read_ifd(bytes: &[u8], offset: u64) -> Result<(Ifd, u32), String> {
    let count = u64::from(le_u16(slice(bytes, offset, 2)?)?);
    let mut entries = Vec::new();
    for index in 0..count {
        let at = offset + 2 + index * 12;
        let tag = le_u16(slice(bytes, at, 2)?)?;
        let kind = le_u16(slice(bytes, at + 2, 2)?)?;
        let entry_count = le_u32(slice(bytes, at + 4, 4)?)?;
        let field = slice(bytes, at + 8, 4)?;
        entries.push(read_entry(bytes, tag, kind, entry_count, field)?);
    }
    let next = le_u32(slice(bytes, offset + 2 + count * 12, 4)?)?;
    Ok((Ifd { offset, entries }, next))
}

/// One entry's values: inline when the data fits the four-byte field, else at the offset the field holds.
fn read_entry(
    bytes: &[u8],
    tag: u16,
    kind: u16,
    count: u32,
    field: &[u8],
) -> Result<Entry, String> {
    let unit: usize = match kind {
        3 => 2,
        4 => 4,
        _ => {
            return Err(format!(
                "tag {tag} has type {kind}, which the reader does not read"
            ));
        }
    };
    let total = u64::from(count) * unit as u64;
    let data = if total <= 4 {
        slice(field, 0, total)?
    } else {
        slice(bytes, u64::from(le_u32(field)?), total)?
    };
    let mut values = Vec::with_capacity(count as usize);
    for chunk in data.chunks_exact(unit) {
        let value = if kind == 3 {
            u64::from(le_u16(chunk)?)
        } else {
            u64::from(le_u32(chunk)?)
        };
        values.push(value);
    }
    Ok(Entry {
        tag,
        kind,
        count,
        values,
    })
}

/// `len` bytes at `start`, or a message when they run past the slice.
fn slice(bytes: &[u8], start: u64, len: u64) -> Result<&[u8], String> {
    let start = usize::try_from(start).map_err(|_| "an offset past the file")?;
    let len = usize::try_from(len).map_err(|_| "a length past the file")?;
    let end = start.checked_add(len).ok_or("a field past the file")?;
    bytes
        .get(start..end)
        .ok_or_else(|| "a field runs past the end of the file".to_string())
}

/// The `read` import over `stream`, as a host serves it: the bytes from `offset`, a short count at the end, `0` past it and
/// `-1` for a request the stream cannot answer.
pub fn serve(stream: &[u8], offset: u64, buf: &mut [u8]) -> i64 {
    let Ok(start) = usize::try_from(offset) else {
        return -1;
    };
    let Some(rest) = stream.get(start..) else {
        return 0;
    };
    let count = rest.len().min(buf.len());
    let (Some(src), Some(dst)) = (rest.get(..count), buf.get_mut(..count)) else {
        return -1;
    };
    dst.copy_from_slice(src);
    i64::try_from(count).unwrap_or(-1)
}

/// The channels of a layout: its bytes per pixel over the bytes of one sample.
fn channels_of(layout: Layout) -> u8 {
    u8::try_from(layout.bytes_per_pixel() * 8 / u64::from(layout.sample_bits())).unwrap_or(0)
}

/// The oracle case of `output`, which must hold the pages of `document`: each page's IR samples, geometry, channels and
/// bits, the expectations the batch oracle checks the file against.
#[must_use]
pub fn oracle_case(output: Vec<u8>, document: &Document) -> Case {
    let pages = document
        .pages
        .iter()
        .map(|page| Expect {
            raw: page
                .frames
                .first()
                .map(|frame| frame.samples.clone())
                .unwrap_or_default(),
            width: page.width,
            height: page.height,
            channels: channels_of(page.layout),
            bits: page.layout.sample_bits(),
        })
        .collect();
    Case {
        tiff: output,
        pages,
    }
}

/// Checks that `output` decodes, with the independent reader, to exactly the pages of `document`: their geometry, their
/// channels and bits, and their samples, every strip inflated.
///
/// # Errors
///
/// A message naming the first difference: the page count, a page's geometry, or its samples.
pub fn assert_reads_back(output: &[u8], document: &Document) -> Result<(), String> {
    let pages = decode_pages(output)?;
    if pages.len() != document.pages.len() {
        return Err(format!(
            "the file holds {} pages, the document {}",
            pages.len(),
            document.pages.len()
        ));
    }
    for (index, (decoded, page)) in pages.iter().zip(&document.pages).enumerate() {
        if decoded.width != page.width
            || decoded.height != page.height
            || decoded.channels != u16::from(channels_of(page.layout))
            || decoded.bits != u16::from(page.layout.sample_bits())
        {
            return Err(format!("page {index} has the wrong geometry"));
        }
        let want = page
            .frames
            .first()
            .ok_or("the document page has no frame")?;
        if decoded.samples != want.samples {
            return Err(format!(
                "page {index}: the strips do not inflate to the IR's samples"
            ));
        }
    }
    Ok(())
}

fn le_u16(raw: &[u8]) -> Result<u16, String> {
    let bytes = <[u8; 2]>::try_from(raw).map_err(|_| "a SHORT is not two bytes")?;
    Ok(u16::from_le_bytes(bytes))
}

fn le_u32(raw: &[u8]) -> Result<u32, String> {
    let bytes = <[u8; 4]>::try_from(raw).map_err(|_| "a LONG is not four bytes")?;
    Ok(u32::from_le_bytes(bytes))
}
