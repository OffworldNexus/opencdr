//! The JPEG output's structure check (dev and test only, never shipped): a marker walker that reads every segment of a
//! baseline JFIF file and an allow-list the output must satisfy (trust gate C12 and C14). It shares no code with the
//! writer: it reads the bytes the file holds, checks each length against the file before it moves, and names the marker
//! it refused.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the walker's offsets are sums of small counts, and each read is bounds-checked against the file's length"
)]

/// One marker of a JPEG file: its code (the byte after `FF`) and the offset of its `FF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marker {
    /// The marker code: `0xD8` SOI, `0xE0` APP0, `0xDB` DQT, `0xC0` SOF0, `0xC4` DHT, `0xDA` SOS, `0xD9` EOI, and so on.
    pub code: u8,
    /// The offset of the `FF` byte that starts the marker.
    pub at: usize,
}

/// The markers a baseline JFIF output may hold (C12): SOI, the JFIF `APP0`, the baseline frame header (SOF0), the quantisation
/// tables (DQT), the Huffman tables (DHT), the scan header (SOS, followed by the entropy-coded data) and EOI.
pub const ALLOWED: [u8; 7] = [0xD8, 0xE0, 0xC0, 0xDB, 0xC4, 0xDA, 0xD9];

/// Walks every marker of `bytes` in order.
///
/// Segments carry a two-byte length that includes itself. The entropy-coded data after an `SOS` runs to the next marker
/// that is neither a stuffed zero (`FF 00`) nor a restart marker (`FF D0` to `FF D7`).
///
/// # Errors
///
/// A message naming the offset where the file stops being a JPEG the walker can follow: a missing SOI, a segment whose
/// length runs past the file or is below two, or a file that never reaches EOI.
pub fn markers(bytes: &[u8]) -> Result<Vec<Marker>, String> {
    if bytes.get(..2) != Some(&[0xFF, 0xD8][..]) {
        return Err("the file does not start with an SOI marker".into());
    }
    let mut found = vec![Marker { code: 0xD8, at: 0 }];
    let mut at = 2_usize;
    loop {
        let code = marker_code(bytes, at)?;
        found.push(Marker { code, at });
        if code == 0xD9 {
            return if at + 2 == bytes.len() {
                Ok(found)
            } else {
                Err(format!("bytes follow the EOI marker at {at}"))
            };
        }
        let length = segment_length(bytes, at + 2)?;
        let body_end = at + 2 + length;
        if body_end > bytes.len() {
            return Err(format!("the segment at {at} runs past the end of the file"));
        }
        at = if code == 0xDA {
            scan_end(bytes, body_end)?
        } else {
            body_end
        };
    }
}

/// The code of the marker at `at`, which must be `FF` followed by a code that is not `00` or `FF` (a fill byte).
fn marker_code(bytes: &[u8], at: usize) -> Result<u8, String> {
    match bytes.get(at..at + 2) {
        Some(&[0xFF, code]) if code != 0x00 && code != 0xFF => Ok(code),
        _ => Err(format!("no marker at offset {at}")),
    }
}

/// The two-byte big-endian length at `at`, which counts itself; below two is malformed.
fn segment_length(bytes: &[u8], at: usize) -> Result<usize, String> {
    match bytes.get(at..at + 2) {
        Some(&[high, low]) => {
            let length = usize::from(u16::from_be_bytes([high, low]));
            if length < 2 {
                Err(format!("the segment at {at} has length {length}"))
            } else {
                Ok(length)
            }
        }
        _ => Err(format!("the segment at {at} has no length")),
    }
}

/// The offset of the marker that ends the entropy-coded data starting at `from`.
fn scan_end(bytes: &[u8], from: usize) -> Result<usize, String> {
    let mut at = from;
    loop {
        let Some(&byte) = bytes.get(at) else {
            return Err("the entropy-coded data runs to the end of the file without EOI".into());
        };
        if byte != 0xFF {
            at += 1;
            continue;
        }
        match bytes.get(at + 1) {
            Some(0x00) | Some(0xD0..=0xD7) => at += 2,
            Some(_) => return Ok(at),
            None => return Err("a marker is cut off at the end of the file".into()),
        }
    }
}

/// Checks a whole output against the allow-list: every marker is one of [`ALLOWED`], in the order the writer writes them
/// (SOI, APP0, SOF0, DQT, DHT, SOS, EOI), and the one `APP0` is the JFIF one. A progressive frame (`SOF2`), a restart
/// interval (`DRI`), an Adobe `APP14`, a comment or any other `APPn` is refused by name.
///
/// # Errors
///
/// A message naming the first marker the allow-list refuses, or the order or count that is wrong.
pub fn check_allow_list(bytes: &[u8]) -> Result<(), String> {
    let found = markers(bytes)?;
    let codes: Vec<u8> = found.iter().map(|marker| marker.code).collect();
    if let Some(bad) = codes.iter().find(|code| !ALLOWED.contains(code)) {
        return Err(format!(
            "marker FF {bad:02X} is outside the allow-list (SOI, APP0 JFIF, SOF0, DQT, DHT, SOS, EOI)"
        ));
    }
    // The writer writes the frame header first, then one DQT and one DHT per table (two of each for colour, one of each for
    // gray), so the shape is the markers with runs of one code collapsed.
    let mut shape = codes;
    shape.dedup();
    if shape != ALLOWED {
        return Err(format!(
            "the markers are in the wrong order or count: {shape:02X?}"
        ));
    }
    let app0 = found
        .iter()
        .find(|marker| marker.code == 0xE0)
        .ok_or("no JFIF APP0 segment")?;
    if bytes.get(app0.at + 4..app0.at + 9) != Some(b"JFIF\0".as_slice()) {
        return Err("the APP0 segment is not JFIF".into());
    }
    Ok(())
}
