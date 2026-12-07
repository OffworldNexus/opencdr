//! Shared test support for the TIFF writer's test binaries: the pure writer driven page by page, the IR-fed encoder over a
//! stream, and the independent readers. The stream serving, the oracle cases and the read-back checks are the testkit's
//! (`opencdr_testkit::tiff`), re-exported here so every writer test names one copy. The expected samples always come from the
//! document the test built.

#![allow(
    dead_code,
    unused_imports,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    reason = "the fixtures build their own inputs; every hostile input is checked by the test that sends it"
)]

pub use opencdr_ir::{AnimFrame, ColorSpace, Document, EncoderOptions, Layout, Page};
pub use opencdr_testkit::tiff::{oracle_case, serve};
pub use opencdr_testkit::tiff_oracle::Case;
pub use opencdr_testkit::{ir_gen, tiff};

/// The read-back check of the writer's tests: the testkit's `assert_reads_back` as a test result.
///
/// # Errors
///
/// The testkit's message, when the file does not read back to the document's pages.
pub fn assert_reads_back(output: &[u8], document: &Document) -> TestResult {
    opencdr_testkit::tiff::assert_reads_back(output, document).map_err(Into::into)
}
pub use opencdr_tiff_writer::{
    Compression, EncodeError, PageSpec, TiffWriter, WriteError, WriterLimits, encode,
};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Fails the test with `message` unless `condition` holds.
pub fn ensure(condition: bool, message: impl Into<String>) -> TestResult {
    if condition {
        Ok(())
    } else {
        let text: String = message.into();
        Err(text.into())
    }
}

/// A document of one layout whose pages have the given sides, each filled from `seed` (the samples are the IR's).
pub fn document(layout: Layout, sizes: &[(u32, u32)], seed: u64) -> Result<Document, String> {
    let mut rng = ir_gen::Rng::new(seed);
    let mut pages = Vec::new();
    for &(width, height) in sizes {
        let samples = ir_gen::samples(&mut rng, width, height, layout)?;
        pages.push(Page {
            width,
            height,
            layout,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples,
            }],
        });
    }
    Ok(Document {
        metadata: Vec::new(),
        pages,
    })
}

/// Encodes a verified IR `stream` through the IR-fed encoder under the writer's default limits, with the `read` and `write`
/// imports served as the host serves them.
pub fn encode_stream(stream: &[u8]) -> Result<Vec<u8>, EncodeError> {
    let mut out = Vec::new();
    encode(
        EncoderOptions::new(false, false),
        WriterLimits::default(),
        |offset, buf: &mut [u8]| serve(stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )?;
    Ok(out)
}

/// Encodes `document` through the IR-fed encoder: its canonical stream, then [`encode_stream`].
pub fn encode_document(document: &Document) -> Result<Vec<u8>, String> {
    let stream = ir_gen::stream(document)?;
    encode_stream(&stream).map_err(|error| format!("encode status {}", error.status()))
}

/// Writes every page of `document` through the pure writer, one push per three rows, under `compression` and `limits`.
pub fn write_pages(
    document: &Document,
    compression: Compression,
    limits: WriterLimits,
) -> Result<Vec<u8>, WriteError> {
    let mut out = Vec::new();
    {
        let mut writer = TiffWriter::new(
            |bytes: &[u8]| {
                out.extend_from_slice(bytes);
                Ok(())
            },
            limits,
        );
        let last = document.pages.len().saturating_sub(1);
        for (index, page) in document.pages.iter().enumerate() {
            let spec = PageSpec::from_layout(page.layout, page.width, page.height);
            writer.begin_page(spec, compression, index < last)?;
            push_page(&mut writer, page)?;
            writer.end_page()?;
        }
    }
    Ok(out)
}

/// Pushes one page's samples in chunks of three rows, so the writer sees several pushes per page.
fn push_page<S>(writer: &mut TiffWriter<S>, page: &Page) -> Result<(), WriteError>
where
    S: FnMut(&[u8]) -> Result<(), WriteError>,
{
    let samples = page
        .frames
        .first()
        .map(|frame| frame.samples.as_slice())
        .ok_or(WriteError::Internal)?;
    let row = usize::try_from(page.layout.bytes_per_pixel()).map_err(|_| WriteError::TooLarge)?
        * page.width as usize;
    for chunk in samples.chunks(row * 3) {
        writer.push_rows(chunk)?;
    }
    Ok(())
}

/// The batch oracle of the writer's tests: the testkit's runner over `cases`. It fails unless the independent readers report
/// every file and every page it was given.
pub fn oracle_check(name: &str, cases: &[Case]) -> TestResult {
    opencdr_testkit::tiff_oracle::check(name, cases).map_err(Into::into)
}
