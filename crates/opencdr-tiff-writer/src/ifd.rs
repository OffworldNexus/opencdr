//! A page's IFD (TIFF 6.0, section 2): its entries in ascending tag order, the out-of-line values, and the next pointer.
//! [`plan`] works out every offset from the page's sizes before a byte is written. [`write`] then writes the IFD, its
//! out-of-line values and its strip arrays in file order. Every number is written with `to_le_bytes`.

use crate::error::WriteError;
use crate::out::Out;
use crate::spec::{Compression, Shape};
use crate::strips::Strips;

/// The file header: `II`, 42, and the offset of the first IFD, which directly follows it.
pub(crate) const HEADER: [u8; 8] = [0x49, 0x49, 0x2A, 0x00, 0x08, 0x00, 0x00, 0x00];

/// Bytes of the file header, which is also the offset of the first page's IFD.
pub(crate) const HEADER_LEN: u64 = 8;

/// Bytes the ceiling keeps free after every page: room for the next page's fixed IFD part (at most ten entries) and its
/// first out-of-line values. The next page's own check covers the rest of it.
pub(crate) const NEXT_IFD_ALLOWANCE: u64 = 4096;

/// Strip-array entries written per host call.
const ARRAY_CHUNK: u64 = 256;

/// The bytes of one chunk of a strip array: [`ARRAY_CHUNK`] four-byte entries.
const ARRAY_CHUNK_BYTES: usize = 256 * 4;

/// Bytes of an IFD's fixed part for the largest page: the count, ten entries and the next pointer.
const IFD_MAX_BYTES: usize = 2 + 12 * 10 + 4;

const TAG_WIDTH: u16 = 256;
const TAG_HEIGHT: u16 = 257;
const TAG_BITS: u16 = 258;
const TAG_COMPRESSION: u16 = 259;
const TAG_PHOTOMETRIC: u16 = 262;
const TAG_STRIP_OFFSETS: u16 = 273;
const TAG_SAMPLES: u16 = 277;
const TAG_ROWS_PER_STRIP: u16 = 278;
const TAG_STRIP_COUNTS: u16 = 279;
const TAG_EXTRA_SAMPLES: u16 = 338;

/// One IFD value: four bytes stored in the entry, or an offset of an out-of-line value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Value {
    Inline([u8; 4]),
    Offset(u32),
}

/// One IFD entry: tag, type (`3` SHORT, `4` LONG), count and value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    tag: u16,
    kind: u16,
    count: u32,
    value: Value,
}

impl Entry {
    /// The twelve bytes of the entry, little-endian.
    fn bytes(self) -> [u8; 12] {
        let value = match self.value {
            Value::Inline(bytes) => bytes,
            Value::Offset(offset) => offset.to_le_bytes(),
        };
        let [t0, t1] = self.tag.to_le_bytes();
        let [k0, k1] = self.kind.to_le_bytes();
        let [c0, c1, c2, c3] = self.count.to_le_bytes();
        let [v0, v1, v2, v3] = value;
        [t0, t1, k0, k1, c0, c1, c2, c3, v0, v1, v2, v3]
    }
}

/// The offsets and sizes of one page, fixed before any of it is written.
#[derive(Debug, Clone)]
pub(crate) struct Plan {
    /// The entries, in ascending tag order.
    entries: Vec<Entry>,
    /// Bits per sample, for the out-of-line BitsPerSample array.
    bits: u16,
    /// Channels per pixel: the number of BitsPerSample values.
    channels: u16,
    /// Whether BitsPerSample is out of line (more than four bytes).
    bits_out_of_line: bool,
    /// Strips of the page.
    strips: u64,
    /// The file offset of the page's IFD.
    pub(crate) start: u64,
    /// The bytes from `start` to the end of the page's strip data, with the pad byte when one follows.
    pub(crate) total: u64,
    /// Whether the page ends on an odd byte and a page follows, so one zero byte pads it to a word.
    pub(crate) pad: bool,
    /// The file offset of the first strip; the strip arrays are written in order from here.
    data_start: u64,
    /// The next pointer: the offset of the next page's IFD, or zero for the last page.
    next: u32,
}

