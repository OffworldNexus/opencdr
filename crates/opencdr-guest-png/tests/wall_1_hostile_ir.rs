//! WALL-1 (a compromised decoder gets nowhere): the encoder reads only what the verifier passed, but it still
//! refuses every malformed or lying stream with a typed status and no panic, and its host-visible memory stays
//! within one band and one chunk. Each hostile case patches a valid stream and checks the status it returns.

// Test code: the patch offsets are the header's known body offsets plus constant lengths, each checked by the
// `poke_u32` that uses it. The production lint for unchecked arithmetic does not apply here.
#![allow(clippy::arithmetic_side_effects)]

mod common;

use common::walk::{ir_frames, poke_u32};
use common::{TestResult, ensure, ir_gen, run};
use opencdr_guest_png::EncodeError;
use opencdr_ir::{AnimFrame, BAND_BYTES, EncoderOptions, Layout, TAG_ROWS};

/// A valid two-frame RGB8 animation, 8 x 8, and its stream.
fn valid_stream() -> Result<Vec<u8>, String> {
    let mut rng = ir_gen::Rng::new(0x5151);
    let mut frames = Vec::new();
    for delay_ms in [5_u32, 6] {
        frames.push(AnimFrame {
            delay_ms,
            samples: ir_gen::samples(&mut rng, 8, 8, Layout::Rgb8)?,
        });
    }
    ir_gen::stream(&ir_gen::single(Layout::Rgb8, 8, 8, frames, 0))
}

/// The status a stream encodes to: `Ok` is `0`, a refusal its own status. A panic would fail the test binary.
fn status_of(stream: &[u8]) -> i32 {
    match run::run(EncoderOptions::new(false, false), stream) {
        Ok(_) => 0,
        Err(error) => error.status(),
    }
}

/// The body offset of the frame with `tag`, the first one, from the prefix walk.
fn first_offset(stream: &[u8], tag: u32) -> Result<usize, String> {
    ir_frames(stream)?
        .into_iter()
        .find(|(t, _, _)| *t == tag)
        .map(|(_, offset, _)| offset)
        .ok_or_else(|| format!("no frame with tag {tag:#x}"))
}

#[test]
fn wall_1_the_valid_stream_is_the_control() -> TestResult {
    ensure(
        status_of(&valid_stream()?) == 0,
        "the control stream must encode",
    )
}

#[test]
fn wall_1_a_truncated_stream_is_internal_error() -> TestResult {
    let stream = valid_stream()?;
    for cut in [1, stream.len() / 2, stream.len() - 9] {
        let short = stream.get(..stream.len() - cut).unwrap_or(&[]);
        ensure(
            status_of(short) == EncodeError::Internal.status(),
            format!("a stream cut by {cut} bytes must be status 6"),
        )?;
    }
    Ok(())
}

#[test]
fn wall_1_a_rows_body_one_byte_short_is_internal_error() -> TestResult {
    let mut stream = valid_stream()?;
    let rows = first_offset(&stream, TAG_ROWS)?;
    let len = ir_frames(&stream)?
        .into_iter()
        .find(|(t, _, _)| *t == TAG_ROWS)
        .map(|(_, _, len)| len)
        .ok_or("no Rows")?;
    poke_u32(&mut stream, rows + 4, len - 1)?;
    ensure(
        status_of(&stream) == EncodeError::Internal.status(),
        "a Rows body that is not the derived length must be status 6",
    )
}

#[test]
fn wall_1_a_frame_count_of_two_to_the_32_minus_one_ends_short_as_internal_error() -> TestResult {
    let mut stream = valid_stream()?;
    // The first header's body starts 8 bytes past its prefix; `frame_count` is body offset 12.
    let header = first_offset(&stream, 0x0101)?;
    poke_u32(&mut stream, header + 8 + 12, u32::MAX)?;
    ensure(
        status_of(&stream) == EncodeError::Internal.status(),
        "a lying frame count must end at the short stream, status 6, without a huge allocation",
    )
}

#[test]
fn wall_1_two_pages_are_internal_error_before_any_output() -> TestResult {
    let mut stream = valid_stream()?;
    let header = first_offset(&stream, 0x0101)?;
    // `page_count` is body offset 24.
    poke_u32(&mut stream, header + 8 + 24, 2)?;
    let mut written = 0_usize;
    let result = opencdr_guest_png::encode(
        EncoderOptions::new(false, false),
        run::reader(&stream),
        |bytes: &[u8]| {
            written += bytes.len();
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    );
    ensure(
        result == Err(EncodeError::Internal),
        "PNG holds one page; two pages are status 6",
    )?;
    ensure(written == 0, "no byte may be written before the refusal")
}

#[test]
fn wall_1_a_missing_end_is_internal_error() -> TestResult {
    let mut stream = valid_stream()?;
    let end = first_offset(&stream, 0x0002)?;
    poke_u32(&mut stream, end, 0x0009)?;
    ensure(
        status_of(&stream) == EncodeError::Internal.status(),
        "a frame where End belongs is status 6",
    )
}

#[test]
fn wall_1_an_unknown_tag_is_internal_error() -> TestResult {
    let mut stream = valid_stream()?;
    let rows = first_offset(&stream, TAG_ROWS)?;
    poke_u32(&mut stream, rows, 0x7777)?;
    ensure(
        status_of(&stream) == EncodeError::Internal.status(),
        "an unknown tag is status 6",
    )
}

#[test]
fn wall_1_host_visible_memory_is_one_band_and_one_chunk() -> TestResult {
    // The widest band of the IR: 65,535 grey pixels, eight rows (524,280 bytes), nine rows in all.
    let mut rng = ir_gen::Rng::new(0x5152);
    let samples = ir_gen::samples(&mut rng, 65_535, 9, Layout::Gray8)?;
    let frame = AnimFrame {
        delay_ms: 0,
        samples,
    };
    let stream = ir_gen::stream(&ir_gen::single(Layout::Gray8, 65_535, 9, vec![frame], 0))?;
    let mut reader = run::reader(&stream);
    let mut largest_read = 0_usize;
    let mut largest_write = 0_usize;
    let mut out_len = 0_usize;
    let mut out = Vec::new();
    let result = opencdr_guest_png::encode(
        EncoderOptions::new(false, false),
        |offset, buf: &mut [u8]| {
            largest_read = largest_read.max(buf.len());
            reader(offset, buf)
        },
        |bytes: &[u8]| {
            largest_write = largest_write.max(bytes.len());
            out_len += bytes.len();
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    );
    ensure(result.is_ok(), "the widest band must encode")?;
    let band_frame = usize::try_from(BAND_BYTES).unwrap_or(usize::MAX) + 8;
    ensure(
        largest_read <= band_frame,
        format!("the encoder asked the host for {largest_read} bytes; the bound is {band_frame}"),
    )?;
    ensure(
        largest_write <= 32 * 1024 + 64,
        format!("the encoder wrote {largest_write} bytes in one call; a chunk is at most 32 KiB"),
    )?;
    ensure(
        out_len == out.len(),
        "the output length accounting is wrong",
    )
}
