//! Runs the PNG decoder on a PNG with the host calls as closures, parses the IR it wrote, and holds the oracle: the
//! expected samples of a page, computed from the source pixels the test wrote, by the formulas of ADR-0002 decision 3
//! (depth, luma, composite). The oracle never reads the decoder's output.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the oracle computes the expected samples of inputs the test wrote itself"
)]

use opencdr_core::report::Report;
use opencdr_guest_png::decode::{DecodeError, Request, decode};
use opencdr_ir::{Document, Layout, parse};

/// The decoder's attempt as the host passes it: the layout, the modes, the background and the caps.
#[derive(Clone, Copy, Debug)]
pub struct Attempt {
    /// The policy's layout.
    pub layout: Layout,
    /// `channels = auto`: the alpha twin when the source declares alpha.
    pub alpha_optional: bool,
    /// `oversize = reject`.
    pub oversize_reject: bool,
    /// `background = reject`.
    pub background_reject: bool,
    /// The background colour, `0xRRGGBB`.
    pub background: u32,
    /// The box width.
    pub max_width: i32,
    /// The box height.
    pub max_height: i32,
    /// The pixel cap.
    pub max_pixels: i64,
    /// The `animation` flag (bit 0): whether the alternative's kind is `animation`.
    pub animation: bool,
    /// The metadata mode (bits 1–2): `0` none, `1` keep, `2` external.
    pub metadata: u8,
    /// The field mask the decoder's sixth argument carries (bit `id − 1` per field).
    pub meta_fields: i32,
    /// The colour-space code (bits 16–31): `1` sRGB, the only one this decoder takes.
    pub colour_space: u16,
}

impl Attempt {
    /// An attempt in `layout` with no caps in the way, sRGB, white background and every mode off.
    #[must_use]
    pub const fn new(layout: Layout) -> Self {
        Self {
            layout,
            alpha_optional: false,
            oversize_reject: false,
            background_reject: false,
            background: 0x00FF_FFFF,
            max_width: 65_535,
            max_height: 65_535,
            max_pixels: (1 << 32) - 1,
            animation: false,
            colour_space: 1,
            metadata: 0,
            meta_fields: 0,
        }
    }

    /// The options word of ADR-0001 decision 3: the verifier flags (animation bit 0, alpha optional bit 4, layout
    /// code bits 8–15), the colour-space code in bits 16–31, the reject bits 32 and 33, and the background in bits
    /// 40–63.
    #[must_use]
    pub fn options(self) -> i64 {
        let mut word = u64::from(self.layout.code()) << 8;
        if self.animation {
            word |= 1;
        }
        word |= u64::from(self.metadata) << 1;
        if self.alpha_optional {
            word |= 1 << 4;
        }
        word |= u64::from(self.colour_space) << 16;
        if self.oversize_reject {
            word |= 1 << 32;
        }
        if self.background_reject {
            word |= 1 << 33;
        }
        word |= u64::from(self.background) << 40;
        i64::from_le_bytes(word.to_le_bytes())
    }
}

/// The `read` import over `bytes`: copies from the offset, a short count at the end, `0` past it.
pub fn reader(bytes: &[u8]) -> impl FnMut(u64, &mut [u8]) -> i64 + '_ {
    move |offset, buf| {
        let Ok(start) = usize::try_from(offset) else {
            return -1;
        };
        let Some(rest) = bytes.get(start..) else {
            return 0;
        };
        let count = rest.len().min(buf.len());
        let (Some(src), Some(dst)) = (rest.get(..count), buf.get_mut(..count)) else {
            return -1;
        };
        dst.copy_from_slice(src);
        i64::try_from(count).unwrap_or(-1)
    }
}

/// Decodes `png` under `attempt`: the report and the parsed IR document.
///
/// # Errors
///
/// The decoder's refusal. A stream the decoder wrote that does not parse is `Internal`, which a test reports.
pub fn run(png: &[u8], attempt: Attempt) -> Result<(Report, Document), DecodeError> {
    let len = i64::try_from(png.len()).unwrap_or(i64::MAX);
    let request = Request::from_args(
        len,
        attempt.max_width,
        attempt.max_height,
        attempt.max_pixels,
        attempt.options(),
        attempt.meta_fields,
    )?;
    let mut stream = Vec::new();
    let report = decode(&request, reader(png), |bytes: &[u8]| {
        stream.extend_from_slice(bytes);
        i64::try_from(bytes.len()).unwrap_or(-1)
    })?;
    let document = parse(&stream).map_err(|_| DecodeError::Internal)?;
    Ok((report, document))
}

/// A source image in the decoder's own terms: its channels, its alpha, its depth, and its pixels as sample values
/// at that depth, interleaved per pixel (colour channels, then alpha when `alpha` is set).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Src {
    /// Colour channels: `1` gray or `3` RGB.
    pub colour: usize,
    /// Whether each pixel carries an alpha sample.
    pub alpha: bool,
    /// Bits per sample: `8` or `16`.
    pub depth: u8,
    /// The samples, row by row.
    pub samples: Vec<u32>,
}

/// The sRGB luma weights of ADR-0002 decision 3 (Q16), restated for the oracle.
const LUMA: [u64; 3] = [13_933, 46_871, 4_732];

