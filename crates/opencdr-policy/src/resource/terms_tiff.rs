//! The TIFF output's terms (ADR-0003 decision 3): the in-house writer's encoder term, then the terms every document
//! shares. The output is a classic little-endian TIFF written from the verified IR, so no decoder term applies to it.
//! Every formula is an [`Expr`]; its constants are unmeasured until a TIFF ladder fits them (no measurement exists yet).

use super::calibration::Constant;
use super::features::{BAND_ROWS, Feature};
use super::terms_png::DOCUMENT;
use super::{Expr, Quantity, Scope, Tag, Term};

/// The in-house TIFF writer (ADR-0003 decision 3): one strip per IR band, each compressed on its own, so the memory is two
/// strips' worth of rows plus the Deflate state. The output cannot seek, so a page's IFD (which names its strip byte
/// counts) comes before its strips, and the page's compressed strips and eight bytes per strip are held until the page
/// ends. Nothing is kept across pages, so the term is per page and the largest page's sum is taken.
const TIFF_ENCODE: Term = Term {
    quantity: Quantity::EncoderMemory,
    tag: Tag::Frame,
    scope: Scope::LargestPage,
    reason: "strips of one IR band, each compressed on its own; a page's IFD and compressed strips are held until the page ends",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CTiffEncode),
        Expr::Product(&[
            Expr::Const(Constant::KTiffEncode),
            Expr::Feature(Feature::BytesPerPixel),
            Expr::Feature(Feature::Width),
        ]),
        Expr::Product(&[
            Expr::Const(Constant::KZ),
            Expr::Feature(Feature::BytesPerPixel),
            Expr::Feature(Feature::Pixels),
        ]),
        Expr::Product(&[
            Expr::Num(8),
            Expr::CeilDiv(&Expr::Feature(Feature::Height), &BAND_ROWS),
        ]),
    ]),
};

/// The TIFF output's model: the in-house writer's encoder term, then the terms every document shares. The page-count term
/// of earlier drafts (`k_pg × N`) is dropped: nothing is kept across pages (ADR-0003 decision 3). Every formula is
/// unevaluated until a [`super::Calibration`] supplies its constants.
#[must_use]
pub fn tiff_encode_model() -> Vec<Term> {
    let mut terms = Vec::with_capacity(DOCUMENT.len().saturating_add(1));
    terms.push(TIFF_ENCODE);
    terms.extend_from_slice(&DOCUMENT);
    terms
}
