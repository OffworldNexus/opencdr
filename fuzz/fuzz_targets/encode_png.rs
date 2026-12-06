//! libFuzzer target of the PNG and APNG encoder (ADR-0002 decision 7; design §8, fuzz: "every encoder fed by valid
//! IR in every layout and page shape it accepts").
//!
//! The fuzz bytes seed the valid-IR generator of `opencdr-testkit`; the generated document is encoded, and the output
//! must be a PNG or APNG that the independent reader decodes to the IR's samples. The same generator and reader run in
//! the stable smoke test (`crates/opencdr-guest-png/tests/fuzz_encode_png_smoke.rs`), so a seed that fails here fails
//! there with the same check.

#![no_main]

use libfuzzer_sys::fuzz_target;
use opencdr_guest_png::{encode, EncodeError};
use opencdr_ir::EncoderOptions;
use opencdr_testkit::{ir_gen, oracle};

/// The generator seed of the fuzz input: every byte folds into the state, so every input is one document.
fn seed_of(data: &[u8]) -> u64 {
    data.iter().fold(0x9E37_79B9_7F4A_7C15_u64, |state, byte| {
        state.rotate_left(5) ^ u64::from(*byte)
    })
}

/// Encodes `stream` as the `read` import serves it, and returns the output.
fn encode_stream(stream: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    encode(
        EncoderOptions::new(false, false),
        |offset, buf: &mut [u8]| {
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
        },
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )?;
    Ok(out)
}

fuzz_target!(|data: &[u8]| {
    let mut rng = ir_gen::Rng::new(seed_of(data));
    let max_side = if data.first().is_some_and(|b| b % 8 == 0) {
        300
    } else {
        40
    };
    let document = match ir_gen::document(&mut rng, max_side, 4) {
        Ok(document) => document,
        Err(message) => panic!("the generator made an invalid size: {message}"),
    };
    let stream = match ir_gen::stream(&document) {
        Ok(stream) => stream,
        Err(message) => panic!("the generator made a document the reader refuses: {message}"),
    };
    let out = match encode_stream(&stream) {
        Ok(out) => out,
        Err(error) => panic!(
            "the encoder refused valid IR with status {}",
            error.status()
        ),
    };
    let decoded = match oracle::decode(&out) {
        Ok(decoded) => decoded,
        Err(message) => panic!("the independent reader refused the output: {message}"),
    };
    let Some(page) = document.pages.first() else {
        panic!("the generated document has no page");
    };
    assert_eq!(
        (decoded.width, decoded.height),
        (page.width, page.height),
        "the decoded size differs"
    );
    assert_eq!(
        decoded.frames.len(),
        page.frames.len(),
        "the decoded frame count differs"
    );
    for (frame, expected) in decoded.frames.iter().zip(page.frames.iter()) {
        let want = if page.layout.sample_bits() == 16 {
            oracle::swap_pairs(&expected.samples)
        } else {
            expected.samples.clone()
        };
        assert!(frame.pixels == want, "the decoded pixels differ");
    }
});
