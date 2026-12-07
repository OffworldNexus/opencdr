//! The picture contents of the ladder and their seeded generators. Every generator is a pure function of its arguments,
//! so a row's bytes are the same on every run. The noise and gradient generators are the ones the earlier passes used,
//! so their rows keep their figures.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    reason = "the generators build the ladder's own pictures from its own sizes"
)]

use super::InputLayout;

/// What the picture's samples are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Seeded xorshift bytes: incompressible. The encode reference: the encoder's cost does not depend on how the
    /// input was compressed, and noise is the worst case for the encoder at every size.
    Noise,
    /// One byte value everywhere: the best case for the deflate stream.
    Flat,
    /// A diagonal ramp with long runs of small steps. The decode reference: the decoder's cost is worst on smooth
    /// content in a deflated file.
    Gradient,
    /// Deterministic pseudo-text: a 16-symbol alphabet and repeated 3 to 8 byte phrases, so the stream is full of short
    /// matches.
    Text,
    /// An 8 × 8 pixel checkerboard of two seeded colours.
    Checker,
    /// One-pixel vertical stripes of two seeded colours.
    Stripes,
    /// Uniform bytes from a 16-symbol alphabet: deflated, nearly every symbol is a literal.
    Lit16,
    /// Uniform bytes from a 4-symbol alphabet: deflated, almost every symbol is a literal and the codes are short.
    Lit4,
    /// The noise pixels (uniform random bytes), written as a hand-built fixed-Huffman stream of literals only: the
    /// densest symbol stream of any row. Its pixels are the noise rows' pixels, so its encoder cost is theirs.
    Flit(Filter),
    /// Uniform bytes from a 2-symbol alphabet (the encoder's pixel stress: the match-rich end of the uniform family).
    Alpha2,
    /// Uniform bytes from a 3-symbol alphabet.
    Alpha3,
    /// Uniform bytes from a 6-symbol alphabet.
    Alpha6,
    /// Uniform bytes from an 8-symbol alphabet.
    Alpha8,
    /// A random 3-byte pattern repeated, with one random byte replaced in every 64-byte block.
    Period3,
    /// A random 17-byte pattern repeated, with one random byte replaced in every 64-byte block.
    Period17,
}

/// The PNG row filter of a literal-only row (PNG 9.2): one type on every row, or the five types cycling by row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Type 0: no filter. The bytes are the raw samples.
    None,
    /// Type 1: each byte minus the byte one pixel to its left.
    Sub,
    /// Type 2: each byte minus the byte above it.
    Up,
    /// Type 3: each byte minus the floor of the mean of the left and upper bytes.
    Average,
    /// Type 4: each byte minus the Paeth predictor of the left, upper and upper-left bytes.
    Paeth,
    /// The types 0 to 4 in turn, row by row.
    Mix,
}

impl Filter {
    /// The filter type byte of row `row` (zero-based, counted across the file's scanlines).
    #[must_use]
    pub const fn kind_for_row(self, row: usize) -> u8 {
        match self {
            Self::None => 0,
            Self::Sub => 1,
            Self::Up => 2,
            Self::Average => 3,
            Self::Paeth => 4,
            Self::Mix => (row % 5) as u8,
        }
    }
}

impl Content {
    /// The content's name, as a row prints it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Noise => "noise",
            Self::Flat => "flat",
            Self::Gradient => "gradient",
            Self::Text => "text",
            Self::Checker => "checker",
            Self::Stripes => "stripes",
            Self::Lit16 => "lit16",
            Self::Lit4 => "lit4",
            Self::Flit(Filter::None) => "flit",
            Self::Flit(Filter::Sub) => "flit-sub",
            Self::Flit(Filter::Up) => "flit-up",
            Self::Flit(Filter::Average) => "flit-avg",
            Self::Flit(Filter::Paeth) => "flit-paeth",
            Self::Flit(Filter::Mix) => "flit-mix",
            Self::Alpha2 => "alpha2",
            Self::Alpha3 => "alpha3",
            Self::Alpha6 => "alpha6",
            Self::Alpha8 => "alpha8",
            Self::Period3 => "period3",
            Self::Period17 => "period17",
        }
    }
}

/// The noise seed of a picture of `width × height`.
const NOISE_SEED: u64 = 0x9E37_79B9_7F4A_7C15;
/// The seed of the text generator (phrases and symbols).
const TEXT_SEED: u64 = 0x5DEE_CE66_D1CE_4E5B;
/// The seed of the two colours of the checkerboard and the stripes.
const PATTERN_SEED: u64 = 0xC0FF_EE00_DEAD_BEEF;
/// The seed of the uniform-symbol generators (`lit16`, `lit4`).
const LIT_SEED: u64 = 0x1B87_3593_85EB_CA6B;
/// The seed of the periodic patterns.
const PERIOD_SEED: u64 = 0x27D4_EB2F_1656_67C5;
/// The sixteen symbols of the text: lower-case letters, space, comma, full stop and line feed.
const ALPHABET: [u8; 16] = *b"etaoinshrdlu ,.\n";

