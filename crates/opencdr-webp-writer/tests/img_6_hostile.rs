//! IMG-6 (broken input fails cleanly): every guard of the WebP writer refuses with a typed status, before a codec runs and
//! before the samples are read; a short, long or lying stream is refused; a refused sink is refused. Each refusal is a
//! typed status, never a panic, a hang or partial output. The valid control of each group must encode, so a refusal is
//! never a false alarm.

mod common;

use std::cell::Cell;

use common::{
    AnimFrame, ColorSpace, Document, EncodeError, EncoderOptions, Layout, MetaEntry, MetaField,
    MetaValue, Page, TestResult, encode, ensure, ir_gen, samples_start, serve, still_doc,
};

/// The End frame's prefix: tag `0x0002` and an empty body, little-endian.
const END_FRAME: [u8; 8] = [2, 0, 0, 0, 0, 0, 0, 0];

/// What one encode did: its result, the furthest byte the `read` import served, and the writes it received.
struct Run {
    result: Result<(), EncodeError>,
    furthest_read: u64,
    writes: usize,
}

/// Encodes `stream` with `quality` and `options`, the `read` import served from `stream`; the `write` import counts its
/// calls and returns the byte count when `sink_takes` is true, and zero (a refusal) when it is false.
fn run(stream: &[u8], quality: i32, options: EncoderOptions, sink_takes: bool) -> Run {
    let furthest = Cell::new(0_u64);
    let writes = Cell::new(0_usize);
    let result = encode(
        quality,
        options,
        |offset, buf: &mut [u8]| {
            let end = offset.saturating_add(u64::try_from(buf.len()).unwrap_or(u64::MAX));
            furthest.set(furthest.get().max(end));
            serve(stream, offset, buf)
        },
        |bytes: &[u8]| {
            writes.set(writes.get().saturating_add(1));
            if sink_takes {
                i64::try_from(bytes.len()).unwrap_or(-1)
            } else {
                0
            }
        },
    );
    Run {
        result,
        furthest_read: furthest.get(),
        writes: writes.get(),
    }
}

/// A one-page sRGB document of `layout` with `pages` pages of `frames` frames each, from a fixed seed.
fn document_of(
    layout: Layout,
    width: u32,
    height: u32,
    pages: usize,
    frames: usize,
) -> Result<Document, String> {
    let mut rng = ir_gen::Rng::new(77);
    let mut built = Vec::new();
    for _ in 0..pages {
        let mut page_frames = Vec::new();
        for _ in 0..frames {
            page_frames.push(AnimFrame {
                delay_ms: 0,
                samples: ir_gen::samples(&mut rng, width, height, layout)?,
            });
        }
        built.push(Page {
            width,
            height,
            layout,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: page_frames,
        });
    }
    Ok(Document {
        metadata: Vec::new(),
        pages: built,
    })
}

/// A one-page RGB8 still of `width` x `height` and its samples, from a seed that depends on the size.
fn rgb_still(width: u32, height: u32) -> Result<(Vec<u8>, Document), String> {
    let seed = u64::from(width)
        .saturating_mul(1_000)
        .saturating_add(u64::from(height));
    let samples = ir_gen::samples(&mut ir_gen::Rng::new(seed), width, height, Layout::Rgb8)?;
    let document = still_doc(Layout::Rgb8, width, height, samples.clone());
    Ok((samples, document))
}

#[test]
fn img_6_every_header_guard_refuses_with_status_6_before_the_codec_and_the_samples() -> TestResult {
    let lossy = EncoderOptions::new(false, false);
    let lossless = EncoderOptions::new(true, false);
    let guards: Vec<(&str, Document, EncoderOptions)> = vec![
        ("lossy 16384 wide", rgb_still(16_384, 1)?.1, lossy),
        ("lossy 16384 tall", rgb_still(1, 16_384)?.1, lossy),
        ("lossless 16385 wide", rgb_still(16_385, 1)?.1, lossless),
        (
            "16-bit layout",
            document_of(Layout::Rgb16, 4, 2, 1, 1)?,
            lossy,
        ),
        (
            "grey layout",
            document_of(Layout::Gray8, 4, 2, 1, 1)?,
            lossy,
        ),
        ("two pages", document_of(Layout::Rgb8, 4, 4, 2, 1)?, lossy),
        (
            "two frames (an animation)",
            document_of(Layout::Rgb8, 4, 4, 1, 2)?,
            lossy,
        ),
    ];
    for (name, document, options) in guards {
        let stream = ir_gen::stream(&document)?;
        let outcome = run(&stream, 75, options, true);
        ensure(
            outcome.result == Err(EncodeError::Internal),
            format!("{name}: expected status 6, got {:?}", outcome.result),
        )?;
        ensure(
            outcome.writes == 0,
            format!("{name}: a refused still reached the sink"),
        )?;
        // A single-frame still's samples are the bytes before the End frame: the refusal comes before the read gets there.
        let samples = document
            .pages
            .first()
            .and_then(|page| page.frames.first())
            .map(|frame| frame.samples.len());
        let single_frame = document.pages.len() == 1
            && document
                .pages
                .first()
                .is_some_and(|page| page.frames.len() == 1);
        if let (true, Some(samples)) = (single_frame, samples) {
            ensure(
                outcome.furthest_read <= u64::try_from(samples_start(&stream, samples))?,
                format!("{name}: the read reached the samples before the refusal"),
            )?;
        }
    }
    Ok(())
}

