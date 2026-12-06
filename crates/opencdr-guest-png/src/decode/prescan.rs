//! The pre-scan (design §4.3, ADR-0002 decisions 3 and 4): the chunk list read by position, before any pixel and before
//! any IR. It decides what the file is (its size, depth, alpha, interlacing, animation), which colour carriers decision
//! 3 reads (the chunks before the first `IDAT`), and where the first `eXIf` block lies, so orientation and metadata
//! are settled before the header is written. Chunk bodies are read only where a value is needed; every other chunk is
//! skipped by its length, and the walk ends at `IEND` or at the end of the input.

use super::error::DecodeError;
use super::input::Input;

/// The eight-byte PNG signature.
pub const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// The largest chunk length the PNG format allows: `2³¹ − 1`.
pub const MAX_CHUNK_LEN: u32 = 0x7FFF_FFFF;
/// The most chunks the walk visits. A longer list is malformed, so the walk's own work has a bound that does not
/// depend on the file's size.
pub const MAX_CHUNKS: u32 = 1_048_576;
/// The largest `eXIf` body the decoder reads. A longer block is ignored whole: orientation 1, no metadata.
pub const MAX_EXIF_BYTES: u32 = 65_536;

/// The colour carriers of the pre-scan that decision 3 reads (`cICP` > `iCCP` > `sRGB` > `cHRM`/`gAMA`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Carriers {
    /// The four `cICP` bytes: colour primaries, transfer, matrix and range.
    pub cicp: Option<[u8; 4]>,
    /// An `iCCP` chunk is present. Its profile is never read here: a profile is refused until the colour epic.
    pub icc: bool,
    /// An `sRGB` chunk is present.
    pub srgb: bool,
    /// The `gAMA` value, `gamma × 100 000`.
    pub gamma: Option<u32>,
    /// The `cHRM` values, `white_x, white_y, red_x, red_y, green_x, green_y, blue_x, blue_y` × 100 000.
    pub chrm: Option<[u32; 8]>,
}

/// Where the first `eXIf` block of the file lies: its body's offset in the input and its length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExifSpan {
    /// The offset of the block's first byte.
    pub offset: u64,
    /// The block's length, at most [`MAX_EXIF_BYTES`].
    pub length: u32,
}

/// What the pre-scan learned of the image before any pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scan {
    /// Width in pixels, `1..=2³¹ − 1`.
    pub width: u32,
    /// Height in pixels, `1..=2³¹ − 1`.
    pub height: u32,
    /// The stored bit depth.
    pub bit_depth: u8,
    /// The stored colour type: `0` gray, `2` RGB, `3` palette, `4` gray and alpha, `6` RGBA.
    pub colour_type: u8,
    /// Whether the image is Adam7-interlaced.
    pub interlaced: bool,
    /// Whether a `tRNS` chunk is present (a transparency key or a palette's alpha).
    pub transparency: bool,
    /// Whether an `acTL` chunk is present: an APNG.
    pub animated: bool,
    /// The colour carriers.
    pub carriers: Carriers,
    /// The first `eXIf` block, when one is present and within [`MAX_EXIF_BYTES`].
    pub exif: Option<ExifSpan>,
}

impl Scan {
    /// Whether the stored colour type carries an alpha channel of its own.
    #[must_use]
    pub const fn has_alpha_channel(self) -> bool {
        matches!(self.colour_type, 4 | 6)
    }

    /// Whether the source declares alpha at all: its own alpha channel, or a `tRNS` transparency.
    #[must_use]
    pub const fn declares_alpha(self) -> bool {
        self.has_alpha_channel() || self.transparency
    }
}