/// Plans the IFD of a page of `shape`, stored with `compression`, whose strips are `strips`, starting at `start`.
/// `more` says whether another page follows (so the next pointer and the pad are set).
///
/// # Errors
///
/// [`WriteError::TooLarge`] when an offset or count does not fit its 32-bit field or overflows, and
/// [`WriteError::Internal`] when the shape cannot give a strip.
pub(crate) fn plan(
    shape: Shape,
    compression: Compression,
    strips: Strips<'_>,
    start: u64,
    more: bool,
) -> Result<Plan, WriteError> {
    let count = strips.count();
    let entry_count: u64 = if shape.alpha() { 10 } else { 9 };
    let ifd_len = entry_count
        .checked_mul(12)
        .and_then(|bytes| bytes.checked_add(6))
        .ok_or(WriteError::TooLarge)?;
    let bits_len = if shape.channels > 2 {
        u64::from(shape.channels)
            .checked_mul(2)
            .ok_or(WriteError::TooLarge)?
    } else {
        0
    };
    let array_len = if count > 1 {
        count.checked_mul(4).ok_or(WriteError::TooLarge)?
    } else {
        0
    };
    let bits_at = add(start, ifd_len)?;
    let offsets_at = add(bits_at, bits_len)?;
    let counts_at = add(offsets_at, array_len)?;
    let data_start = add(counts_at, array_len)?;
    let data_len = strips.total()?;
    let end = add(data_start, data_len)?;
    let total = end.checked_sub(start).ok_or(WriteError::TooLarge)?;
    let pad = more && total.checked_rem(2) == Some(1);
    let padded = if pad { add(total, 1)? } else { total };
    let next = if more {
        u32::try_from(add(start, padded)?).map_err(|_| WriteError::TooLarge)?
    } else {
        0
    };
    let mut entries = Vec::new();
    entries
        .try_reserve_exact(usize::try_from(entry_count).map_err(|_| WriteError::Internal)?)
        .map_err(|_| WriteError::Internal)?;
    let bits_out_of_line = bits_len > 0;
    entries.push(inline_long(TAG_WIDTH, u64::from(shape.width))?);
    entries.push(inline_long(TAG_HEIGHT, u64::from(shape.height))?);
    entries.push(bits_entry(
        shape.channels,
        shape.bits,
        bits_out_of_line,
        bits_at,
    )?);
    entries.push(inline_short(TAG_COMPRESSION, compression.code()));
    entries.push(inline_short(TAG_PHOTOMETRIC, shape.photometric()));
    entries.push(strip_entry(
        TAG_STRIP_OFFSETS,
        count,
        data_start,
        offsets_at,
        strips,
        false,
    )?);
    entries.push(inline_short(TAG_SAMPLES, shape.channels));
    entries.push(inline_long(TAG_ROWS_PER_STRIP, shape.rows_per_strip()?)?);
    entries.push(strip_entry(
        TAG_STRIP_COUNTS,
        count,
        data_start,
        counts_at,
        strips,
        true,
    )?);
    if shape.alpha() {
        entries.push(inline_short(TAG_EXTRA_SAMPLES, 2));
    }
    Ok(Plan {
        entries,
        bits: shape.bits,
        channels: shape.channels,
        bits_out_of_line,
        strips: count,
        start,
        total: padded,
        pad,
        data_start,
        next,
    })
}

