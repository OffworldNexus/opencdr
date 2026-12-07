//! The PNG model's terms (ADR-0003 decisions 1 and 3, as the measured PNG model of #33): the decoder's memory and
//! fuel, the encoder's, the verifier's and the document's. Every formula is an [`Expr`]; its constants are the
//! generated measurement. The colour terms are absent: the PNG path does no colour management in 0.1.x.

use opencdr_core::Orientation;

use super::calibration::{Constant, RateTable};
use super::features::Feature;
use super::{Expr, Quantity, Scope, Tag, Term};

const DECODE_GLUE: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "glue and resampler accumulators at the output depth",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CDec),
        Expr::Product(&[
            Expr::Const(Constant::KAcc),
            Expr::Feature(Feature::BytesPerPixel),
            Expr::Feature(Feature::Width),
        ]),
    ]),
};

const DECODE_BAND: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "the output band of the largest page, at most BAND_BYTES",
    expr: Expr::Product(&[Expr::Const(Constant::KBand), Expr::Feature(Feature::Band)]),
};

const DECODE_INPUT_BAND: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "the input band the unfilter reads, at most BAND_BYTES",
    expr: Expr::Product(&[
        Expr::Const(Constant::KBandIn),
        Expr::Feature(Feature::BandIn),
    ]),
};

const DECODE_INPUT_ROWS: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "the input rows the unfilter keeps, per input column",
    expr: Expr::Product(&[
        Expr::Const(Constant::KIn),
        Expr::Feature(Feature::InBytesPerPixel),
        Expr::Feature(Feature::InWidth),
    ]),
};

const DECODE_ADAM7: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Frame,
    scope: Scope::LargestPage,
    reason: "Adam7 passes arrive out of row order, so the input's pixels are held",
    expr: Expr::Product(&[
        Expr::Feature(Feature::Interlaced),
        Expr::Const(Constant::KAdam),
        Expr::Feature(Feature::InBytesPerPixel),
        Expr::Feature(Feature::InPixels),
    ]),
};

const ORIENTATION: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Page,
    scope: Scope::LargestPage,
    reason: "orientations 3 to 8 need the fitted page before the first row",
    expr: Expr::Product(&[
        Expr::Feature(Feature::BytesPerPixel),
        Expr::Feature(Feature::Pixels),
    ]),
};

const ENCODE: Term = Term {
    quantity: Quantity::EncoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "rows stream to write through the in-house writer's row buffers and one zlib stream",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CEnc),
        Expr::Product(&[
            Expr::Const(Constant::KRow),
            Expr::Feature(Feature::BytesPerPixel),
            Expr::Feature(Feature::Width),
        ]),
        Expr::Product(&[Expr::Const(Constant::KEBand), Expr::Feature(Feature::Band)]),
    ]),
};

const VERIFIER: Term = Term {
    quantity: Quantity::VerifierMemory,
    tag: Tag::Band,
    scope: Scope::Document,
    reason: "the verifier module's fixed memory, measured on its VM",
    expr: Expr::Const(Constant::CVer),
};

const HOST_BUFFER: Term = Term {
    quantity: Quantity::HostBuffer,
    tag: Tag::Band,
    scope: Scope::Document,
    reason: "one host copy read by the verifier and the encoder (lockstep)",
    expr: Expr::Sum(&[Expr::Num(8), Expr::Num(opencdr_ir::BAND_BYTES)]),
};

const HOST_RESULT: Term = Term {
    quantity: Quantity::HostResult,
    tag: Tag::Frame,
    scope: Scope::Document,
    reason: "Disarmed.pages: one record per verified page",
    expr: Expr::Product(&[Expr::Num(12), Expr::Feature(Feature::Pages)]),
};