/// One xorshift64 step: the next state, which is also the next output.
fn xorshift(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

/// The packed bytes of `layout`'s `width × height` picture for `content`: the file's row bytes, in the file's order
/// (sixteen-bit samples big-endian).
#[must_use]
pub fn pixels(content: Content, width: u32, height: u32, layout: InputLayout) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let len = h * layout.row_bytes(w);
    let pixel_bytes = layout.pixel_bytes();
    let noise_seed = NOISE_SEED ^ ((u64::from(width) << 32) | u64::from(height));
    match content {
        Content::Noise | Content::Flit(_) => noise(len, noise_seed),
        Content::Lit16 => symbols(len, 16, LIT_SEED),
        Content::Lit4 => symbols(len, 4, LIT_SEED),
        Content::Alpha2 => symbols(len, 2, LIT_SEED),
        Content::Alpha3 => symbols(len, 3, LIT_SEED),
        Content::Alpha6 => symbols(len, 6, LIT_SEED),
        Content::Alpha8 => symbols(len, 8, LIT_SEED),
        Content::Period3 => periodic(len, 3, PERIOD_SEED),
        Content::Period17 => periodic(len, 17, PERIOD_SEED),
        Content::Flat => vec![0x5A; len],
        Content::Gradient if layout.sub_byte() => packed_ramp(width, height, layout),
        Content::Gradient => gradient(width, height, layout),
        Content::Text => text(len, TEXT_SEED),
        Content::Checker => {
            two_colours(width, height, pixel_bytes, |x, y| (x / 8 + y / 8) % 2 == 0)
        }
        Content::Stripes => two_colours(width, height, pixel_bytes, |x, _| x % 2 == 0),
    }
}

/// `len` bytes of xorshift64 output from `seed`: incompressible, and the same on every run.
fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed;
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        out.extend_from_slice(&xorshift(&mut state).to_le_bytes());
    }
    out.truncate(len);
    out
}

/// A diagonal ramp, offset per channel, in the file's byte order. The value steps by one per pixel along a row and by
/// three per row, so every run is long and its steps are small (the sixteen-bit samples step by 257).
fn gradient(width: u32, height: u32, layout: InputLayout) -> Vec<u8> {
    let wide = layout.wide();
    let mut out = Vec::new();
    for y in 0..height {
        for x in 0..width {
            for channel in 0..layout.channels() {
                let value = x + y * 3 + channel as u32 * 37;
                if wide {
                    out.extend_from_slice(&((value * 257) as u16).to_be_bytes());
                } else {
                    out.push(value as u8);
                }
            }
        }
    }
    out
}

/// A sub-byte grey ramp, packed most significant bit first: the level rises from zero to the top level along
/// `x + 3y`, so each level is a long run.
fn packed_ramp(width: u32, height: u32, layout: InputLayout) -> Vec<u8> {
    let (w, h, bits) = (width as usize, height as usize, layout.bits());
    let levels = 1_usize << bits;
    let span = w + 3 * h;
    let row = layout.row_bytes(w);
    let mut out = Vec::with_capacity(h * row);
    for y in 0..h {
        let mut packed = vec![0_u8; row];
        for x in 0..w {
            let level = ((x + 3 * y) * levels / span).min(levels - 1);
            let at = x * bits;
            let shift = 8 - bits - at % 8;
            if let Some(byte) = packed.get_mut(at / 8) {
                *byte |= (level << shift) as u8;
            }
        }
        out.extend_from_slice(&packed);
    }
    out
}

/// A random `period`-byte pattern repeated over `len` bytes, with one byte of every 64-byte block replaced by a random
/// byte at a random offset within the block.
fn periodic(len: usize, period: usize, seed: u64) -> Vec<u8> {
    let mut state = seed;
    let pattern: Vec<u8> = (0..period).map(|_| xorshift(&mut state) as u8).collect();
    let mut out: Vec<u8> = (0..len).map(|i| pattern[i % period]).collect();
    for block in 0..len / 64 {
        let at = block * 64 + (xorshift(&mut state) % 64) as usize;
        if let Some(byte) = out.get_mut(at) {
            *byte = xorshift(&mut state) as u8;
        }
    }
    out
}

/// Uniform bytes, each one of `symbols` evenly spaced byte values (`0, 16, …` for sixteen symbols): every symbol is
/// equally likely, so a deflate stream finds almost no match of three bytes or more.
fn symbols(len: usize, symbols: u64, seed: u64) -> Vec<u8> {
    let mut state = seed;
    let step = 256 / symbols;
    (0..len)
        .map(|_| ((xorshift(&mut state) % symbols) * step) as u8)
        .collect()
}

/// Deterministic pseudo-text: each step either writes one symbol of the alphabet (one step in eight) or a phrase of
/// three to eight symbols drawn from a table of sixty-four phrases built from the same seed.
fn text(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed;
    let mut phrases: Vec<Vec<u8>> = Vec::new();
    for _ in 0..64 {
        let count = 3 + (xorshift(&mut state) % 6) as usize;
        let phrase = (0..count)
            .map(|_| ALPHABET[(xorshift(&mut state) % 16) as usize])
            .collect();
        phrases.push(phrase);
    }
    let mut out = Vec::with_capacity(len + 8);
    while out.len() < len {
        let draw = xorshift(&mut state);
        if draw.is_multiple_of(8) {
            out.push(ALPHABET[((draw >> 8) % 16) as usize]);
        } else {
            out.extend_from_slice(&phrases[((draw >> 16) % 64) as usize]);
        }
    }
    out.truncate(len);
    out
}

/// A picture of two colours, each a seeded run of `pixel_bytes` bytes: the first where `is_first` holds, else the
/// second.
fn two_colours(
    width: u32,
    height: u32,
    pixel_bytes: usize,
    is_first: impl Fn(u32, u32) -> bool,
) -> Vec<u8> {
    let mut state = PATTERN_SEED;
    let first: Vec<u8> = (0..pixel_bytes)
        .map(|_| xorshift(&mut state) as u8)
        .collect();
    let second: Vec<u8> = (0..pixel_bytes)
        .map(|_| xorshift(&mut state) as u8)
        .collect();
    let mut out = Vec::new();
    for y in 0..height {
        for x in 0..width {
            out.extend_from_slice(if is_first(x, y) { &first } else { &second });
        }
    }
    out
}
