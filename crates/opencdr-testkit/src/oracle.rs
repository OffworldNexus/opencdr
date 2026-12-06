//! The independent reader: the `png` crate decodes every image output. `Transformations::IDENTITY` keeps the stored
//! samples as they are (no expansion, no 16-to-8 reduction), so a decoded sample can be compared with the IR's
//! sample exactly.

use png::{ColorType, Decoder, Transformations};

/// One decoded frame: its pixels in PNG's byte order, and its delay as the `fcTL` fraction (`0/0` for a still).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Delay numerator, in seconds over the denominator.
    pub delay_num: u16,
    /// Delay denominator (`0` for a still).
    pub delay_den: u16,
    /// The frame's pixels, `width × height × bytes per pixel` bytes.
    pub pixels: Vec<u8>,
}

/// A decoded PNG or APNG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The stored colour type.
    pub colour_type: ColorType,
    /// The stored bit depth, 8 or 16.
    pub bit_depth: png::BitDepth,
    /// `(frames, plays)` from `acTL`, or `None` for a still.
    pub animation: Option<(u32, u32)>,
    /// The frames in order: one for a still.
    pub frames: Vec<Frame>,
}

/// Decodes `bytes` as a PNG or an APNG.
///
/// # Errors
///
/// The decoder's refusal as text: any output the decoder rejects is a failed test.
pub fn decode(bytes: &[u8]) -> Result<Decoded, String> {
    let mut decoder = Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(Transformations::IDENTITY);
    let mut reader = decoder.read_info().map_err(|e| format!("{e}"))?;
    let (width, height, colour_type, bit_depth, animation) = {
        let info = reader.info();
        (
            info.width,
            info.height,
            info.color_type,
            info.bit_depth,
            info.animation_control()
                .map(|control| (control.num_frames, control.num_plays)),
        )
    };
    let total = animation.map_or(1, |(frames, _)| frames);
    let mut frames = Vec::new();
    for _ in 0..total {
        let size = reader
            .output_buffer_size()
            .ok_or("the decoder reports no output size")?;
        let mut pixels = vec![0_u8; size];
        let output = reader.next_frame(&mut pixels).map_err(|e| format!("{e}"))?;
        pixels.truncate(output.buffer_size());
        let (delay_num, delay_den) = reader
            .info()
            .frame_control()
            .map_or((0, 0), |control| (control.delay_num, control.delay_den));
        frames.push(Frame {
            delay_num,
            delay_den,
            pixels,
        });
    }
    Ok(Decoded {
        width,
        height,
        colour_type,
        bit_depth,
        animation,
        frames,
    })
}

/// Swaps every pair of bytes: the conversion between PNG's big-endian 16-bit samples and the IR's little-endian
/// ones. An odd tail byte is kept.
#[must_use]
pub fn swap_pairs(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for pair in bytes.chunks(2) {
        if let [low, high] = *pair {
            out.push(high);
            out.push(low);
        } else {
            out.extend_from_slice(pair);
        }
    }
    out
}
