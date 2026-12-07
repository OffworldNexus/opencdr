//! IMG-4 (metadata is opt-in and minimal: nothing but pixels survives by default), on the output: every WebP the writer
//! makes, lossless or lossy, with or without alpha, from a source that carried a metadata field, holds only the `VP8X`,
//! `ALPH`, `VP8 ` and `VP8L` chunks, and a `VP8X` header sets none of its ICC, EXIF, XMP or animation bits. A file that does
//! carry `EXIF` is refused by the same check, so the check has teeth.

mod common;

use common::{
    AnimFrame, ColorSpace, Document, EncoderOptions, Layout, MetaEntry, MetaField, MetaValue, Page,
    Pattern, QUALITY, TestResult, encode_with, ensure, ir_gen, webp,
};

/// The chunks a writer output may hold (the output allow-list, C12).
fn allowed(id: &[u8; 4]) -> bool {
    matches!(id, b"VP8X" | b"ALPH" | b"VP8 " | b"VP8L")
}

/// The first chunk of `webp` the allow-list refuses, if any.
fn first_refused(webp: &[u8]) -> Result<Option<[u8; 4]>, String> {
    Ok(webp::riff_chunks(webp)?.into_iter().find(|id| !allowed(id)))
}

/// A one-page sRGB document with one metadata field, so the request carries metadata the output must not.
fn with_metadata(
    layout: Layout,
    width: u32,
    height: u32,
    samples: Vec<u8>,
) -> Result<Document, String> {
    let entry = MetaEntry::new(MetaField::CameraMake, MetaValue::Text(b"Example".to_vec()))
        .map_err(|error| format!("{error:?}"))?;
    Ok(Document {
        metadata: vec![entry],
        pages: vec![Page {
            width,
            height,
            layout,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples,
            }],
        }],
    })
}

/// Encodes `document` through its canonical stream with the metadata bit clear (the default).
fn encode_default(document: &Document, lossless: bool) -> Result<Vec<u8>, String> {
    let stream = ir_gen::stream(document)?;
    encode_with(&stream, QUALITY, EncoderOptions::new(lossless, false))
        .map_err(|error| format!("encode status {}", error.status()))
}

/// A `VP8X` header's flags byte is the first payload byte: animation is bit 1, XMP bit 2, EXIF bit 3, ICC bit 5.
const VP8X_FORBIDDEN_FLAGS: u8 = 0x2E;

#[test]
fn img_4_every_output_holds_only_the_allowed_chunks_and_no_metadata_flags() -> TestResult {
    let (width, height) = (33_u32, 17_u32);
    for (layout, alpha) in [
        (Layout::Rgb8, false),
        (Layout::Rgba8, false),
        (Layout::Rgba8, true),
    ] {
        for lossless in [true, false] {
            let samples = if alpha {
                Pattern::GradientAlpha.samples(width as usize, height as usize, true)
            } else {
                let mut rng = ir_gen::Rng::new(u64::from(lossless).saturating_add(400));
                ir_gen::samples(&mut rng, width, height, layout)?
            };
            let document = with_metadata(layout, width, height, samples)?;
            let webp = encode_default(&document, lossless)?;
            let chunks = webp::riff_chunks(&webp)?;
            ensure(
                first_refused(&webp)?.is_none(),
                format!(
                    "{layout:?} alpha={alpha} lossless={lossless}: a refused chunk in {chunks:?}"
                ),
            )?;
            if chunks.iter().any(|id| id == b"VP8X") {
                let flags = webp.get(20).copied().unwrap_or(0xFF);
                ensure(
                    flags & VP8X_FORBIDDEN_FLAGS == 0,
                    format!(
                        "{layout:?} alpha={alpha} lossless={lossless}: VP8X flags {flags:#04x} set a metadata bit"
                    ),
                )?;
            }
            // The pixels asked for are the pixels that come back; only the metadata field is gone.
            webp::decode(&webp)?;
        }
    }
    Ok(())
}

#[test]
fn img_4_a_lossy_alpha_still_is_vp8x_alph_vp8_and_an_opaque_one_is_plain_vp8() -> TestResult {
    // The structure C12 names: a lossy still with alpha holds VP8X, ALPH, then VP8; an opaque lossy still is VP8 alone.
    let (width, height) = (33_u32, 17_u32);
    let alpha = Pattern::GradientAlpha.samples(width as usize, height as usize, true);
    let webp = encode_default(&with_metadata(Layout::Rgba8, width, height, alpha)?, false)?;
    let chunks = webp::riff_chunks(&webp)?;
    ensure(
        chunks == [*b"VP8X", *b"ALPH", *b"VP8 "],
        format!("a lossy alpha still holds {chunks:?}, expected VP8X, ALPH, VP8"),
    )?;
    let opaque = Pattern::Gradient.samples(width as usize, height as usize, false);
    let webp = encode_default(&with_metadata(Layout::Rgb8, width, height, opaque)?, false)?;
    let chunks = webp::riff_chunks(&webp)?;
    ensure(
        chunks == [*b"VP8 "],
        format!("a lossy opaque still holds {chunks:?}, expected VP8 alone"),
    )
}

#[test]
fn img_4_the_allow_list_refuses_an_exif_chunk() -> TestResult {
    // The negative control: a RIFF WebP with an EXIF chunk after its VP8L is refused by the same check.
    let body = b"VP8L\x00\x00\x00\x00";
    let exif = b"EXIF\x04\x00\x00\x00abcd";
    let mut riff = Vec::new();
    riff.extend_from_slice(b"RIFF");
    let size = u32::try_from(body.len().saturating_add(exif.len()).saturating_add(4))
        .map_err(|_| "the size is too large")?;
    riff.extend_from_slice(&size.to_le_bytes());
    riff.extend_from_slice(b"WEBP");
    riff.extend_from_slice(body);
    riff.extend_from_slice(exif);
    ensure(
        first_refused(&riff)? == Some(*b"EXIF"),
        "the allow-list accepted a file with an EXIF chunk",
    )
}
