//! The TIFF encoder's host fixtures (GO-1, TC8, RES-3): the documents the byte-identity check runs on, the native writer's
//! output for each (the reference the module must reproduce byte for byte), the host that loads the module, the limits its
//! runs use, and the noise pages the measurement reads. The stream serving, the read-back check and the oracle cases are
//! the testkit's (`opencdr_testkit::tiff`).

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the fixtures size their own pages and check nothing they do not build"
)]

use opencdr_host::{Host, ModuleSource};
use opencdr_ir::{AnimFrame, BAND_BYTES, ColorSpace, Document, EncoderOptions, Layout, Page};
use opencdr_policy::Format;
use opencdr_testkit::ir_gen::{self, Rng};
use opencdr_testkit::{Guest, guest_bytes, tiff};
use opencdr_tiff_writer::{WriterLimits, encode};

use super::{host_of, identify_bytes, verifier_bytes};

/// The width of the multi-strip pages: wide enough that a band holds few rows in every layout.
const STRIP_WIDTH: u32 = 1000;
/// The pages of the chained document: TC8 requires a 5000-page file.
const CHAIN_PAGES: usize = 5000;

/// A host that loads the real identify and verifier modules and the TIFF encoder module, pinned by its bytes.
///
/// # Errors
///
/// A message when an artefact is missing or the host does not load.
pub fn tiff_host() -> Result<Host, String> {
    host_of(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Encoder(Format::Tiff, guest_bytes(Guest::TiffEncoder)?),
    ])
}

/// A page of `layout`, `width` by `height`, one frame of samples from `rng`.
fn page(rng: &mut Rng, layout: Layout, width: u32, height: u32) -> Result<Page, String> {
    Ok(Page {
        width,
        height,
        layout,
        color_space: ColorSpace::Srgb,
        loop_count: 0,
        frames: vec![AnimFrame {
            delay_ms: 0,
            samples: ir_gen::samples(rng, width, height, layout)?,
        }],
    })
}

/// The height of a multi-strip page of `layout`: three full bands and a partial one at [`STRIP_WIDTH`].
fn strip_height(layout: Layout) -> Result<u32, String> {
    let band_rows = (BAND_BYTES / (u64::from(STRIP_WIDTH) * layout.bytes_per_pixel())).max(1);
    u32::try_from(3 * band_rows + 7).map_err(|e| format!("{e}"))
}

/// The documents of the identity check: for every layout, a one-page document of several strips and a three-page one,
/// and one document of [`CHAIN_PAGES`] one-pixel pages.
///
/// # Errors
///
/// A message when a generated page is not valid.
pub fn identity_documents() -> Result<Vec<Document>, String> {
    let mut rng = Rng::new(7);
    let mut documents = Vec::new();
    for layout in ir_gen::LAYOUTS {
        let tall = strip_height(layout)?;
        documents.push(Document {
            metadata: Vec::new(),
            pages: vec![page(&mut rng, layout, STRIP_WIDTH, tall)?],
        });
        documents.push(Document {
            metadata: Vec::new(),
            pages: vec![
                page(&mut rng, layout, 17, 9)?,
                page(&mut rng, layout, STRIP_WIDTH, tall)?,
                page(&mut rng, layout, 5, 300)?,
            ],
        });
    }
    let chain = (0..CHAIN_PAGES)
        .map(|_| page(&mut rng, Layout::Gray8, 1, 1))
        .collect::<Result<Vec<_>, _>>()?;
    documents.push(Document {
        metadata: Vec::new(),
        pages: chain,
    });
    Ok(documents)
}

/// A document of `count` pages of `layout`, each `width` by `height`, whose samples are noise. Noise does not compress, so
/// a Deflate page's held strips take its full size: the worst case of the compressed fraction `k_z` the measurement reads.
///
/// # Errors
///
/// A message when a page is not valid or its size does not fit the platform.
pub fn noise_document(
    layout: Layout,
    width: u32,
    height: u32,
    count: usize,
    seed: u64,
) -> Result<Document, String> {
    let mut rng = Rng::new(seed);
    let pixel = usize::try_from(layout.bytes_per_pixel()).map_err(|e| format!("{e}"))?;
    let samples_len =
        usize::try_from(u64::from(width) * u64::from(height)).map_err(|e| format!("{e}"))? * pixel;
    let pages = (0..count)
        .map(|_| {
            let samples = (0..samples_len).map(|_| rng.byte()).collect();
            Page {
                width,
                height,
                layout,
                color_space: ColorSpace::Srgb,
                loop_count: 0,
                frames: vec![AnimFrame {
                    delay_ms: 0,
                    samples,
                }],
            }
        })
        .collect();
    Ok(Document {
        metadata: Vec::new(),
        pages,
    })
}

/// The native writer's output for `stream` under the writer's default limits: the reference the module must reproduce.
///
/// # Errors
///
/// A message carrying the writer's status when it refuses the stream.
pub fn native_encode(stream: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    encode(
        EncoderOptions::new(false, false),
        WriterLimits::default(),
        |offset, buf: &mut [u8]| tiff::serve(stream, offset, buf),
        |bytes: &[u8]| {
            out.extend_from_slice(bytes);
            i64::try_from(bytes.len()).unwrap_or(-1)
        },
    )
    .map_err(|error| format!("the native writer refused: status {}", error.status()))?;
    Ok(out)
}