#[test]
fn img_6_every_quality_guard_refuses_before_the_first_read() -> TestResult {
    // A lossy quality outside 1..=100 is refused before the stream is read at all.
    let (_, control) = rgb_still(17, 9)?;
    let stream = ir_gen::stream(&control)?;
    for quality in [0, 101, i32::MIN, i32::MAX] {
        let outcome = run(&stream, quality, EncoderOptions::new(false, false), true);
        ensure(
            outcome.result == Err(EncodeError::Internal)
                && outcome.furthest_read == 0
                && outcome.writes == 0,
            format!(
                "quality {quality}: {:?}, read {} bytes",
                outcome.result, outcome.furthest_read
            ),
        )?;
    }
    Ok(())
}

#[test]
fn img_6_short_long_and_lying_streams_are_internal_and_the_valid_control_encodes() -> TestResult {
    let (samples, document) = rgb_still(17, 9)?;
    let stream = ir_gen::stream(&document)?;
    let lossy = EncoderOptions::new(false, false);
    let start = samples_start(&stream, samples.len());

    let control = run(&stream, 75, lossy, true);
    ensure(
        control.result == Ok(()) && control.writes == 1,
        format!("the valid control did not encode: {:?}", control.result),
    )?;

    let mut short = stream.clone();
    short.pop();
    let mut cut = stream.clone();
    cut.truncate(start.saturating_add(5));
    let mut long = stream.clone();
    long.push(0);
    let mut twice = stream.clone();
    twice.extend_from_slice(&END_FRAME);
    let declared = u32::try_from(samples.len()).map_err(|_| "the samples are too large")?;
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("short by one byte", short),
        ("cut inside the samples", cut),
        ("one byte after End", long),
        ("a second End frame", twice),
    ];
    for (name, length) in [
        ("a Rows body one byte short", declared.saturating_sub(1)),
        ("a Rows body one byte long", declared.saturating_add(1)),
    ] {
        let mut lying = stream.clone();
        if let Some(slot) = lying.get_mut(start.saturating_sub(4)..start) {
            slot.copy_from_slice(&length.to_le_bytes());
        }
        cases.push((name, lying));
    }
    for (name, bad) in cases {
        let outcome = run(&bad, 75, lossy, true);
        ensure(
            outcome.result == Err(EncodeError::Internal),
            format!("{name}: expected status 6, got {:?}", outcome.result),
        )?;
        ensure(
            outcome.writes == 0,
            format!("{name}: a refused stream reached the sink"),
        )?;
    }
    Ok(())
}

#[test]
fn img_6_display_p3_and_written_metadata_are_output_not_available() -> TestResult {
    let (samples, mut p3) = rgb_still(4, 4)?;
    for page in &mut p3.pages {
        page.color_space = ColorSpace::DisplayP3;
    }
    let stream = ir_gen::stream(&p3)?;
    let display_p3 = run(&stream, 75, EncoderOptions::new(false, false), true);
    ensure(
        display_p3.result == Err(EncodeError::OutputNotAvailable) && display_p3.writes == 0,
        format!("Display P3: {:?}", display_p3.result),
    )?;
    ensure(
        EncodeError::OutputNotAvailable.status() == 1,
        "the output-not-available status is not 1",
    )?;

    // Metadata that was asked to be written is refused. The same metadata with the write bit clear is valid input that
    // the output drops, so it encodes.
    let entry = MetaEntry::new(MetaField::CameraMake, MetaValue::Text(b"Example".to_vec()))
        .map_err(|error| format!("{error:?}"))?;
    let mut with_meta = still_doc(Layout::Rgb8, 4, 4, samples);
    with_meta.metadata = vec![entry];
    let stream = ir_gen::stream(&with_meta)?;
    let written = run(&stream, 75, EncoderOptions::new(false, true), true);
    ensure(
        written.result == Err(EncodeError::OutputNotAvailable) && written.writes == 0,
        format!("metadata written: {:?}", written.result),
    )?;
    let dropped = run(&stream, 75, EncoderOptions::new(false, false), true);
    ensure(
        dropped.result == Ok(()) && dropped.writes == 1,
        format!("metadata dropped: {:?}", dropped.result),
    )
}

#[test]
fn img_6_a_refused_sink_is_internal_and_a_still_is_written_in_one_call() -> TestResult {
    let (_, document) = rgb_still(9, 9)?;
    let stream = ir_gen::stream(&document)?;
    let refused = run(&stream, 75, EncoderOptions::new(false, false), false);
    ensure(
        refused.result == Err(EncodeError::Internal) && refused.writes == 1,
        format!(
            "a refused sink: {:?} after {} writes",
            refused.result, refused.writes
        ),
    )?;
    let lossless = run(&stream, 75, EncoderOptions::new(true, false), true);
    ensure(
        lossless.result == Ok(()) && lossless.writes == 1,
        format!("a lossless still was written in {} calls", lossless.writes),
    )
}
