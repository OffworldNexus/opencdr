//! libFuzzer target of the TIFF encoder (ADR-0002 decision 7; design §8, fuzz: "every encoder fed by valid IR in every
//! layout and page shape it accepts").
//!
//! The fuzz bytes seed the multi-page generator of `opencdr-testkit`. The document is encoded, and the output must walk
//! and inflate, page by page, to the IR's samples. The same generator and check run in the stable smoke test
//! (`crates/opencdr-tiff-writer/tests/wall_1_fuzz_smoke.rs`), so a seed that fails here fails there with the same check.

#![no_main]

use libfuzzer_sys::fuzz_target;
use opencdr_ir::EncoderOptions;
use opencdr_testkit::{ir_gen, tiff};
use opencdr_tiff_writer::{encode, WriterLimits};

/// The generator seed of the fuzz input: every byte folds into the state, so every input is one document.
fn seed_of(data: &[u8]) -> u64 {
    data.iter().fold(0x9E37_79B9_7F4A_7C15_u64, |state, byte| {
        state.rotate_left(5) ^ u64::from(*byte)
    })
}

/// Encodes `stream` as the `read` import serves it under the writer's default limits, and returns the output.
fn encode_stream(stream: &[u8]) -> Result<Vec<u8>, opencdr_tiff_writer::EncodeError> {
    let mut out = Vec::new();
    encode(
        EncoderOptions::new(false, false),
        WriterLimits::default(),
        |offset, buf: &mut [u8]| tiff::serve(stream, offset, buf),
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
    let document = match tiff::multi_page(&mut rng, max_side, 4) {
        Ok(document) => document,
        Err(message) => panic!("the generator made an invalid document: {message}"),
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
    if let Err(message) = tiff::assert_reads_back(&out, &document) {
        panic!("{message}");
    }
});
