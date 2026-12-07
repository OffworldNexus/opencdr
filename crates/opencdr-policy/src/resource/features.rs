//! The features a formula may name (ADR-0003 decision 1). A base feature is read from the document or a page. A
//! derived feature is an expression over others and renders by its symbol, so a page shows `band`, not its
//! arithmetic; the evaluator computes it from its definition here.

use opencdr_ir::{BAND_BYTES, Layout};

use super::expr::{Env, Expr, ModelError, eval};

/// A feature of the document or of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// `B`: the input file's bytes.
    InputBytes,
    /// `N`: the pages of the document.
    Pages,
    /// `M`: the metadata frame bytes.
    MetadataBytes,
    /// `b_in`: the input's bytes per pixel, from its layout (sub-byte greys are decoded as eight-bit grey: 1).
    InBytesPerPixel,
    /// `C`: the output's bytes per pixel, from its layout.
    BytesPerPixel,
    /// `adam`: 1 when the input is Adam7-interlaced, else 0.
    Interlaced,
    /// `W_in`: a page's oriented input width.
    InWidth,
    /// `H_in`: a page's oriented input height.
    InHeight,
    /// `W`: a page's fitted width.
    Width,
    /// `H`: a page's fitted height.
    Height,
    /// `F`: a page's frames.
    Frames,
    /// `fit`: 1 when the page was resized to its box, that is when `(W_in, H_in)` differs from `(W, H)`, else 0.
    Fit,
    /// `P_in`: a page's oriented input pixels, `W_in × H_in`.
    InPixels,
    /// `P`: a page's fitted pixels, `W × H`.
    Pixels,
    /// `band_rows`: rows per band of a page's output, `max(1, floor(BAND_BYTES / (W × C)))`.
    BandRows,
    /// `bands`: bands in a page's output, `ceil(H / band_rows)`.
    Bands,
    /// `band`: bytes of a page's largest output band, `min(H, band_rows) × W × C`.
    Band,
    /// `band_in`: bytes of a page's input band, `min(H_in, max(1, floor(BAND_BYTES / (b_in × W_in)))) × b_in × W_in`.
    BandIn,
    /// `frames_ir`: the IR frames of the document, `2 + Σ_p (2 + bands_p)`: `Begin` and `End`, then per page its
    /// `ImageHeader`, its `FrameStart` and one `Rows` per band.
    FramesIr,
    /// `window`: the bytes the verifier reads, `24 + Σ_p (48 + bands_p × min(4096, 8 + band_p))`: an upper bound,
    /// since the last band is shorter than `band`.
    Window,
}

impl Feature {
    /// The symbol of this feature in the model.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::InputBytes => "B",
            Self::Pages => "N",
            Self::MetadataBytes => "M",
            Self::InBytesPerPixel => "b_in",
            Self::BytesPerPixel => "C",
            Self::Interlaced => "adam",
            Self::InWidth => "W_in",
            Self::InHeight => "H_in",
            Self::Width => "W",
            Self::Height => "H",
            Self::Frames => "F",
            Self::Fit => "fit",
            Self::InPixels => "P_in",
            Self::Pixels => "P",
            Self::BandRows => "band_rows",
            Self::Bands => "bands",
            Self::Band => "band",
            Self::BandIn => "band_in",
            Self::FramesIr => "frames_ir",
            Self::Window => "window",
        }
    }

    /// The expression a derived feature stands for; `None` for a base feature read from the document or a page.
    #[must_use]
    pub const fn definition(self) -> Option<Expr> {
        match self {
            Self::BandRows => Some(BAND_ROWS),
            Self::Bands => Some(BANDS),
            Self::Band => Some(BAND),
            Self::BandIn => Some(BAND_IN),
            Self::InPixels => Some(IN_PIXELS),
            Self::Pixels => Some(PIXELS),
            Self::FramesIr => Some(FRAMES_IR),
            Self::Window => Some(WINDOW),
            _ => None,
        }
    }
}

pub(super) const BAND_ROWS: Expr = Expr::Max(&[
    Expr::Num(1),
    Expr::FloorDiv(
        &Expr::Num(BAND_BYTES),
        &Expr::Product(&[
            Expr::Feature(Feature::Width),
            Expr::Feature(Feature::BytesPerPixel),
        ]),
    ),
]);

const BANDS: Expr = Expr::CeilDiv(
    &Expr::Feature(Feature::Height),
    &Expr::Feature(Feature::BandRows),
);

