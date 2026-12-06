//! Valid IR v1 documents from a seed: the image encoders' test inputs and fuzz inputs. Deterministic, dependency-free
//! apart from `opencdr_ir`, and bounded: every document is accepted by the canonical reader, and the bounds keep one
//! document small.

use opencdr_ir::{AnimFrame, ColorSpace, Document, Layout, MetaEntry, Page};

/// The eight layouts, in wire order.
pub const LAYOUTS: [Layout; 8] = [
    Layout::Rgb8,
    Layout::Rgba8,
    Layout::Gray8,
    Layout::GrayAlpha8,
    Layout::Rgb16,
    Layout::Rgba16,
    Layout::Gray16,
    Layout::GrayAlpha16,
];

/// A xorshift64 generator: deterministic, dependency-free.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    /// A generator for `seed`. The state is never zero.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// The next 64 bits.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    /// A value below `bound` (`0` when `bound` is `0`).
    pub fn below(&mut self, bound: u64) -> u64 {
        self.next_u64().checked_rem(bound).unwrap_or(0)
    }

    /// One byte.
    pub fn byte(&mut self) -> u8 {
        u8::try_from(self.next_u64() & 0xFF).unwrap_or(0)
    }
}

/// The samples of one frame of `width × height` pixels in `layout`, from one of three patterns: noise, a gradient,
/// or flat. The bytes are the IR's (little-endian 16-bit samples).
///
/// # Errors
///
/// A message when the size does not fit the platform's `usize`.
pub fn samples(rng: &mut Rng, width: u32, height: u32, layout: Layout) -> Result<Vec<u8>, String> {
    let pixel = usize::try_from(layout.bytes_per_pixel()).map_err(|e| format!("{e}"))?;
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or("the frame is too large")?;
    let count = usize::try_from(pixels)
        .map_err(|e| format!("{e}"))?
        .checked_mul(pixel)
        .ok_or("the frame is too large")?;
    let pattern = rng.below(3);
    let flat = rng.byte();
    Ok((0..count)
        .map(|index| match pattern {
            0 => rng.byte(),
            1 => u8::try_from(index & 0xFF).unwrap_or(0),
            _ => flat,
        })
        .collect())
}

/// A valid one-page document: a still or an animation, sides from `1` to `max_side`, up to `max_frames` frames, a
/// random layout, and per-frame delays that include values above 65.535 s.
///
/// # Errors
///
/// A message when the generated sizes do not fit the platform.
pub fn document(rng: &mut Rng, max_side: u64, max_frames: u64) -> Result<Document, String> {
    let layout = LAYOUTS
        .get(usize::try_from(rng.below(8)).unwrap_or(0))
        .copied()
        .unwrap_or(Layout::Rgb8);
    let width = u32::try_from(rng.below(max_side).saturating_add(1)).map_err(|e| format!("{e}"))?;
    let height =
        u32::try_from(rng.below(max_side).saturating_add(1)).map_err(|e| format!("{e}"))?;
    let frame_count = rng.below(max_frames).saturating_add(1);
    let loop_count = u32::try_from(rng.below(4)).map_err(|e| format!("{e}"))?;
    let mut frames = Vec::new();
    for _ in 0..frame_count {
        let delay_ms = u32::try_from(rng.below(70_000)).map_err(|e| format!("{e}"))?;
        frames.push(AnimFrame {
            delay_ms,
            samples: samples(rng, width, height, layout)?,
        });
    }
    Ok(single(layout, width, height, frames, loop_count))
}

/// A one-page document of `frames` in `layout`, sRGB, with `loop_count`.
#[must_use]
pub fn single(
    layout: Layout,
    width: u32,
    height: u32,
    frames: Vec<AnimFrame>,
    loop_count: u32,
) -> Document {
    Document {
        metadata: Vec::<MetaEntry>::new(),
        pages: vec![Page {
            width,
            height,
            layout,
            color_space: ColorSpace::Srgb,
            loop_count,
            frames,
        }],
    }
}

/// The canonical IR stream of `document`.
///
/// # Errors
///
/// The reader's refusal, as text, when the document is not writable (the generator never makes one).
pub fn stream(document: &Document) -> Result<Vec<u8>, String> {
    opencdr_ir::serialise(document).map_err(|e| format!("{e:?}"))
}
