//! IMG-1 and WALL-2 (the output carries only what the encoder is allowed to write): the chunk list of every output
//! is checked against the allow-list of ADR-0002 decision 6. Each CRC is verified with an independent bitwise
//! CRC-32, and the chunk order and sequence numbers are checked.

mod common;

use common::walk::{Chunk, png_chunks};
use common::{TestResult, ensure, ir_gen, run};
use opencdr_ir::{AnimFrame, Layout};

/// Every chunk type the encoder may write. Anything else in an output is a defect.
const ALLOWED: [&[u8; 4]; 7] = [
    b"IHDR", b"sRGB", b"acTL", b"fcTL", b"IDAT", b"fdAT", b"IEND",
];

fn chunks_of(out: &[u8]) -> Result<Vec<Chunk>, String> {
    let chunks = png_chunks(out)?;
    ensure(chunks.iter().all(|c| c.crc_ok), "a chunk CRC is wrong")?;
    Ok(chunks)
}

fn types(chunks: &[Chunk]) -> Vec<String> {
    chunks
        .iter()
        .map(|c| String::from_utf8_lossy(&c.ty).into_owned())
        .collect()
}

#[test]
fn img_1_a_still_writes_only_the_allowed_chunks_in_order() -> TestResult {
    // Noise does not compress, so 300 x 300 RGB runs to far more than one 32 KiB IDAT.
    let mut rng = ir_gen::Rng::new(0x1A01);
    let samples = ir_gen::samples(&mut rng, 300, 300, Layout::Rgb8)?;
    let frame = AnimFrame {
        delay_ms: 0,
        samples,
    };
    let stream = ir_gen::stream(&ir_gen::single(Layout::Rgb8, 300, 300, vec![frame], 0))?;
    let out =
        run::run(run::plain(), &stream).map_err(|e| format!("encode status {}", e.status()))?;
    let chunks = chunks_of(&out)?;
    ensure(
        chunks.iter().all(|c| ALLOWED.contains(&&c.ty)),
        format!("a chunk outside the allow-list: {:?}", types(&chunks)),
    )?;
    let names = types(&chunks);
    ensure(
        names.first().map(String::as_str) == Some("IHDR")
            && names.get(1).map(String::as_str) == Some("sRGB")
            && names.last().map(String::as_str) == Some("IEND"),
        format!("the order is wrong: {names:?}"),
    )?;
    let idat: Vec<&Chunk> = chunks.iter().filter(|c| &c.ty == b"IDAT").collect();
    ensure(
        idat.len() >= 2,
        "the data must be cut into several IDAT chunks",
    )?;
    ensure(
        idat.iter().all(|c| c.data.len() <= 32 * 1024),
        "an IDAT chunk is over 32 KiB",
    )
}

#[test]
fn img_1_an_apng_writes_actl_and_fctl_before_each_frame_with_sequence_numbers() -> TestResult {
    let mut rng = ir_gen::Rng::new(0x1A02);
    let mut frames = Vec::new();
    for delay_ms in [10_u32, 20, 30] {
        frames.push(AnimFrame {
            delay_ms,
            samples: ir_gen::samples(&mut rng, 16, 8, Layout::Rgb8)?,
        });
    }
    let stream = ir_gen::stream(&ir_gen::single(Layout::Rgb8, 16, 8, frames, 0))?;
    let out =
        run::run(run::plain(), &stream).map_err(|e| format!("encode status {}", e.status()))?;
    let chunks = chunks_of(&out)?;
    ensure(
        chunks.iter().all(|c| ALLOWED.contains(&&c.ty)),
        "a chunk outside the allow-list in an APNG",
    )?;
    let names = types(&chunks);
    ensure(
        names.starts_with(&[
            "IHDR".into(),
            "sRGB".into(),
            "acTL".into(),
            "fcTL".into(),
            "IDAT".into(),
        ]),
        format!("the APNG head is wrong: {names:?}"),
    )?;
    // Every fcTL and fdAT takes the next sequence number, from 0 with no gap.
    let mut sequence = Vec::new();
    for chunk in &chunks {
        if &chunk.ty == b"fcTL" || &chunk.ty == b"fdAT" {
            let [a, b, c, d, ..] = chunk.data.as_slice() else {
                return Err("a fcTL or fdAT is too short".into());
            };
            sequence.push(u32::from_be_bytes([*a, *b, *c, *d]));
        }
    }
    let expected: Vec<u32> = (0..sequence.len())
        .map(|i| u32::try_from(i).unwrap_or(u32::MAX))
        .collect();
    ensure(
        sequence == expected,
        format!("the sequence numbers are {sequence:?}"),
    )
}