const BAND: Expr = Expr::Product(&[
    Expr::Min(&[
        Expr::Feature(Feature::Height),
        Expr::Feature(Feature::BandRows),
    ]),
    Expr::Feature(Feature::Width),
    Expr::Feature(Feature::BytesPerPixel),
]);

const BAND_IN: Expr = Expr::Product(&[
    Expr::Min(&[
        Expr::Feature(Feature::InHeight),
        Expr::Max(&[
            Expr::Num(1),
            Expr::FloorDiv(
                &Expr::Num(BAND_BYTES),
                &Expr::Product(&[
                    Expr::Feature(Feature::InBytesPerPixel),
                    Expr::Feature(Feature::InWidth),
                ]),
            ),
        ]),
    ]),
    Expr::Feature(Feature::InBytesPerPixel),
    Expr::Feature(Feature::InWidth),
]);

const IN_PIXELS: Expr = Expr::Product(&[
    Expr::Feature(Feature::InWidth),
    Expr::Feature(Feature::InHeight),
]);

const PIXELS: Expr = Expr::Product(&[
    Expr::Feature(Feature::Width),
    Expr::Feature(Feature::Height),
]);

const FRAMES_IR: Expr = Expr::Sum(&[
    Expr::Num(2),
    Expr::SumPages(&Expr::Sum(&[Expr::Num(2), Expr::Feature(Feature::Bands)])),
]);

const WINDOW: Expr = Expr::Sum(&[
    Expr::Num(24),
    Expr::SumPages(&Expr::Sum(&[
        Expr::Num(48),
        Expr::Product(&[
            Expr::Feature(Feature::Bands),
            Expr::Min(&[
                Expr::Num(4096),
                Expr::Sum(&[Expr::Num(8), Expr::Feature(Feature::Band)]),
            ]),
        ]),
    ])),
]);

/// The features of one page: its oriented input size, its fitted output size and its frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageFeatures {
    /// Oriented input width.
    pub in_width: u32,
    /// Oriented input height.
    pub in_height: u32,
    /// Fitted output width.
    pub width: u32,
    /// Fitted output height.
    pub height: u32,
    /// Frames in the page.
    pub frames: u32,
}

/// The features of a document: its sizes, its layouts and its pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocFeatures {
    /// `B`: the input file's bytes.
    pub input_bytes: u64,
    /// `M`: the metadata frame bytes.
    pub metadata_bytes: u64,
    /// The layout the decoder reads the input as (sub-byte greys are `Gray8`).
    pub in_layout: Layout,
    /// The layout the encoder writes.
    pub out_layout: Layout,
    /// Whether the input is Adam7-interlaced.
    pub interlaced: bool,
    /// One entry per page, in order.
    pub pages: Vec<PageFeatures>,
}

/// The value of `feature` in `env`, on `page` when it is a page feature.
///
/// # Errors
///
/// [`ModelError::NoPage`] for a page feature asked outside a page, and whatever a derived definition raises.
pub fn feature_value(
    feature: Feature,
    env: &Env<'_>,
    page: Option<&PageFeatures>,
) -> Result<u64, ModelError> {
    if let Some(definition) = feature.definition() {
        return eval(&definition, env, page);
    }
    if let Some(value) = document_value(feature, env.doc) {
        return Ok(value);
    }
    let page = page.ok_or(ModelError::NoPage)?;
    page_value(feature, page)
}

fn document_value(feature: Feature, doc: &DocFeatures) -> Option<u64> {
    Some(match feature {
        Feature::InputBytes => doc.input_bytes,
        Feature::Pages => u64::try_from(doc.pages.len()).unwrap_or(u64::MAX),
        Feature::MetadataBytes => doc.metadata_bytes,
        Feature::InBytesPerPixel => doc.in_layout.bytes_per_pixel(),
        Feature::BytesPerPixel => doc.out_layout.bytes_per_pixel(),
        Feature::Interlaced => u64::from(doc.interlaced),
        _ => return None,
    })
}

fn page_value(feature: Feature, page: &PageFeatures) -> Result<u64, ModelError> {
    Ok(match feature {
        Feature::InWidth => u64::from(page.in_width),
        Feature::InHeight => u64::from(page.in_height),
        Feature::Width => u64::from(page.width),
        Feature::Height => u64::from(page.height),
        Feature::Frames => u64::from(page.frames),
        Feature::Fit => u64::from(page.in_width != page.width || page.in_height != page.height),
        _ => return Err(ModelError::NoPage),
    })
}
