//! Little-endian EXIF blocks for the metadata tests: a TIFF header, IFD0 with optional Exif and GPS sub-IFDs, and the
//! values that do not fit four bytes placed after the directories. The tests build every field they mean, valid or
//! lying, so the reader is exercised on bytes the test wrote and can check.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the builder lays out the test's own block from its own sizes"
)]

/// One directory entry the builder writes: its tag, its TIFF type, its count and its value bytes (little-endian).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The tag.
    pub tag: u16,
    /// The TIFF type: `1` BYTE, `2` ASCII, `3` SHORT, `4` LONG, `5` RATIONAL.
    pub kind: u16,
    /// The count written in the entry.
    pub count: u32,
    /// The value bytes, as they lie in the block (the builder pads and places them).
    pub data: Vec<u8>,
}

/// An ASCII entry: the text and its NUL.
#[must_use]
pub fn ascii(tag: u16, text: &[u8]) -> Field {
    let mut data = text.to_vec();
    data.push(0);
    Field {
        tag,
        kind: 2,
        count: u32::try_from(data.len()).unwrap_or(u32::MAX),
        data,
    }
}

/// A SHORT entry of one value.
#[must_use]
pub fn short(tag: u16, value: u16) -> Field {
    Field {
        tag,
        kind: 3,
        count: 1,
        data: value.to_le_bytes().to_vec(),
    }
}

/// A LONG entry of one value.
#[must_use]
pub fn long(tag: u16, value: u32) -> Field {
    Field {
        tag,
        kind: 4,
        count: 1,
        data: value.to_le_bytes().to_vec(),
    }
}

/// A BYTE entry of one value.
#[must_use]
pub fn byte(tag: u16, value: u8) -> Field {
    Field {
        tag,
        kind: 1,
        count: 1,
        data: vec![value],
    }
}

/// A RATIONAL entry of `pairs`, each a numerator and a denominator.
#[must_use]
pub fn rationals(tag: u16, pairs: &[(u32, u32)]) -> Field {
    let mut data = Vec::with_capacity(pairs.len() * 8);
    for (numerator, denominator) in pairs {
        data.extend_from_slice(&numerator.to_le_bytes());
        data.extend_from_slice(&denominator.to_le_bytes());
    }
    Field {
        tag,
        kind: 5,
        count: u32::try_from(pairs.len()).unwrap_or(u32::MAX),
        data,
    }
}

/// An entry with any type and count and the bytes it names, for the malformed and out-of-range cases.
#[must_use]
pub fn raw(tag: u16, kind: u16, count: u32, data: Vec<u8>) -> Field {
    Field {
        tag,
        kind,
        count,
        data,
    }
}

/// The IFD0 tag of a pointer to the Exif sub-IFD.
const TAG_EXIF_IFD: u16 = 0x8769;
/// The IFD0 tag of a pointer to the GPS sub-IFD.
const TAG_GPS_IFD: u16 = 0x8825;

/// A little-endian TIFF block: `II*\0`, the offset of IFD0 at 8, then IFD0 with `ifd0`, the Exif sub-IFD (`exif`)
/// and the GPS sub-IFD (`gps`) when given, and the values that are longer than four bytes after the directories.
#[must_use]
pub fn tiff(ifd0: Vec<Field>, exif: Option<Vec<Field>>, gps: Option<Vec<Field>>) -> Vec<u8> {
    let mut ifd0 = ifd0;
    let pointers = usize::from(exif.is_some()) + usize::from(gps.is_some());
    let ifd_len = |entries: usize| 2 + 12 * entries + 4;
    let ifd0_len = ifd_len(ifd0.len() + pointers);
    let mut cursor = 8 + ifd0_len;
    let exif_offset = exif.as_ref().map(|_| cursor);
    if let Some(fields) = &exif {
        cursor += ifd_len(fields.len());
    }
    let gps_offset = gps.as_ref().map(|_| cursor);
    if let Some(fields) = &gps {
        cursor += ifd_len(fields.len());
    }
    if let Some(offset) = exif_offset {
        ifd0.push(long(TAG_EXIF_IFD, u32::try_from(offset).unwrap_or(0)));
    }
    if let Some(offset) = gps_offset {
        ifd0.push(long(TAG_GPS_IFD, u32::try_from(offset).unwrap_or(0)));
    }
    let mut out = b"II*\0".to_vec();
    out.extend_from_slice(&8_u32.to_le_bytes());
    let mut data = Vec::new();
    let data_start = cursor;
    write_ifd(&mut out, &mut data, data_start, ifd0);
    if let Some(fields) = exif {
        write_ifd(&mut out, &mut data, data_start, fields);
    }
    if let Some(fields) = gps {
        write_ifd(&mut out, &mut data, data_start, fields);
    }
    out.extend_from_slice(&data);
    out
}

/// Writes one directory: its count, its entries sorted by tag, and a zero next-IFD offset. Values longer than four
/// bytes are appended to `data`, which lies after every directory at `data_start`.
fn write_ifd(out: &mut Vec<u8>, data: &mut Vec<u8>, data_start: usize, mut fields: Vec<Field>) {
    fields.sort_by_key(|field| field.tag);
    out.extend_from_slice(
        &u16::try_from(fields.len())
            .unwrap_or(u16::MAX)
            .to_le_bytes(),
    );
    for field in &fields {
        out.extend_from_slice(&field.tag.to_le_bytes());
        out.extend_from_slice(&field.kind.to_le_bytes());
        out.extend_from_slice(&field.count.to_le_bytes());
        if field.data.len() <= 4 {
            let mut inline = field.data.clone();
            inline.resize(4, 0);
            out.extend_from_slice(&inline);
        } else {
            let offset = data_start + data.len();
            out.extend_from_slice(&u32::try_from(offset).unwrap_or(0).to_le_bytes());
            data.extend_from_slice(&field.data);
            if data.len() % 2 == 1 {
                data.push(0);
            }
        }
    }
    out.extend_from_slice(&[0, 0, 0, 0]);
}

/// An `eXIf` chunk body: the EXIF block with the `Exif\0\0` prefix that an APP1 payload carries.
#[must_use]
pub fn exif_block(tiff: &[u8]) -> Vec<u8> {
    let mut out = b"Exif\0\0".to_vec();
    out.extend_from_slice(tiff);
    out
}
