//! WALL-1 (a compromised input gets nowhere, and no input grows the writer): the two zlib cases that the
//! encoders do not already cover. The round trips and the CRC and filter checks are the encoders' own tests, which
//! read every output with an independent PNG reader.

use std::convert::Infallible;

use opencdr_zlib::{ZlibError, ZlibWriter};

/// The largest run of compressed bytes the sink may receive: miniz's local output buffer, 85,196 bytes.
const MAX_SINK_CHUNK: usize = 85_196;

/// A hostile 256 MiB flood of zeros, written in 64 KiB pieces. Nothing is allocated in proportion to the input:
/// the sink sees only bounded runs, the output stays small, and the trailer is the Adler-32 of the whole flood.
#[test]
fn wall_1_a_flood_of_zeros_stays_within_bounded_memory() -> Result<(), String> {
    const FLOOD: usize = 256 * 1024 * 1024;
    const PIECE: usize = 64 * 1024;
    let zeros = vec![0_u8; PIECE];
    let mut produced = 0_usize;
    let mut largest_run = 0_usize;
    let mut calls = 0_usize;
    // The last four bytes the sink saw: the Adler-32 trailer once `finish` returns.
    let mut tail: Vec<u8> = Vec::new();
    let mut adler = adler2::Adler32::new();
    let mut writer = ZlibWriter::new(|bytes: &[u8]| -> Result<(), Infallible> {
        produced = produced.saturating_add(bytes.len());
        largest_run = largest_run.max(bytes.len());
        calls = calls.saturating_add(1);
        tail.extend_from_slice(bytes);
        let keep_from = tail.len().saturating_sub(4);
        tail.drain(..keep_from);
        Ok(())
    });
    let mut written = 0_usize;
    while written < FLOOD {
        writer.write(&zeros).map_err(|e| format!("{e:?}"))?;
        adler.write_slice(&zeros);
        written = written.saturating_add(PIECE);
    }
    writer.finish().map_err(|e| format!("{e:?}"))?;

    if largest_run > MAX_SINK_CHUNK {
        return Err(format!("the sink received a run of {largest_run} bytes"));
    }
    if produced >= 1024 * 1024 {
        return Err(format!("256 MiB of zeros compressed to {produced} bytes"));
    }
    if calls <= 1 {
        return Err("the output was not streamed".into());
    }
    if tail != adler.checksum().to_be_bytes() {
        return Err("the trailer is not the Adler-32 of the 256 MiB written".into());
    }
    Ok(())
}

/// A sink that refuses is reported as the sink's own error, and the writer is then unusable: every later call is
/// `Internal`, so a failed stream can never be continued into a file that looks whole.
#[test]
fn wall_1_a_refusing_sink_ends_the_writer_with_its_own_error() -> Result<(), String> {
    let mut writer = ZlibWriter::new(|_: &[u8]| -> Result<(), &'static str> { Err("full") });
    let first = writer.write(&[0_u8; 1024]);
    if first != Err(ZlibError::Sink("full")) {
        return Err(format!("the first write returned {first:?}"));
    }
    let after = writer.write(&[1, 2, 3]);
    if after != Err(ZlibError::Internal) {
        return Err(format!("a write after the refusal returned {after:?}"));
    }
    Ok(())
}
