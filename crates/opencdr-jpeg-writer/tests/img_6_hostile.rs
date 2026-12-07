//! IMG-6 (hostile input, the wall of the encoder): every refusal the writer makes, beside the allowed path it must not
//! disturb. A quality outside 1..=100, an alpha or 16-bit layout, Display P3, metadata that cannot be written, two pages or
//! two frames, a stream cut short and a host that refuses a write each end as the status the trust gate names, never as a
//! panic. The errors carry no input bytes: they are status values.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the tests compute offsets inside streams they built, each read bounds-checked by get"
)]

mod common;

use common::*;
use opencdr_ir::{
    MetaEntry, MetaField, MetaValue, TAG_FRAME_START, TAG_HEADER, TAG_ROWS, split_prefix,
};

/// The frames of `stream`, in order: each one's tag and the offset of its prefix.
fn frames_of(stream: &[u8]) -> Result<Vec<(u32, usize)>, String> {
    let mut found = Vec::new();
    let mut at = 0_usize;
    while at < stream.len() {
        let head = stream.get(at..at + 8).ok_or("a frame prefix is cut off")?;
        let (tag, body_len) = split_prefix(head).ok_or("a frame prefix does not parse")?;
        found.push((tag, at));
        at += 8 + usize::try_from(body_len).map_err(|e| e.to_string())?;
    }
    Ok(found)
}

/// The offset of the first frame with `tag`.
fn offset_of(stream: &[u8], tag: u32) -> Result<usize, String> {
    frames_of(stream)?
        .into_iter()
        .find(|(found, _)| *found == tag)
        .map(|(_, at)| at)
        .ok_or_else(|| format!("no frame with tag {tag:#06x}"))
}

/// `stream` with `bytes` written over it at `at`.
fn patched(stream: &[u8], at: usize, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = stream.to_vec();
    for (index, byte) in bytes.iter().enumerate() {
        let slot = out
            .get_mut(at + index)
            .ok_or("the patch runs past the stream")?;
        *slot = *byte;
    }
    Ok(out)
}

/// Asserts that `stream` at quality 75 ends as internal, the status every structural fault in a stream ends as.
fn internal_refusal(stream: &[u8], what: &str) -> TestResult {
    match refusal(stream, 75, EncoderOptions::new(false, false)) {
        Some(EncodeError::Internal) => Ok(()),
        other => Err(format!("{what}: {other:?}, expected internal")),
    }
}

#[test]
fn img_6_a_frame_out_of_order_is_internal() -> TestResult {
    // The FrameStart tag where the Rows frame is: the frames are not in the order the verifier admits.
    let stream = ir_gen::stream(&document_of(
        Layout::Gray8,
        9,
        9,
        gradient(Layout::Gray8, 9, 9),
    ))?;
    let at = offset_of(&stream, TAG_FRAME_START)?;
    internal_refusal(
        &patched(&stream, at, &TAG_ROWS.to_le_bytes())?,
        "a FrameStart replaced by Rows",
    )
}

#[test]
fn img_6_an_oversized_control_frame_is_internal() -> TestResult {
    // The header's body length claims 5000 bytes, past the control window; the encoder refuses before it reads the body.
    let stream = ir_gen::stream(&document_of(
        Layout::Gray8,
        9,
        9,
        gradient(Layout::Gray8, 9, 9),
    ))?;
    let at = offset_of(&stream, TAG_HEADER)?;
    internal_refusal(
        &patched(&stream, at + 4, &5000_u32.to_le_bytes())?,
        "a header claiming 5000 bytes",
    )
}

#[test]
fn img_6_a_rows_length_that_is_not_the_geometry_is_internal() -> TestResult {
    // The first Rows frame claims one byte more than its page's band: the length the geometry derives is checked first.
    let stream = ir_gen::stream(&document_of(
        Layout::Gray8,
        9,
        9,
        gradient(Layout::Gray8, 9, 9),
    ))?;
    let at = offset_of(&stream, TAG_ROWS)?;
    let head = stream.get(at..at + 8).ok_or("no Rows prefix")?;
    let (_, body_len) = split_prefix(head).ok_or("the Rows prefix does not parse")?;
    internal_refusal(
        &patched(&stream, at + 4, &(body_len + 1).to_le_bytes())?,
        "a Rows body one byte too long",
    )
}

