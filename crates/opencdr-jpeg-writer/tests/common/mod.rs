//! Shared test support for the JPEG writer's test binaries: the IR stream served through the `read` import, the encoder over
//! it, the smooth pages whose PSNR means something, and the independent reader's cases. The expected samples always come
//! from the document the test built.

#![allow(
    dead_code,
    unused_imports,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the fixtures build their own inputs; every hostile input is checked by the test that sends it"
)]

pub use opencdr_ir::{AnimFrame, ColorSpace, Document, EncoderOptions, Layout, Page};
pub use opencdr_jpeg_writer::{EncodeError, encode};
pub use opencdr_testkit::jpeg_oracle::{self, Case};
pub use opencdr_testkit::{ir_gen, jpeg};

pub type TestResult = Result<(), String>;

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

/// Encodes `stream` at `quality` with `options`, and returns the bytes the encoder wrote.
///
/// # Errors
///
/// The encoder's refusal, when it refuses the stream.
pub fn encode_stream(
    stream: &[u8],
    quality: i32,
    options: EncoderOptions,
) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    encode(
        options,
        quality,
        |offset, buf: &mut [u8]| serve(stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )?;
    Ok(out)
}

/// A one-page document of `samples` in `layout`, sRGB, one frame.
pub fn document_of(layout: Layout, width: u32, height: u32, samples: Vec<u8>) -> Document {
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

/// The channels of a layout the JPEG writer takes: one for gray, three for RGB.
pub fn channels_of(layout: Layout) -> u8 {
    match layout {
        Layout::Gray8 => 1,
        _ => 3,
    }
}

/// A smooth gradient page: its PSNR is a meaningful regression measure, unlike noise. The horizontal ramp spans the width;
/// the vertical one rises by at most eight levels a row, so the 4:2:0 chroma of a two-row picture is not forced to change
/// colour between its rows (a step of 255 across two rows is a subsampling test, not a fidelity one).
pub fn gradient(layout: Layout, width: u32, height: u32) -> Vec<u8> {
    let span_x = width.max(2) - 1;
    let mut out = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let fx = (x * 255 / span_x) as u8;
            let fy = (y * 8).min(255) as u8;
            match channels_of(layout) {
                1 => out.push(((u16::from(fx) + u16::from(fy)) / 2) as u8),
                _ => {
                    out.push(fx);
                    out.push(fy);
                    out.push(((u16::from(fx) + 255 - u16::from(fy)) / 2) as u8);
                }
            }
        }
    }
    out
}

/// The oracle case of a JPEG `jpeg` encoded from `raw`, with the regression floor and edge limit of the test.
pub fn case_of(
    jpeg: Vec<u8>,
    raw: Vec<u8>,
    layout: Layout,
    width: u32,
    height: u32,
    psnr_floor: f64,
) -> Case {
    Case {
        jpeg,
        raw,
        width,
        height,
        channels: channels_of(layout),
        psnr_floor,
        // 4:2:0 chroma of a steep step (36 levels a pixel in the 8- and 9-wide pages) moves an edge column by up to about
        // 14 levels on average. A dropped, shifted or wrong row or column is 60 or more, so 16 still catches it.
        edge_limit: 16.0,
    }
}
