//! Shared test support for the WebP writer's test binaries: the IR-fed encoder over a serialised stream, the smooth test
//! patterns, the PSNR and edge measures of a lossy still, and the batch oracle. The stream serving is the testkit's
//! (`opencdr_testkit::tiff::serve`); the decoder is the testkit's (`opencdr_testkit::webp`). Every expected sample comes
//! from the document the test built.

#![allow(
    dead_code,
    unused_imports,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "the fixtures build their own inputs; every hostile input is checked by the test that sends it"
)]

pub use opencdr_ir::{
    AnimFrame, ColorSpace, Document, EncoderOptions, Layout, MetaEntry, MetaField, MetaValue, Page,
};
pub use opencdr_testkit::ir_gen;
pub use opencdr_testkit::tiff::serve;
pub use opencdr_testkit::webp::{self, Decoded};
pub use opencdr_testkit::webp_oracle::{self, Case};
pub use opencdr_webp_writer::{EncodeError, encode};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The lossy quality the tests use: well inside the range the guards admit (`1..=100`).
pub const QUALITY: i32 = 75;

/// Fails the test with `message` unless `condition` holds.
pub fn ensure(condition: bool, message: impl Into<String>) -> TestResult {
    if condition {
        Ok(())
    } else {
        let text: String = message.into();
        Err(text.into())
    }
}

/// The batch oracle as a test result: the testkit's runner over `cases`.
pub fn oracle_check(name: &str, cases: &[Case]) -> TestResult {
    webp_oracle::check(name, cases).map_err(Into::into)
}

/// Channels per pixel of an 8-bit layout: 3 for RGB8, 4 for RGBA8.
pub fn channels_of(layout: Layout) -> usize {
    match layout {
        Layout::Rgba8 => 4,
        _ => 3,
    }
}

/// A one-page, one-frame sRGB document of `layout` whose samples are `samples`.
pub fn still_doc(layout: Layout, width: u32, height: u32, samples: Vec<u8>) -> Document {
    ir_gen::single(
        layout,
        width,
        height,
        vec![AnimFrame {
            delay_ms: 0,
            samples,
        }],
        0,
    )
}

/// The IR-fed encoder over a serialised stream, with the `read` and `write` imports served as the host serves them.
/// Returns the output, or the encoder's refusal.
pub fn encode_with(
    stream: &[u8],
    quality: i32,
    options: EncoderOptions,
) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    encode(
        quality,
        options,
        |offset, buf: &mut [u8]| serve(stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )?;
    Ok(out)
}

/// Encodes `document` as a lossy (`lossless` false, at `quality`) or lossless still, through its canonical stream.
pub fn encode_document(
    document: &Document,
    quality: i32,
    lossless: bool,
) -> Result<Vec<u8>, String> {
    let stream = ir_gen::stream(document)?;
    encode_with(&stream, quality, EncoderOptions::new(lossless, false))
        .map_err(|error| format!("encode status {}", error.status()))
}

/// The sample count of a single-frame still: its last `Rows` body starts this far before the `End` frame's prefix.
/// The stream of a one-page, one-frame document is `Begin .. Header .. FrameStart, Rows, End`, so the samples are the
/// `samples` bytes before the final eight-byte `End` prefix.
pub fn samples_start(stream: &[u8], samples: usize) -> usize {
    stream.len() - 8 - samples
}

/// A pattern of smooth test pictures: a red field, a diagonal gradient on all channels, and the gradient with alpha ramping
/// down across the picture. The lossy measures are taken on these; noise is for the lossless round trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// Solid red (255, 0, 0), opaque.
    Red,
    /// A diagonal gradient on the three colour channels, opaque.
    Gradient,
    /// The gradient with alpha falling from 255 to 128 across the picture.
    GradientAlpha,
}

impl Pattern {
    /// The three patterns, in order.
    pub const ALL: [Pattern; 3] = [Pattern::Red, Pattern::Gradient, Pattern::GradientAlpha];

    /// Whether the pattern carries alpha.
    pub fn has_alpha(self) -> bool {
        matches!(self, Pattern::GradientAlpha)
    }

    /// The source pixel at (`x`, `y`) of a picture `w` pixels wide, as `[r, g, b, a]`.
    pub fn pixel(self, x: usize, y: usize, w: usize) -> [u8; 4] {
        match self {
            Pattern::Red => [255, 0, 0, 255],
            Pattern::Gradient | Pattern::GradientAlpha => {
                let t = ((x + y) * 4).min(255);
                let a = if matches!(self, Pattern::GradientAlpha) {
                    255 - (x * 127 / w.saturating_sub(1).max(1)) as u8
                } else {
                    255
                };
                [t as u8, (255 - t) as u8, (128 + t / 4) as u8, a]
            }
        }
    }

    /// The packed samples of a `width` x `height` picture: RGB when `alpha` is false, RGBA when true.
    pub fn samples(self, width: usize, height: usize, alpha: bool) -> Vec<u8> {
        let mut out = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let p = self.pixel(x, y, width);
                out.extend_from_slice(if alpha { &p[..] } else { &p[..3] });
            }
        }
        out
    }
}

/// Lossy error of a decoded still against its source, per region. Interior is every pixel that is neither in the last
/// column nor in the last row; the last column, the last row and the corner are reported on their own.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EdgeReport {
    /// The largest per-channel error of the interior.
    pub interior: u32,
    /// The largest per-channel error of the last column (above the corner).
    pub last_col: u32,
    /// The largest per-channel error of the last row (left of the corner).
    pub last_row: u32,
    /// The per-channel error of the bottom-right pixel.
    pub corner: u32,
}

/// The per-region error of `got` against the source `pattern` at the same size.
pub fn edge_report(pattern: Pattern, got: &Decoded) -> EdgeReport {
    let (w, h, ch) = (got.width as usize, got.height as usize, got.channels);
    let mut report = EdgeReport::default();
    for y in 0..h {
        for x in 0..w {
            let want = pattern.pixel(x, y, w);
            let at = (y * w + x) * ch;
            let e = (0..ch)
                .map(|c| {
                    let g = got.samples.get(at + c).copied().unwrap_or(0);
                    (i32::from(g) - i32::from(want[c])).unsigned_abs()
                })
                .max()
                .unwrap_or(0);
            let slot = match (x == w - 1, y == h - 1) {
                (true, true) => &mut report.corner,
                (true, false) => &mut report.last_col,
                (false, true) => &mut report.last_row,
                (false, false) => &mut report.interior,
            };
            *slot = (*slot).max(e);
        }
    }
    report
}

/// The peak signal-to-noise ratio of `got` against the source `pattern`, over every channel, in dB. An exact copy is
/// infinite.
pub fn psnr(pattern: Pattern, got: &Decoded) -> f64 {
    let (w, h, ch) = (got.width as usize, got.height as usize, got.channels);
    let mut squares = 0.0_f64;
    let mut count = 0_usize;
    for y in 0..h {
        for x in 0..w {
            let want = pattern.pixel(x, y, w);
            for (c, &want_c) in want.iter().enumerate().take(ch) {
                let g = got.samples.get((y * w + x) * ch + c).copied().unwrap_or(0);
                let d = f64::from(g) - f64::from(want_c);
                squares += d * d;
                count += 1;
            }
        }
    }
    let mse = squares / count.max(1) as f64;
    if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0_f64 * 255.0 / mse).log10()
    }
}
