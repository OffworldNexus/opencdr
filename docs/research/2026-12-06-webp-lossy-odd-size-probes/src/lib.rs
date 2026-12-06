//! Probe helpers for the webp-lossy odd-size note (research, not production).
//! Inputs are generated here (solid colour, smooth gradient); nothing comes from a file.
use image_webp::WebPDecoder;
use std::io::Cursor;
use webp_lossy::{Config, Encoder};

#[derive(Clone, Copy, Debug)]
pub enum Pattern {
    /// Solid red (255, 0, 0); alpha 255.
    Red,
    /// Smooth diagonal gradient on all three channels; alpha 255.
    Gradient,
    /// Smooth gradient with alpha ramping from 255 down to 128 across x.
    GradientAlpha,
}

impl Pattern {
    pub const ALL: [Pattern; 3] = [Pattern::Red, Pattern::Gradient, Pattern::GradientAlpha];
    pub fn has_alpha(self) -> bool {
        matches!(self, Pattern::GradientAlpha)
    }
    pub fn name(self) -> &'static str {
        match self {
            Pattern::Red => "red",
            Pattern::Gradient => "gradient",
            Pattern::GradientAlpha => "gradient-alpha",
        }
    }
    /// The source pixel at (x, y) of a w x h picture, as [r, g, b, a].
    pub fn pixel(self, x: usize, y: usize, w: usize) -> [u8; 4] {
        match self {
            Pattern::Red => [255, 0, 0, 255],
            Pattern::Gradient | Pattern::GradientAlpha => {
                // 4 levels per pixel step: gentle enough that 2x2 chroma averaging at tiny sizes stays small
                let t = ((x + y) * 4).min(255);
                let a = if matches!(self, Pattern::GradientAlpha) {
                    255 - (x * 127 / (w - 1).max(1)) as u8
                } else {
                    255
                };
                [t as u8, (255 - t) as u8, (128 + t / 4) as u8, a]
            }
        }
    }
    /// Packed source bytes, 3 per pixel (RGB) or 4 (RGBA).
    pub fn bytes(self, w: usize, h: usize, rgba: bool) -> Vec<u8> {
        let mut v = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let p = self.pixel(x, y, w);
                v.extend_from_slice(if rgba { &p[..] } else { &p[..3] });
            }
        }
        v
    }
}

pub fn encode(
    pattern: Pattern,
    w: usize,
    h: usize,
    rgba: bool,
    quality: f32,
) -> Result<Vec<u8>, String> {
    let data = pattern.bytes(w, h, rgba);
    let enc = Encoder::new(Config::new(quality));
    let r = if rgba {
        enc.encode_rgba(w as u32, h as u32, &data)
    } else {
        enc.encode_rgb(w as u32, h as u32, &data)
    };
    r.map_err(|e| format!("{e:?}"))
}

/// Decodes with image-webp's decoder: (width, height, channels, packed bytes).
pub fn decode(webp: &[u8]) -> Result<(usize, usize, usize, Vec<u8>), String> {
    let mut d = WebPDecoder::new(Cursor::new(webp)).map_err(|e| format!("{e:?}"))?;
    let (w, h) = d.dimensions();
    let n = d.output_buffer_size().ok_or("no buffer size")?;
    let mut buf = vec![0u8; n];
    d.read_image(&mut buf).map_err(|e| format!("{e:?}"))?;
    let ch = n / (w as usize * h as usize);
    Ok((w as usize, h as usize, ch, buf))
}

/// Per-region error of a decoded picture against the source pattern.
#[derive(Debug, Default)]
pub struct EdgeReport {
    pub max_err_interior: u32,
    pub max_err_last_col: u32,
    pub max_err_last_row: u32,
    pub max_err_corner: u32,
}

/// Max absolute difference over the colour channels (r, g, b) of one pixel; alpha is compared separately.
fn diff(a: &[u8], b: &[u8], with_alpha: bool) -> u32 {
    let n = if with_alpha { 4 } else { 3 };
    (0..n)
        .map(|i| (a[i] as i32 - b[i] as i32).unsigned_abs())
        .max()
        .unwrap_or(0)
}

/// Compares every pixel with the source. "Interior" is every pixel that is neither in the last
/// column nor in the last row; the last column, last row and corner are reported on their own.
pub fn edge_report(pattern: Pattern, w: usize, h: usize, ch: usize, got: &[u8]) -> EdgeReport {
    let mut r = EdgeReport::default();
    for y in 0..h {
        for x in 0..w {
            let want = pattern.pixel(x, y, w);
            let g = &got[(y * w + x) * ch..][..ch];
            let e = diff(g, &want, ch == 4);
            let (lc, lr) = (x == w - 1, y == h - 1);
            let slot = match (lc, lr) {
                (true, true) => &mut r.max_err_corner,
                (true, false) => &mut r.max_err_last_col,
                (false, true) => &mut r.max_err_last_row,
                (false, false) => &mut r.max_err_interior,
            };
            *slot = (*slot).max(e);
        }
    }
    r
}
