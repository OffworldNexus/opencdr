//! Hand-written PNG files for the decoder's tests. The `png` crate writes neither an interlaced image nor the ancillary
//! chunks some tests need, so these tests write the bytes themselves: the chunks with their CRC-32, a stored (not
//! compressed) zlib stream, filter-0 scanlines and the Adam7 passes. Every file is valid unless a test says otherwise,
//! and the source pixels it carries are the oracle, never the decoder's output.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the writer builds the test's own files from its own sizes"
)]

/// The PNG signature.
pub const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The seven Adam7 passes as `(x0, y0, dx, dy)`.
pub const ADAM7: [(usize, usize, usize, usize); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

/// The CRC-32 of PNG (ISO 3309, polynomial `0xEDB88320`).
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// One chunk: its length, its type, its body and the CRC over type and body.
#[must_use]
pub fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(u32::MAX).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(body);
    let mut covered = kind.to_vec();
    covered.extend_from_slice(body);
    out.extend_from_slice(&crc32(&covered).to_be_bytes());
    out
}

/// A zlib stream of stored (uncompressed) deflate blocks, with its Adler-32.
#[must_use]
pub fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let mut blocks = data.chunks(65_535).peekable();
    if blocks.peek().is_none() {
        out.extend_from_slice(&[0x01, 0, 0, 0xFF, 0xFF]);
    }
    while let Some(block) = blocks.next() {
        let last = blocks.peek().is_none();
        let len = u16::try_from(block.len()).unwrap_or(u16::MAX);
        out.push(u8::from(last));
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// A zlib stream of deflated data at level 6 (the `miniz_oxide` backend `png` uses), with its header and Adler-32.
/// The fixtures that need a compressed interlaced file (Adam7, which the `png` crate does not write) use it.
#[must_use]
pub fn zlib_deflate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

/// A zlib stream of ONE fixed-Huffman block (BTYPE 01, RFC 1951 3.2.5 and 3.2.6) that emits every byte of `data` as a
/// literal and never a match: the densest symbol stream a byte string can give. Literals 0 to 143 take the 8-bit codes
/// `00110000 + n`, literals 144 to 255 the 9-bit codes `110010000 + (n - 144)`, and the end-of-block symbol the 7-bit
/// `0000000`. Huffman codes go into the bit stream most significant bit first, the block header and the extra bits
/// least significant first. The stream closes with the Adler-32, so every inflater accepts it.
#[must_use]
pub fn zlib_fixed_literals(data: &[u8]) -> Vec<u8> {
    let mut bits = BitWriter::default();
    bits.put(1, 1);
    bits.put(1, 2);
    for &byte in data {
        let (code, len) = if byte < 144 {
            (0x30 + u32::from(byte), 8)
        } else {
            (0x190 + u32::from(byte) - 144, 9)
        };
        bits.code(code, len);
    }
    bits.code(0, 7);
    let mut out = vec![0x78, 0x01];
    out.extend_from_slice(&bits.bytes);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

/// A bit stream written least significant bit first within each byte.
#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    used: u32,
}

impl BitWriter {
    /// One bit.
    fn bit(&mut self, bit: u32) {
        if self.used == 0 {
            self.bytes.push(0);
        }
        if let Some(last) = self.bytes.last_mut() {
            *last |= ((bit & 1) as u8) << self.used;
        }
        self.used = (self.used + 1) % 8;
    }

    /// `count` bits of `value`, least significant first (the block header and the extra bits).
    fn put(&mut self, value: u32, count: u32) {
        for i in 0..count {
            self.bit((value >> i) & 1);
        }
    }

    /// A Huffman code of `len` bits, most significant bit first.
    fn code(&mut self, code: u32, len: u32) {
        for i in (0..len).rev() {
            self.bit((code >> i) & 1);
        }
    }
}

/// The Adler-32 of `data`.
#[must_use]
pub fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u32, 0_u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

/// The scanlines of `rows` packed rows of `row_bytes` each, every one with filter type `0`.
#[must_use]
pub fn scanlines(pixels: &[u8], row_bytes: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for row in pixels.chunks(row_bytes.max(1)) {
        out.push(0);
        out.extend_from_slice(row);
    }
    out
}

/// The Adam7 scanlines of a `width × height` image of `pixel_bytes` bytes per pixel, pass after pass.
#[must_use]
pub fn adam7(pixels: &[u8], width: usize, height: usize, pixel_bytes: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for (x0, y0, dx, dy) in ADAM7 {
        let pass_cols: Vec<usize> = (x0..width).step_by(dx).collect();
        if pass_cols.is_empty() {
            continue;
        }
        for y in (y0..height).step_by(dy) {
            out.push(0);
            for &x in &pass_cols {
                let start = (y * width + x) * pixel_bytes;
                out.extend_from_slice(&pixels[start..start + pixel_bytes]);
            }
        }
    }
    out
}

/// One scanline with its filter type, per PNG 9.2: the filter byte `kind` (0 none, 1 sub, 2 up, 3 average, 4 paeth)
/// and the bytes after the filter. `row` is the raw row, `prior` the raw row above it (zeros for the first row), and
/// `bpp` the bytes per complete pixel (at least one). Every predictor reads raw bytes, as the spec says.
#[must_use]
pub fn filter_row(kind: u8, bpp: usize, row: &[u8], prior: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(row.len() + 1);
    out.push(kind);
    for (i, &x) in row.iter().enumerate() {
        let a = if i >= bpp { row[i - bpp] } else { 0 };
        let b = prior.get(i).copied().unwrap_or(0);
        let c = if i >= bpp {
            prior.get(i - bpp).copied().unwrap_or(0)
        } else {
            0
        };
        let predictor = match kind {
            1 => a,
            2 => b,
            3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
            4 => paeth(a, b, c),
            _ => 0,
        };
        out.push(x.wrapping_sub(predictor));
    }
    out
}

/// The Paeth predictor of PNG 9.4: the neighbour nearest to `a + b - c`, ties going to `a`, then `b`.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let estimate = i16::from(a) + i16::from(b) - i16::from(c);
    let distance = |x: u8| (estimate - i16::from(x)).abs();
    let (pa, pb, pc) = (distance(a), distance(b), distance(c));
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// The filtered scanlines of a picture of rows `row_bytes` long: row `n` takes the filter type `kind_of(n)`. A
/// picture of filter 0 everywhere is the same bytes as `scanlines`.
#[must_use]
pub fn scanlines_filtered(
    pixels: &[u8],
    row_bytes: usize,
    bpp: usize,
    kind_of: impl Fn(usize) -> u8,
) -> Vec<u8> {
    let mut out = Vec::new();
    let zero = vec![0_u8; row_bytes];
    let mut prior: &[u8] = &zero;
    for (index, row) in pixels.chunks(row_bytes.max(1)).enumerate() {
        out.extend_from_slice(&filter_row(kind_of(index), bpp, row, prior));
        prior = row;
    }
    out
}

/// The filtered Adam7 passes of a `width × height` picture, pass after pass. Each pass's rows are filtered against the
/// previous row of the same pass (zeros for the pass's first row), with the filter type `kind_of` of the running row
/// index across the passes.
#[must_use]
pub fn adam7_filtered(
    pixels: &[u8],
    width: usize,
    height: usize,
    pixel_bytes: usize,
    kind_of: impl Fn(usize) -> u8,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut index = 0_usize;
    for (x0, y0, dx, dy) in ADAM7 {
        let pass_cols: Vec<usize> = (x0..width).step_by(dx).collect();
        if pass_cols.is_empty() {
            continue;
        }
        let mut prior = vec![0_u8; pass_cols.len() * pixel_bytes];
        for y in (y0..height).step_by(dy) {
            let mut row = Vec::with_capacity(prior.len());
            for &x in &pass_cols {
                let start = (y * width + x) * pixel_bytes;
                row.extend_from_slice(&pixels[start..start + pixel_bytes]);
            }
            out.extend_from_slice(&filter_row(kind_of(index), pixel_bytes, &row, &prior));
            prior = row;
            index += 1;
        }
    }
    out
}

/// The body of an `IHDR` chunk: width, height, depth, colour type, compression `0`, filter `0`, interlace.
#[must_use]
pub fn ihdr_body(width: u32, height: u32, depth: u8, colour: u8, interlace: u8) -> Vec<u8> {
    let mut body = Vec::with_capacity(13);
    body.extend_from_slice(&width.to_be_bytes());
    body.extend_from_slice(&height.to_be_bytes());
    body.extend_from_slice(&[depth, colour, 0, 0, interlace]);
    body
}

/// A PNG assembled from an `IHDR` body and an `IDAT` body, chunk by chunk, with the CRCs of this module. A test
/// supplies the bodies it means, valid or lying.
#[must_use]
pub fn assemble(ihdr: &[u8], idat: &[u8]) -> Vec<u8> {
    let mut out = SIGNATURE.to_vec();
    out.extend_from_slice(&chunk(b"IHDR", ihdr));
    out.extend_from_slice(&chunk(b"IDAT", idat));
    out.extend_from_slice(&chunk(b"IEND", &[]));
    out
}

/// A complete PNG: the signature, `IHDR`, the given chunks (placed before `IDAT`), one `IDAT` holding the zlib
/// stream of the scanlines, and `IEND`. `pixels` is the raw image, packed row by row, at least 8 bits per sample.
#[must_use]
pub fn build(
    (width, height): (u32, u32),
    (colour, depth): (u8, u8),
    interlaced: bool,
    pixels: &[u8],
    before_idat: &[Vec<u8>],
) -> Vec<u8> {
    let channels = match colour {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        _ => 4,
    };
    let pixel_bytes = channels * usize::from(depth) / 8;
    let (w, h) = (
        usize::try_from(width).unwrap_or(0),
        usize::try_from(height).unwrap_or(0),
    );
    let data = if interlaced {
        adam7(pixels, w, h, pixel_bytes)
    } else {
        scanlines(pixels, w * pixel_bytes)
    };
    let ihdr = ihdr_body(width, height, depth, colour, u8::from(interlaced));
    let mut out = SIGNATURE.to_vec();
    out.extend_from_slice(&chunk(b"IHDR", &ihdr));
    for extra in before_idat {
        out.extend_from_slice(extra);
    }
    out.extend_from_slice(&chunk(b"IDAT", &zlib_stored(&data)));
    out.extend_from_slice(&chunk(b"IEND", &[]));
    out
}

#[cfg(test)]
mod tests;
