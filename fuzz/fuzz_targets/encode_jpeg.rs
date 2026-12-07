//! libFuzzer target of the JPEG encoder (ADR-0002 decision 7; design §8, fuzz: "every encoder fed by valid IR in every layout
//! and page shape it accepts").
//!
//! The fuzz bytes seed the valid-IR generator of `opencdr-testkit`: a gray or RGB page of a random size and a random quality
//! (`1..=100`). The document is encoded, and the output must hold only the baseline markers of the allow-list (C12). The
//! same generator and the same checks run in the stable smoke test (`crates/opencdr-jpeg-writer/tests/wall_1_fuzz_smoke.rs`),
//! so a seed that fails here fails there with the same check.

#![no_main]

use libfuzzer_sys::fuzz_target;
use opencdr_ir::{AnimFrame, EncoderOptions, Layout};
use opencdr_jpeg_writer::encode;
use opencdr_testkit::{ir_gen, jpeg};

/// The generator seed of the fuzz input: every byte folds into the state, so every input is one document.
fn seed_of(data: &[u8]) -> u64 {
    data.iter().fold(0x9E37_79B9_7F4A_7C15_u64, |state, byte| {
        state.rotate_left(5) ^ u64::from(*byte)
    })
}

/// Serves `stream` through the `read` import: the bytes at `offset`, as many as `buf` takes.
fn serve(stream: &[u8], offset: u64, buf: &mut [u8]) -> i64 {
    let Ok(start) = usize::try_from(offset) else {
        return -1;
    };
    let Some(rest) = stream.get(start..) else {
        return 0;
    };
    let count = rest.len().min(buf.len());
    let (Some(src), Some(dst)) = (rest.get(..count), buf.get_mut(..count)) else {
        return -1;
    };
    dst.copy_from_slice(src);
    i64::try_from(count).unwrap_or(-1)
}

fuzz_target!(|data: &[u8]| {
    let mut rng = ir_gen::Rng::new(seed_of(data));
    let layout = if data.first().is_some_and(|b| b % 2 == 0) {
        Layout::Gray8
    } else {
        Layout::Rgb8
    };
    let max_side = if data.get(1).is_some_and(|b| b % 8 == 0) {
        300
    } else {
        48
    };
    let (Ok(width), Ok(height)) = (
        u32::try_from(1 + rng.below(max_side)),
        u32::try_from(1 + rng.below(max_side)),
    ) else {
        return;
    };
    let Ok(quality) = i32::try_from(1 + rng.below(100)) else {
        return;
    };
    let samples = match ir_gen::samples(&mut rng, width, height, layout) {
        Ok(samples) => samples,
        Err(message) => panic!("the generator made an invalid page: {message}"),
    };
    let document = ir_gen::single(
        layout,
        width,
        height,
        vec![AnimFrame {
            delay_ms: 0,
            samples,
        }],
        0,
    );
    let stream = match ir_gen::stream(&document) {
        Ok(stream) => stream,
        Err(message) => panic!("the generator made a document the reader refuses: {message}"),
    };
    let mut out = Vec::new();
    if let Err(error) = encode(
        EncoderOptions::new(false, false),
        quality,
        |offset, buf: &mut [u8]| serve(&stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    ) {
        panic!(
            "the encoder refused valid IR with status {}",
            error.status()
        );
    }
    if let Err(message) = jpeg::check_allow_list(&out) {
        panic!("{message}");
    }
});
