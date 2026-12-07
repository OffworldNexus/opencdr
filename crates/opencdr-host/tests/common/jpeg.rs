//! The JPEG encoder's host fixtures (IMG-1, IMG-6, RES-3): the host that loads the module, the native writer whose output the
//! module must reproduce byte for byte, and the documents the tests send. The stream serving is the test's own; the oracle
//! and the marker walker are the testkit's.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the fixtures size their own pages and check nothing they do not build"
)]

use opencdr_host::{Host, ModuleSource};
use opencdr_ir::{AnimFrame, ColorSpace, Document, EncoderOptions, Layout};
use opencdr_jpeg_writer::encode as native_encode;
use opencdr_policy::Format;
use opencdr_testkit::{Guest, guest_bytes, ir_gen};

use super::{host_of, identify_bytes, verifier_bytes};

/// A host for the JPEG decoder tests (#28): the real identify and verifier, the real JPEG decoder (libjpeg-turbo, built by
/// `make c-guest`), and the real PNG encoder, which is the released output of this release. Each module is pinned by its
/// own bytes.
///
/// # Errors
///
/// A message when an artefact is missing or the host does not load.
pub fn jpeg_decoder_host() -> Result<Host, String> {
    host_of(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(Format::Jpeg, guest_bytes(Guest::JpegDecoder)?),
        ModuleSource::Encoder(Format::Png, guest_bytes(Guest::PngEncoder)?),
    ])
}

/// A host that loads the real identify and verifier modules and the JPEG encoder module, pinned by its bytes.
///
/// # Errors
///
/// A message when an artefact is missing or the host does not load.
pub fn jpeg_host() -> Result<Host, String> {
    host_of(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Encoder(Format::Jpeg, guest_bytes(Guest::JpegEncoder)?),
    ])
}

/// A smooth gradient of `layout`, `width` by `height`: its samples, row by row.
#[must_use]
pub fn gradient(layout: Layout, width: u32, height: u32) -> Vec<u8> {
    let channels = if layout == Layout::Gray8 { 1 } else { 3 };
    let span = width.max(2) - 1;
    let mut out = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let fx = (x * 255 / span) as u8;
            let fy = (y * 8).min(255) as u8;
            if channels == 1 {
                out.push(((u16::from(fx) + u16::from(fy)) / 2) as u8);
            } else {
                out.push(fx);
                out.push(fy);
                out.push(((u16::from(fx) + 255 - u16::from(fy)) / 2) as u8);
            }
        }
    }
    out
}

/// A one-page document of `layout`, `width` by `height`, with `samples` as its one frame.
#[must_use]
pub fn document(layout: Layout, width: u32, height: u32, samples: Vec<u8>) -> Document {
    ir_gen::single(
        layout,
        width,
        height,
        vec![AnimFrame {
            delay_ms: 0,
            samples,
        }],
        0,
    )
}

/// A one-page document of `layout` with noise samples from `seed`.
///
/// # Errors
///
/// A message when the generator cannot make the page.
pub fn noise_document(
    layout: Layout,
    width: u32,
    height: u32,
    seed: u64,
) -> Result<Document, String> {
    let mut rng = ir_gen::Rng::new(seed);
    let samples = ir_gen::samples(&mut rng, width, height, layout)?;
    Ok(document(layout, width, height, samples))
}

/// The same document with its page's colour space set to Display P3.
#[must_use]
pub fn display_p3(mut document: Document) -> Document {
    if let Some(page) = document.pages.first_mut() {
        page.color_space = ColorSpace::DisplayP3;
    }
    document
}

/// The native writer's output for `stream` at `quality`: the reference the module must reproduce byte for byte.
///
/// # Errors
///
/// A message carrying the writer's status when it refuses the stream.
pub fn native_jpeg(
    stream: &[u8],
    quality: i32,
    options: EncoderOptions,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    native_encode(
        options,
        quality,
        |offset, buf: &mut [u8]| serve(stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )
    .map_err(|error| format!("the native writer refused: status {}", error.status()))?;
    Ok(out)
}

/// Serves `stream` through the `read` import: the bytes at `offset`, as many as `buf` takes.
pub fn serve(stream: &[u8], offset: u64, buf: &mut [u8]) -> i64 {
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