/// Walks the chunk list and returns what it says.
///
/// # Errors
///
/// [`DecodeError::Malformed`] for a bad signature, a first chunk that is not `IHDR`, an `IHDR` or a fixed-length chunk
/// of the wrong length or value, a length above `2³¹ − 1`, an end before any `IDAT`, a `cICP` after `IDAT` (a container
/// lie, ADR-0002 decision 3), or more than [`MAX_CHUNKS`] chunks; [`DecodeError::Internal`] for a refused read.
pub fn scan<R: FnMut(u64, &mut [u8]) -> i64>(
    input: &mut Input<'_, R>,
) -> Result<Scan, DecodeError> {
    let mut signature = [0_u8; 8];
    input.fill_exact(0, &mut signature)?;
    if signature != SIGNATURE {
        return Err(DecodeError::Malformed);
    }
    let mut walk = Walk {
        offset: 8,
        header: None,
        flags: Flags::default(),
        seen_idat: false,
    };
    for _ in 0..MAX_CHUNKS {
        let Some((length, kind)) = walk.chunk_head(input)? else {
            return walk.end_of_input();
        };
        if walk.header.is_none() && kind != *b"IHDR" {
            return Err(DecodeError::Malformed);
        }
        match &kind {
            b"IHDR" => walk.ihdr(input, length)?,
            b"IEND" => return walk.finish(),
            b"IDAT" => walk.seen_idat = true,
            b"eXIf" => walk.exif(length),
            // Animation chunks are animation wherever they lie: a `fcTL` or `fdAT` without `acTL` must never decode as a
            // still with its frames silently dropped.
            b"acTL" | b"fcTL" | b"fdAT" => walk.flags.animated = true,
            b"cICP" if walk.seen_idat => return Err(DecodeError::Malformed),
            _ if walk.seen_idat => {}
            b"sRGB" => {
                walk.expect_length(length, 1)?;
                walk.flags.carriers.srgb = true;
            }
            b"gAMA" => {
                walk.expect_length(length, 4)?;
                let value = walk.read_u32s::<1>(input)?[0];
                walk.flags.carriers.gamma = Some(value);
            }
            b"cHRM" => {
                walk.expect_length(length, 32)?;
                walk.flags.carriers.chrm = Some(walk.read_u32s::<8>(input)?);
            }
            b"cICP" => {
                walk.expect_length(length, 4)?;
                let mut bytes = [0_u8; 4];
                input.fill_exact(walk.body(), &mut bytes)?;
                walk.flags.carriers.cicp = Some(bytes);
            }
            b"iCCP" => walk.flags.carriers.icc = true,
            b"tRNS" => walk.flags.transparency = true,
            _ => {}
        }
        walk.skip(length)?;
    }
    Err(DecodeError::Malformed)
}

/// The walk's state: where the next chunk starts, the `IHDR` once read, and what the chunks so far say.
struct Walk {
    offset: u64,
    header: Option<Header>,
    flags: Flags,
    seen_idat: bool,
}

/// The fields of `IHDR` the walk keeps.
#[derive(Debug, Clone, Copy)]
struct Header {
    width: u32,
    height: u32,
    bit_depth: u8,
    colour_type: u8,
    interlaced: bool,
}

/// The flags the walk collects besides the header.
#[derive(Debug, Clone, Copy, Default)]
struct Flags {
    transparency: bool,
    animated: bool,
    carriers: Carriers,
    exif: Option<ExifSpan>,
    exif_seen: bool,
}

impl Walk {
    /// The offset of the current chunk's body.
    const fn body(&self) -> u64 {
        self.offset.saturating_add(8)
    }

    /// Reads a chunk's length and type at the current offset; `None` at the end of the input.
    fn chunk_head<R: FnMut(u64, &mut [u8]) -> i64>(
        &self,
        input: &mut Input<'_, R>,
    ) -> Result<Option<(u32, [u8; 4])>, DecodeError> {
        let mut head = [0_u8; 8];
        if input.fill(self.offset, &mut head)? < head.len() {
            return Ok(None);
        }
        let [l0, l1, l2, l3, k0, k1, k2, k3] = head;
        let length = u32::from_be_bytes([l0, l1, l2, l3]);
        if length > MAX_CHUNK_LEN {
            return Err(DecodeError::Malformed);
        }
        Ok(Some((length, [k0, k1, k2, k3])))
    }

    /// The input ended at a chunk boundary: a file that never reached `IDAT` is malformed, one that did is
    /// accepted (its picture is complete; a cut inside `IEND` is harmless).
    fn end_of_input(self) -> Result<Scan, DecodeError> {
        if self.seen_idat {
            self.finish()
        } else {
            Err(DecodeError::Malformed)
        }
    }

