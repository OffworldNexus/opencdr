//! libFuzzer target of the WebP encoder (#30, slice 1; design §8, fuzz: "every encoder fed by valid IR in every layout and
//! page shape it accepts").
//!
//! The fuzz bytes seed one still of RGB8 or RGBA8 at a random size, encoded lossless or lossy at a quality from 1 to 100.
//! The encoder must accept every such still with status 0, and the output must decode, with the independent reader, at the
//! still's size; a lossless output must decode to the IR's colour and alpha.

#![no_main]

use libfuzzer_sys::fuzz_target;
use opencdr_ir::{AnimFrame, EncoderOptions, Layout};
use opencdr_testkit::{ir_gen, tiff, webp};
use opencdr_webp_writer::{EncodeError, encode};

/// The generator seed of the fuzz input: every byte folds into the state, so every input is one still.
fn seed_of(data: &[u8]) -> u64 {
    data.iter().fold(0x9E37_79B9_7F4A_7C15_u64, |state, byte| {
        state.rotate_left(5) ^ u64::from(*byte)
    })
}

/// Encodes `stream` as the `read` import serves it, and returns the output.
fn encode_stream(
    quality: i32,
    options: EncoderOptions,
    stream: &[u8],
) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    encode(
        quality,
        options,
        |offset, buf: &mut [u8]| tiff::serve(stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )?;
    Ok(out)
}

/// Whether the decoded still holds the IR's colour, and its alpha where both carry alpha. Every index is checked with `get`,
/// so a short decode is a mismatch and never a panic in the harness.
fn pixels_match(
    layout: Layout,
    width: u32,
    height: u32,
    samples: &[u8],
    decoded: &webp::Decoded,
) -> bool {
    let src = if layout == Layout::Rgba8 { 4 } else { 3 };
    let dst = decoded.channels;
    let count = usize::try_from(u64::from(width) * u64::from(height)).unwrap_or(0);
    (0..count).all(|p| {
        (0..3).all(|c| samples.get(p * src + c) == decoded.samples.get(p * dst + c))
            && (src != 4 || dst != 4 || samples.get(p * 4 + 3) == decoded.samples.get(p * 4 + 3))
            && (src != 4 || dst != 3 || samples.get(p * 4 + 3) == Some(&255))
    })
}

fuzz_target!(|data: &[u8]| {
    let mut rng = ir_gen::Rng::new(seed_of(data));
    let layout = if rng.below(2) == 0 {
        Layout::Rgb8
    } else {
        Layout::Rgba8
    };
    let lossless = rng.below(2) == 0;
    let max_side = if data.first().is_some_and(|b| b % 8 == 0) {
        300
    } else {
        40
    };
    let width = u32::try_from(rng.below(max_side) + 1).unwrap_or(1);
    let height = u32::try_from(rng.below(max_side) + 1).unwrap_or(1);
    let quality = i32::try_from(rng.below(100) + 1).unwrap_or(1);
    let samples = match ir_gen::samples(&mut rng, width, height, layout) {
        Ok(samples) => samples,
        Err(message) => panic!("the generator made an invalid still: {message}"),
    };
    let document = ir_gen::single(
        layout,
        width,
        height,
        vec![AnimFrame {
            delay_ms: 0,
            samples: samples.clone(),
        }],
        0,
    );
    let stream = match ir_gen::stream(&document) {
        Ok(stream) => stream,
        Err(message) => panic!("the generator made a document the reader refuses: {message}"),
    };
    let out = match encode_stream(quality, EncoderOptions::new(lossless, false), &stream) {
        Ok(out) => out,
        Err(error) => panic!(
            "the encoder refused valid IR with status {}",
            error.status()
        ),
    };
    let decoded = match webp::decode(&out) {
        Ok(decoded) => decoded,
        Err(message) => panic!("the output does not decode: {message}"),
    };
    if (decoded.width, decoded.height) != (width, height) {
        panic!(
            "the output decodes at {}x{}, the still is {width}x{height}",
            decoded.width, decoded.height
        );
    }
    if lossless && !pixels_match(layout, width, height, &samples, &decoded) {
        panic!("a lossless output does not decode to the IR's pixels");
    }
});