const IR_BYTES: Term = Term {
    quantity: Quantity::IrBytes,
    tag: Tag::Frame,
    scope: Scope::Document,
    reason: "Begin and End, one ImageHeader per page, FrameStart and Rows headers, samples",
    expr: Expr::Sum(&[
        Expr::Num(24),
        Expr::Feature(Feature::MetadataBytes),
        Expr::SumPages(&Expr::Sum(&[
            Expr::Num(36),
            Expr::Product(&[
                Expr::Feature(Feature::Frames),
                Expr::Sum(&[
                    Expr::Num(12),
                    Expr::Product(&[Expr::Num(8), Expr::Feature(Feature::Bands)]),
                    Expr::Product(&[
                        Expr::Feature(Feature::BytesPerPixel),
                        Expr::Feature(Feature::Pixels),
                    ]),
                ]),
            ]),
        ])),
    ]),
};

const FUEL_DECODE: Term = Term {
    quantity: Quantity::FuelDecode,
    tag: Tag::Frame,
    scope: Scope::Document,
    reason: "fixed work, per input row, per input pixel of every page, and per resized page",
    expr: Expr::Sum(&[
        Expr::Const(Constant::FZero),
        Expr::SumPages(&Expr::Sum(&[
            Expr::Product(&[
                Expr::Const(Constant::FRow),
                Expr::Feature(Feature::InHeight),
            ]),
            Expr::Product(&[
                Expr::Rate(RateTable::Decode),
                Expr::Feature(Feature::InPixels),
            ]),
            Expr::Product(&[
                Expr::Const(Constant::FFit),
                Expr::Feature(Feature::Fit),
                Expr::Feature(Feature::InPixels),
            ]),
            Expr::Product(&[
                Expr::Const(Constant::FAdam),
                Expr::Feature(Feature::Interlaced),
                Expr::Feature(Feature::InPixels),
            ]),
        ])),
    ]),
};

const FUEL_VERIFY: Term = Term {
    quantity: Quantity::FuelVerify,
    tag: Tag::Frame,
    scope: Scope::Document,
    reason: "a fixed cost per document: a fresh instance's first call runs the verifier's initialisers (the range trees, 589,588 fuel measured); a Rows frame costs nothing measurable (its constant fits to zero); the window is what the verifier reads, and samples are never parsed",
    expr: Expr::Sum(&[
        Expr::Const(Constant::VZero),
        Expr::Product(&[
            Expr::Const(Constant::VFrame),
            Expr::Feature(Feature::FramesIr),
        ]),
        Expr::Product(&[
            Expr::Const(Constant::VWindow),
            Expr::Feature(Feature::Window),
        ]),
    ]),
};

const FUEL_ENCODE: Term = Term {
    quantity: Quantity::FuelEncode,
    tag: Tag::Frame,
    scope: Scope::Document,
    reason: "measured per layout: encoder work per output row and per output pixel",
    expr: Expr::Sum(&[
        Expr::Const(Constant::EZero),
        Expr::SumPages(&Expr::Sum(&[
            Expr::Product(&[Expr::Const(Constant::ERow), Expr::Feature(Feature::Height)]),
            Expr::Product(&[
                Expr::Rate(RateTable::Encode),
                Expr::Feature(Feature::Pixels),
            ]),
        ])),
    ]),
};

/// The terms of every document, whatever the format.
pub(super) const DOCUMENT: [Term; 7] = [
    HOST_BUFFER,
    VERIFIER,
    HOST_RESULT,
    IR_BYTES,
    FUEL_DECODE,
    FUEL_VERIFY,
    FUEL_ENCODE,
];

/// The PNG model: the decoder's terms (the Adam7 term reads the `adam` feature, so it is zero for a non-interlaced
/// picture), the orientation term when the orientation needs the fitted page, the encoder's terms and the document's.
/// Every formula is unevaluated until a [`super::Calibration`] supplies its constants.
#[must_use]
pub fn png_model(orientation: Orientation) -> Vec<Term> {
    let mut terms = vec![
        DECODE_GLUE,
        DECODE_BAND,
        DECODE_INPUT_BAND,
        DECODE_INPUT_ROWS,
        DECODE_ADAM7,
    ];
    if orientation.needs_fitted_page() {
        terms.push(ORIENTATION);
    }
    terms.push(ENCODE);
    terms.extend_from_slice(&DOCUMENT);
    terms
}
