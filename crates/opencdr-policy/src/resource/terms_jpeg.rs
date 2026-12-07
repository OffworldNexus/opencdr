//! The baseline JPEG output's term (ADR-0003 decision 3): the encoder's memory is one MCU row of the picture, so it scales with
//! the width and never with the height. Every formula is an [`Expr`]; its constants come only from the measurement
//! ([`super::Calibration::jpeg`]).

use super::calibration::Constant;
use super::features::Feature;
use super::terms_png::DOCUMENT;
use super::{Expr, Quantity, Scope, Tag, Term};

/// The baseline JPEG encoder (`jpeg-encoder` 0.7.1, ADR-0002 decision 7): the three component rows of one MCU row, written as
/// it is encoded. It writes no output buffer of its own: the host's write import takes each block.
const JPEG_ENCODE: Term = Term {
    quantity: Quantity::EncoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "one MCU row of the component buffers (sixteen rows at 4:2:0), written as it is encoded; the height is never held",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CJpegEncode),
        Expr::Product(&[
            Expr::Const(Constant::KJpegEncode),
            Expr::Feature(Feature::Width),
        ]),
    ]),
};

/// The baseline JPEG output's model: its encoder term, then the terms every document shares. Nothing is kept across pages,
/// so the term is per page and the largest page's sum is taken.
#[must_use]
pub fn jpeg_encode_model() -> Vec<Term> {
    let mut terms = Vec::with_capacity(DOCUMENT.len().saturating_add(1));
    terms.push(JPEG_ENCODE);
    terms.extend_from_slice(&DOCUMENT);
    terms
}