    /// Moves past the current chunk: its body and its four-byte CRC.
    fn skip(&mut self, length: u32) -> Result<(), DecodeError> {
        let total = u64::from(length).saturating_add(12);
        self.offset = self
            .offset
            .checked_add(total)
            .ok_or(DecodeError::Malformed)?;
        Ok(())
    }

    /// Checks a fixed-length chunk's length.
    fn expect_length(&self, length: u32, wanted: u32) -> Result<(), DecodeError> {
        if length == wanted {
            Ok(())
        } else {
            Err(DecodeError::Malformed)
        }
    }

    /// Reads `N` big-endian `u32` values from the current body.
    fn read_u32s<const N: usize>(
        &self,
        input: &mut Input<'_, impl FnMut(u64, &mut [u8]) -> i64>,
    ) -> Result<[u32; N], DecodeError> {
        let mut bytes = [0_u8; 32];
        let window = bytes
            .get_mut(..N.saturating_mul(4))
            .ok_or(DecodeError::Internal)?;
        input.fill_exact(self.body(), window)?;
        let mut values = [0_u32; N];
        let (words, _) = window.as_chunks::<4>();
        for (value, word) in values.iter_mut().zip(words) {
            *value = u32::from_be_bytes(*word);
        }
        Ok(values)
    }

    /// Records the first `eXIf` chunk. A later one is ignored, and so is the first when its body is over the cap.
    fn exif(&mut self, length: u32) {
        if self.flags.exif_seen {
            return;
        }
        self.flags.exif_seen = true;
        if length <= MAX_EXIF_BYTES {
            self.flags.exif = Some(ExifSpan {
                offset: self.body(),
                length,
            });
        }
    }

    /// Reads `IHDR` and checks it is a PNG header the decoder can read.
    fn ihdr<R: FnMut(u64, &mut [u8]) -> i64>(
        &mut self,
        input: &mut Input<'_, R>,
        length: u32,
    ) -> Result<(), DecodeError> {
        if self.header.is_some() || length != 13 {
            return Err(DecodeError::Malformed);
        }
        let mut body = [0_u8; 13];
        input.fill_exact(self.body(), &mut body)?;
        let [
            w0,
            w1,
            w2,
            w3,
            h0,
            h1,
            h2,
            h3,
            bit_depth,
            colour_type,
            compression,
            filter,
            interlace,
        ] = body;
        let width = u32::from_be_bytes([w0, w1, w2, w3]);
        let height = u32::from_be_bytes([h0, h1, h2, h3]);
        if width == 0 || height == 0 || width > MAX_CHUNK_LEN || height > MAX_CHUNK_LEN {
            return Err(DecodeError::Malformed);
        }
        if !valid_depth(colour_type, bit_depth) || compression != 0 || filter != 0 || interlace > 1
        {
            return Err(DecodeError::Malformed);
        }
        self.header = Some(Header {
            width,
            height,
            bit_depth,
            colour_type,
            interlaced: interlace == 1,
        });
        Ok(())
    }

    /// The scan once `IEND` is reached.
    fn finish(self) -> Result<Scan, DecodeError> {
        if !self.seen_idat {
            return Err(DecodeError::Malformed);
        }
        let header = self.header.ok_or(DecodeError::Malformed)?;
        let flags = self.flags;
        Ok(Scan {
            width: header.width,
            height: header.height,
            bit_depth: header.bit_depth,
            colour_type: header.colour_type,
            interlaced: header.interlaced,
            transparency: flags.transparency,
            animated: flags.animated,
            carriers: flags.carriers,
            exif: flags.exif,
        })
    }
}

/// Whether a bit depth is one the PNG format allows for a colour type.
const fn valid_depth(colour_type: u8, bit_depth: u8) -> bool {
    match colour_type {
        0 => matches!(bit_depth, 1 | 2 | 4 | 8 | 16),
        3 => matches!(bit_depth, 1 | 2 | 4 | 8),
        2 | 4 | 6 => matches!(bit_depth, 8 | 16),
        _ => false,
    }
}