fn luma(rgb: [u64; 3]) -> u64 {
    (LUMA[0] * rgb[0] + LUMA[1] * rgb[1] + LUMA[2] * rgb[2] + 32_768) / 65_536
}

fn convert(value: u64, from: u8, to: u8) -> u64 {
    match (from, to) {
        (8, 16) => value * 257,
        (16, 8) => (value * 255 + 32_767) / 65_535,
        _ => value,
    }
}

fn over(value: u64, alpha: u64, background: u64, max: u64) -> u64 {
    (alpha * value + (max - alpha) * background + max / 2) / max
}

/// The expected IR samples of one page of `src` written in `layout`, with `background` composited where the layout
/// has no alpha and the source does. Bytes as the IR stores them: one byte per 8-bit sample, two little-endian per
/// 16-bit one.
#[must_use]
pub fn expected(src: &Src, layout: Layout, background: u32) -> Vec<u8> {
    let (target_colour, target_alpha) = match layout {
        Layout::Rgb8 | Layout::Rgb16 => (3_usize, false),
        Layout::Rgba8 | Layout::Rgba16 => (3, true),
        Layout::Gray8 | Layout::Gray16 => (1, false),
        Layout::GrayAlpha8 | Layout::GrayAlpha16 => (1, true),
    };
    let depth = layout.sample_bits();
    let max = if depth == 16 { 65_535_u64 } else { 255 };
    let bg8 = [
        u64::from((background >> 16) & 0xFF),
        u64::from((background >> 8) & 0xFF),
        u64::from(background & 0xFF),
    ];
    let bg = bg8.map(|v| convert(v, 8, depth));
    let per_pixel = src.colour + usize::from(src.alpha);
    let mut out = Vec::new();
    for pixel in src.samples.chunks(per_pixel) {
        let mut colour: Vec<u64> = pixel
            .iter()
            .take(src.colour)
            .map(|&v| convert(u64::from(v), src.depth, depth))
            .collect();
        let alpha = if src.alpha {
            convert(
                u64::from(pixel.get(src.colour).copied().unwrap_or(0)),
                src.depth,
                depth,
            )
        } else {
            max
        };
        if src.alpha && !target_alpha {
            let bgs = if src.colour == 3 { bg } else { [luma(bg); 3] };
            for (value, background) in colour.iter_mut().zip(bgs) {
                *value = over(*value, alpha, background, max);
            }
        }
        let channels: Vec<u64> = match (src.colour, target_colour) {
            (1, 3) => vec![colour[0]; 3],
            (3, 1) => vec![luma([colour[0], colour[1], colour[2]])],
            _ => colour,
        };
        for &channel in channels.iter().take(target_colour) {
            push(&mut out, channel, depth);
        }
        if target_alpha {
            push(&mut out, alpha, depth);
        }
    }
    out
}

fn push(out: &mut Vec<u8>, value: u64, depth: u8) {
    if depth == 16 {
        out.extend_from_slice(&u16::try_from(value).unwrap_or(u16::MAX).to_le_bytes());
    } else {
        out.push(u8::try_from(value).unwrap_or(u8::MAX));
    }
}

/// The exact area average of `samples` (`in_w × in_h` values, row by row) at `out_w × out_h`, rounded half up, in
/// `u64`: each output sample is the source values under it, weighted by their exact coverage on both axes, divided by
/// the source area. The reference the fitted pages are checked against; it reads the source only.
#[must_use]
pub fn average(samples: &[u32], (in_w, in_h): (u64, u64), (out_w, out_h): (u64, u64)) -> Vec<u8> {
    fn overlap(a0: u64, a1: u64, b0: u64, b1: u64) -> u64 {
        a1.min(b1).saturating_sub(a0.max(b0))
    }
    let total = in_w * in_h;
    let mut out = Vec::new();
    for j in 0..out_h {
        let (row_lo, row_hi) = (j * in_h, (j + 1) * in_h);
        let y_first = row_lo / out_h;
        let y_end = row_hi.div_ceil(out_h).min(in_h);
        for i in 0..out_w {
            let (col_lo, col_hi) = (i * in_w, (i + 1) * in_w);
            let x_first = col_lo / out_w;
            let x_end = col_hi.div_ceil(out_w).min(in_w);
            let mut sum = 0_u64;
            for y in y_first..y_end {
                let ly = overlap(y * out_h, (y + 1) * out_h, row_lo, row_hi);
                for x in x_first..x_end {
                    let lx = overlap(x * out_w, (x + 1) * out_w, col_lo, col_hi);
                    let index = usize::try_from(y * in_w + x).unwrap_or(0);
                    let value = u64::from(samples.get(index).copied().unwrap_or(0));
                    sum += lx * ly * value;
                }
            }
            out.push(u8::try_from((2 * sum + total) / (2 * total)).unwrap_or(u8::MAX));
        }
    }
    out
}

/// The packed bytes of `src` as a PNG stores them, at least 8 bits per sample: big-endian 16-bit samples.
#[must_use]
pub fn png_pixels(src: &Src) -> Vec<u8> {
    let mut out = Vec::new();
    for &value in &src.samples {
        if src.depth == 16 {
            out.extend_from_slice(&u16::try_from(value).unwrap_or(u16::MAX).to_be_bytes());
        } else {
            out.push(u8::try_from(value).unwrap_or(u8::MAX));
        }
    }
    out
}