/// Writes the IFD of `plan`, then its out-of-line BitsPerSample and strip arrays. The strip data is the caller's.
///
/// # Errors
///
/// [`WriteError::Internal`] for a refused sink or an allocation that fails; [`WriteError::TooLarge`] for an offset that
/// does not fit 32 bits.
pub(crate) fn write<S>(out: &mut Out<S>, plan: &Plan, strips: Strips<'_>) -> Result<(), WriteError>
where
    S: FnMut(&[u8]) -> Result<(), WriteError>,
{
    let mut head = Vec::new();
    head.try_reserve_exact(IFD_MAX_BYTES)
        .map_err(|_| WriteError::Internal)?;
    let entries = u16::try_from(plan.entries.len()).map_err(|_| WriteError::Internal)?;
    head.extend_from_slice(&entries.to_le_bytes());
    for entry in &plan.entries {
        head.extend_from_slice(&entry.bytes());
    }
    head.extend_from_slice(&plan.next.to_le_bytes());
    out.put(&head)?;
    if plan.bits_out_of_line {
        let mut bits = Vec::new();
        let bytes = usize::from(plan.channels)
            .checked_mul(2)
            .ok_or(WriteError::Internal)?;
        bits.try_reserve_exact(bytes)
            .map_err(|_| WriteError::Internal)?;
        for _ in 0..plan.channels {
            bits.extend_from_slice(&plan.bits.to_le_bytes());
        }
        out.put(&bits)?;
    }
    if plan.strips > 1 {
        write_array(out, strips, plan.data_start, false)?;
        write_array(out, strips, plan.data_start, true)?;
    }
    Ok(())
}

/// Writes the strip-offset array (`counts = false`, each offset from `data_start` on) or the strip-count array, in
/// chunks of [`ARRAY_CHUNK`] entries.
fn write_array<S>(
    out: &mut Out<S>,
    strips: Strips<'_>,
    data_start: u64,
    counts: bool,
) -> Result<(), WriteError>
where
    S: FnMut(&[u8]) -> Result<(), WriteError>,
{
    let total = strips.count();
    let mut chunk = Vec::new();
    chunk
        .try_reserve_exact(ARRAY_CHUNK_BYTES)
        .map_err(|_| WriteError::Internal)?;
    let mut cursor = data_start;
    let mut index = 0_u64;
    while index < total {
        let end = index
            .checked_add(ARRAY_CHUNK)
            .map_or(total, |next| next.min(total));
        chunk.clear();
        for strip in index..end {
            let len = strips.len_at(strip)?;
            let value = if counts { len } else { cursor };
            let word = u32::try_from(value).map_err(|_| WriteError::TooLarge)?;
            chunk.extend_from_slice(&word.to_le_bytes());
            cursor = add(cursor, len)?;
        }
        out.put(&chunk)?;
        index = end;
    }
    Ok(())
}

/// BitsPerSample: inline when it fits four bytes (one or two channels), else out of line at `at`.
fn bits_entry(channels: u16, bits: u16, out_of_line: bool, at: u64) -> Result<Entry, WriteError> {
    if out_of_line {
        return Ok(Entry {
            tag: TAG_BITS,
            kind: 3,
            count: u32::from(channels),
            value: Value::Offset(u32::try_from(at).map_err(|_| WriteError::TooLarge)?),
        });
    }
    let [lo, hi] = bits.to_le_bytes();
    let value = if channels == 1 {
        [lo, hi, 0, 0]
    } else {
        [lo, hi, lo, hi]
    };
    Ok(Entry {
        tag: TAG_BITS,
        kind: 3,
        count: u32::from(channels),
        value: Value::Inline(value),
    })
}

/// A strip array entry: inline for a single strip, else out of line at `at`. `counts` picks the lengths over the
/// offsets; the single value is then the one strip's offset or length.
fn strip_entry(
    tag: u16,
    count: u64,
    data_start: u64,
    at: u64,
    strips: Strips<'_>,
    counts: bool,
) -> Result<Entry, WriteError> {
    let count32 = u32::try_from(count).map_err(|_| WriteError::TooLarge)?;
    if count == 1 {
        let value = if counts {
            strips.len_at(0)?
        } else {
            data_start
        };
        return inline_long(tag, value);
    }
    Ok(Entry {
        tag,
        kind: 4,
        count: count32,
        value: Value::Offset(u32::try_from(at).map_err(|_| WriteError::TooLarge)?),
    })
}

/// A one-value LONG entry, stored inline.
fn inline_long(tag: u16, value: u64) -> Result<Entry, WriteError> {
    let word = u32::try_from(value).map_err(|_| WriteError::TooLarge)?;
    Ok(Entry {
        tag,
        kind: 4,
        count: 1,
        value: Value::Inline(word.to_le_bytes()),
    })
}

/// A one-value SHORT entry, stored inline (its two bytes, then zeros).
fn inline_short(tag: u16, value: u16) -> Entry {
    let [lo, hi] = value.to_le_bytes();
    Entry {
        tag,
        kind: 3,
        count: 1,
        value: Value::Inline([lo, hi, 0, 0]),
    }
}

/// `a + b` for file offsets and sizes, or [`WriteError::TooLarge`] when it overflows.
fn add(a: u64, b: u64) -> Result<u64, WriteError> {
    a.checked_add(b).ok_or(WriteError::TooLarge)
}
