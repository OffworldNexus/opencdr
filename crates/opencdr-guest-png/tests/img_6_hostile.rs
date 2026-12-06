//! IMG-6 (broken input fails cleanly): every truncation of a small PNG, lying headers, a bad CRC, an impossible chunk
//! length, a broken zlib stream, empty and one-byte input and garbage each end as a typed status, never a panic and
//! never partial output. Every test runs the real decoder on the real bytes.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "the fixtures are the test's own bytes"
)]

mod common;

use common::decode::{self, Attempt};
use common::pngs;
use common::{TestResult, ensure};
use opencdr_guest_png::decode::DecodeError;
use opencdr_ir::Layout;

/// A deterministic 8 × 8 RGBA image, as bytes.
fn pattern() -> Vec<u8> {
    (0..8 * 8 * 4)
        .map(|i| u8::try_from((i * 7) % 251).unwrap_or(0))
        .collect()
}

/// A valid 8 × 8 RGBA PNG, interlaced or not.
fn small_png(interlaced: bool) -> Vec<u8> {
    pngs::build((8, 8), (6, 8), interlaced, &pattern(), &[])
}

/// Decodes `png` as RGBA and returns the refusal, or a failure when the decoder accepted it.
fn refusal(png: &[u8]) -> Result<DecodeError, String> {
    match decode::run(png, Attempt::new(Layout::Rgba8)) {
        Ok(_) => Err("the decoder accepted a file that must be refused".to_owned()),
        Err(error) => Ok(error),
    }
}

/// A well-formed IDAT body for the 8 × 8 RGBA pattern.
fn idat() -> Vec<u8> {
    pngs::zlib_stored(&pngs::scanlines(&pattern(), 8 * 4))
}

#[test]
fn img_6_every_truncation_of_a_png_ends_typed_and_never_panics() -> TestResult {
    for interlaced in [false, true] {
        let png = small_png(interlaced);
        // The last twelve bytes are the `IEND` chunk, which the picture does not need: only a cut inside it may decode.
        let iend_start = png.len() - 12;
        for cut in 0..png.len() {
            let prefix = png.get(..cut).unwrap_or(&[]);
            match decode::run(prefix, Attempt::new(Layout::Rgba8)) {
                Ok((_report, document)) => {
                    ensure(
                        cut >= iend_start,
                        format!("a cut at {cut} inside the picture decodes"),
                    )?;
                    let page = document
                        .pages
                        .first()
                        .ok_or("an accepted cut has no page")?;
                    ensure(
                        (page.width, page.height) == (8, 8),
                        format!("a cut at {cut} decodes to a partial picture"),
                    )?;
                }
                Err(error) => ensure(
                    error == DecodeError::Malformed,
                    format!(
                        "a cut at {cut} of {} is {error:?}, not malformed-input",
                        png.len()
                    ),
                )?,
            }
        }
    }
    Ok(())
}

#[test]
fn img_6_lying_headers_are_malformed() -> TestResult {
    let lies: [(&str, Vec<u8>); 5] = [
        ("width of 2^31", pngs::ihdr_body(0x8000_0000, 8, 8, 6, 0)),
        ("width of zero", pngs::ihdr_body(0, 8, 8, 6, 0)),
        ("height of zero", pngs::ihdr_body(8, 0, 8, 6, 0)),
        ("an interlace code of two", pngs::ihdr_body(8, 8, 8, 6, 2)),
        (
            "a short header",
            pngs::ihdr_body(8, 8, 8, 6, 0)[..12].to_vec(),
        ),
    ];
    for (label, body) in lies {
        let png = pngs::assemble(&body, &idat());
        ensure(
            refusal(&png)? == DecodeError::Malformed,
            format!("{label} is not malformed-input"),
        )?;
    }
    Ok(())
}

#[test]
fn img_6_a_wrong_crc_is_malformed() -> TestResult {
    let mut png = small_png(false);
    // The `IHDR` CRC sits after its 13-byte body: 8 (signature) + 8 (length and type) + 13.
    let crc_byte = png.get_mut(8 + 8 + 13).ok_or("no IHDR CRC")?;
    *crc_byte ^= 0xFF;
    ensure(
        refusal(&png)? == DecodeError::Malformed,
        "a wrong IHDR CRC is not malformed-input",
    )
}

#[test]
fn img_6_a_chunk_length_of_four_gigabytes_is_malformed() -> TestResult {
    let mut png = pngs::SIGNATURE.to_vec();
    png.extend_from_slice(&pngs::chunk(b"IHDR", &pngs::ihdr_body(8, 8, 8, 6, 0)));
    // A chunk whose length field is 0xFFFFFFFF, before the first IDAT.
    png.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF]);
    png.extend_from_slice(b"zzzz");
    png.extend_from_slice(&pngs::chunk(b"IDAT", &idat()));
    ensure(
        refusal(&png)? == DecodeError::Malformed,
        "a chunk length of 0xFFFFFFFF is not malformed-input",
    )
}

#[test]
fn img_6_empty_and_one_byte_inputs_are_malformed() -> TestResult {
    ensure(
        refusal(&[])? == DecodeError::Malformed,
        "empty input is not malformed-input",
    )?;
    ensure(
        refusal(&[0x89])? == DecodeError::Malformed,
        "one byte is not malformed-input",
    )
}

#[test]
fn img_6_garbage_is_malformed() -> TestResult {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let garbage: Vec<u8> = (0..4096)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            u8::try_from(state & 0xFF).unwrap_or(0)
        })
        .collect();
    ensure(
        refusal(&garbage)? == DecodeError::Malformed,
        "garbage is not malformed-input",
    )
}

#[test]
fn img_6_a_broken_zlib_stream_is_malformed() -> TestResult {
    // A zlib header with the wrong method byte, then the rows: the inflater refuses the stream.
    let mut bad = pngs::zlib_stored(&pngs::scanlines(&pattern(), 8 * 4));
    if let Some(first) = bad.first_mut() {
        *first = 0x00;
    }
    let png = pngs::assemble(&pngs::ihdr_body(8, 8, 8, 6, 0), &bad);
    ensure(
        refusal(&png)? == DecodeError::Malformed,
        "a broken zlib header is not malformed-input",
    )
}

#[test]
fn img_6_a_header_taller_than_its_rows_is_malformed() -> TestResult {
    // The header promises 16 rows, the stream holds 8: the image ends before its last row.
    let png = pngs::assemble(&pngs::ihdr_body(8, 16, 8, 6, 0), &idat());
    ensure(
        refusal(&png)? == DecodeError::Malformed,
        "a header taller than its rows is not malformed-input",
    )
}