#[test]
fn img_6_a_corrupted_image_header_is_internal() -> TestResult {
    // The header's body starts eight bytes after its prefix: width (u32) at 0, height at 4, layout (u16) at 8.
    let stream = ir_gen::stream(&document_of(
        Layout::Gray8,
        9,
        9,
        gradient(Layout::Gray8, 9, 9),
    ))?;
    let body = offset_of(&stream, TAG_HEADER)? + 8;
    internal_refusal(
        &patched(&stream, body + 8, &99_u16.to_le_bytes())?,
        "a layout code outside the table",
    )?;
    internal_refusal(
        &patched(&stream, body, &0_u32.to_le_bytes())?,
        "a zero width",
    )
}

#[test]
fn img_6_a_gray_stream_cut_short_is_internal() -> TestResult {
    let stream = ir_gen::stream(&document_of(
        Layout::Gray8,
        33,
        33,
        gradient(Layout::Gray8, 33, 33),
    ))?;
    let cut = stream
        .get(..stream.len().saturating_sub(20))
        .ok_or("no cut")?;
    internal_refusal(cut, "a gray stream cut inside its rows")
}

#[test]
fn img_6_a_failed_row_read_stops_the_encoder_before_any_host_write() -> TestResult {
    // A tall page whose stream ends right after its FrameStart: the first band cannot be read. The encoder must stop at its
    // next write, so the host receives no bytes; without the stop it would encode all 65,535 rows of zeros.
    let stream = ir_gen::stream(&document_of(
        Layout::Gray8,
        8,
        65_535,
        gradient(Layout::Gray8, 8, 65_535),
    ))?;
    let after_start = offset_of(&stream, TAG_FRAME_START)? + 12;
    let cut = stream.get(..after_start).ok_or("no cut")?;
    let mut host_bytes = 0_usize;
    let result = encode(
        EncoderOptions::new(false, false),
        75,
        |offset, buf: &mut [u8]| serve(cut, offset, buf),
        |bytes: &[u8]| {
            host_bytes += bytes.len();
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    );
    match result {
        Err(EncodeError::Internal) if host_bytes == 0 => Ok(()),
        other => Err(format!(
            "a failed first band: {other:?} with {host_bytes} host bytes, expected internal with none"
        )),
    }
}

/// The status `encode_stream` reports for `stream` at `quality` with `options`, or `None` when it wrote a file.
fn refusal(stream: &[u8], quality: i32, options: EncoderOptions) -> Option<EncodeError> {
    encode_stream(stream, quality, options).err()
}

fn rgb_stream(width: u32, height: u32) -> Result<Vec<u8>, String> {
    let samples = gradient(Layout::Rgb8, width, height);
    ir_gen::stream(&document_of(Layout::Rgb8, width, height, samples))
}

#[test]
fn img_6_the_allowed_path_writes_and_each_hostile_quality_is_internal() -> TestResult {
    let stream = rgb_stream(9, 9)?;
    let options = EncoderOptions::new(false, false);
    if refusal(&stream, 1, options).is_some() || refusal(&stream, 100, options).is_some() {
        return Err("the allowed qualities 1 and 100 were refused".into());
    }
    for quality in [0, -1, 101, i32::MAX, i32::MIN] {
        match refusal(&stream, quality, options) {
            Some(EncodeError::Internal) => {}
            other => return Err(format!("quality {quality}: {other:?}, expected internal")),
        }
    }
    Ok(())
}

#[test]
fn img_6_an_alpha_or_sixteen_bit_layout_is_a_guard_failure() -> TestResult {
    let options = EncoderOptions::new(false, false);
    for layout in [
        Layout::Rgba8,
        Layout::GrayAlpha8,
        Layout::Rgb16,
        Layout::Gray16,
    ] {
        let bytes = usize::try_from(layout.bytes_per_pixel()).map_err(|e| e.to_string())? * 6 * 4;
        let stream = ir_gen::stream(&document_of(layout, 6, 4, vec![7; bytes]))?;
        match refusal(&stream, 75, options) {
            Some(EncodeError::Internal) => {}
            other => return Err(format!("{layout:?}: {other:?}, expected internal")),
        }
    }
    Ok(())
}

#[test]
fn img_6_display_p3_is_output_not_available_and_sizes_are_guards() -> TestResult {
    let options = EncoderOptions::new(false, false);
    let mut document = document_of(Layout::Rgb8, 4, 4, gradient(Layout::Rgb8, 4, 4));
    if let Some(page) = document.pages.first_mut() {
        page.color_space = ColorSpace::DisplayP3;
    }
    let stream = ir_gen::stream(&document)?;
    match refusal(&stream, 75, options) {
        Some(EncodeError::OutputNotAvailable) => {}
        other => {
            return Err(format!(
                "Display P3: {other:?}, expected output-not-available"
            ));
        }
    }
    // A page that is not one page of one frame is a guard failure, never a silent cut to its first frame.
    let two_frames = ir_gen::single(
        Layout::Rgb8,
        4,
        4,
        vec![
            AnimFrame {
                delay_ms: 0,
                samples: gradient(Layout::Rgb8, 4, 4),
            },
            AnimFrame {
                delay_ms: 0,
                samples: gradient(Layout::Rgb8, 4, 4),
            },
        ],
        0,
    );
    match refusal(&ir_gen::stream(&two_frames)?, 75, options) {
        Some(EncodeError::Internal) => {}
        other => return Err(format!("two frames: {other:?}, expected internal")),
    }
    let mut two_pages = document_of(Layout::Rgb8, 4, 4, gradient(Layout::Rgb8, 4, 4));
    let copy = two_pages.pages.first().cloned().ok_or("no page")?;
    two_pages.pages.push(copy);
    match refusal(&ir_gen::stream(&two_pages)?, 75, options) {
        Some(EncodeError::Internal) => Ok(()),
        other => Err(format!("two pages: {other:?}, expected internal")),
    }
}

#[test]
fn img_6_metadata_that_cannot_be_written_is_refused_and_dropped_when_not_asked() -> TestResult {
    let entry = MetaEntry::new(MetaField::CameraMake, MetaValue::Text("Acme".into()))
        .map_err(|error| format!("{error:?}"))?;
    let mut document = document_of(Layout::Gray8, 5, 5, gradient(Layout::Gray8, 5, 5));
    document.metadata = vec![entry];
    let stream = ir_gen::stream(&document)?;
    match refusal(&stream, 75, EncoderOptions::new(false, true)) {
        Some(EncodeError::OutputNotAvailable) => {}
        other => {
            return Err(format!(
                "metadata written: {other:?}, expected output-not-available"
            ));
        }
    }
    // With the write bit clear the same valid stream is written, and the metadata is read and left out.
    if refusal(&stream, 75, EncoderOptions::new(false, false)).is_some() {
        return Err("the allowed path (metadata not written) was refused".into());
    }
    Ok(())
}

#[test]
fn img_6_a_stream_cut_short_or_a_refused_write_is_internal_never_a_panic() -> TestResult {
    let stream = rgb_stream(12, 12)?;
    let options = EncoderOptions::new(false, false);
    let cut = stream
        .get(..stream.len().saturating_sub(40))
        .ok_or("no cut")?;
    match refusal(cut, 75, options) {
        Some(EncodeError::Internal) => {}
        other => return Err(format!("a cut stream: {other:?}, expected internal")),
    }
    // A host that refuses every write: the writer stops with internal, and the host's own record names the cap.
    let mut refused = |bytes: &[u8]| {
        let _ = bytes;
        -1_i64
    };
    match encode(
        options,
        75,
        |offset, buf: &mut [u8]| serve(&stream, offset, buf),
        &mut refused,
    ) {
        Err(EncodeError::Internal) => Ok(()),
        other => Err(format!("a refused write: {other:?}, expected internal")),
    }
}
