//! The PNG variant's terms (ADR-0003 decision 3) with the terms every decoder and every document
//! shares: glue, the resampler, the band buffer, conversions, the host buffer, the verifier, the
//! per-page results, the IR byte total and the fuel formulas (ADR-0003 decision 1). Each term's
//! formula is its expression; the text ADR-0003 writes is that expression rendered.

use opencdr_ir::BAND_BYTES;

use super::calibration::Constant;
use super::expr::{Expr, Feature};
use super::{Quantity, Scope, Tag, Term};
use opencdr_core::Orientation;

/// `1 MiB`: the ceiling ADR-0003 gives the verifier's fixed memory.
const VERIFIER_CEILING: u64 = 1_048_576;

/// The band count of a page's frame: `max(1, floor(BAND_BYTES / (W × C)))` rows per band.
const BAND_ROWS: Expr = Expr::Max(&[
    Expr::Num(1),
    Expr::FloorDiv(
        &Expr::Num(BAND_BYTES),
        &Expr::Product(&[
            Expr::Feature(Feature::Width),
            Expr::Feature(Feature::BytesPerPixel),
        ]),
    ),
]);

const GLUE: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "glue and resampler accumulators at the output depth",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CGlue),
        Expr::Product(&[
            Expr::Const(Constant::KAcc),
            Expr::Feature(Feature::BytesPerPixel),
            Expr::Feature(Feature::Width),
        ]),
    ]),
};

const BAND_BUFFER: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "the band of one Rows frame, at most 524,288 bytes (ADR-0002 decision 2)",
    expr: Expr::Num(BAND_BYTES),
};

const COLOUR: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "per-row colour transform; the component is a follow-up survey",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CColour),
        Expr::Product(&[
            Expr::Const(Constant::KColour),
            Expr::Feature(Feature::InWidth),
        ]),
    ]),
};

const CHANNELS: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "channel, depth and alpha conversion per output row, after resampling",
    expr: Expr::Product(&[
        Expr::Const(Constant::KChannel),
        Expr::Feature(Feature::BytesPerPixel),
        Expr::Feature(Feature::Width),
    ]),
};

const PNG_DECODE: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "unfilter needs two rows of the input",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CPng),
        Expr::Product(&[
            Expr::Num(2),
            Expr::Feature(Feature::InBytesPerPixel),
            Expr::Feature(Feature::InWidth),
        ]),
    ]),
};

const PNG_ADAM7: Term = Term {
    quantity: Quantity::DecoderMemory,
    tag: Tag::Frame,
    scope: Scope::LargestPage,
    reason: "Adam7 passes arrive out of row order, so the input's pixels are held",
    expr: Expr::Product(&[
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

const PNG_ENCODE: Term = Term {
    quantity: Quantity::EncoderMemory,
    tag: Tag::Band,
    scope: Scope::LargestPage,
    reason: "rows stream to write; the frame count is declared up front",
    expr: Expr::Sum(&[
        Expr::Const(Constant::CPngEncode),
        Expr::Product(&[
            Expr::Num(2),
            Expr::Feature(Feature::BytesPerPixel),
            Expr::Feature(Feature::Width),
        ]),
    ]),
};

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

const HOST_BUFFER: Term = Term {
    quantity: Quantity::HostBuffer,
    tag: Tag::Band,
    scope: Scope::Document,
    reason: "one host copy read by the verifier and the encoder (lockstep)",
    expr: Expr::Sum(&[Expr::Num(8), Expr::Num(BAND_BYTES)]),
};

const VERIFIER: Term = Term {
    quantity: Quantity::VerifierMemory,
    tag: Tag::Band,
    scope: Scope::Document,
    reason: "the verifier's fixed window and state (ADR-0003 decision 3): a ceiling, not a measure",
    expr: Expr::Num(VERIFIER_CEILING),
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
                    Expr::Product(&[
                        Expr::Num(8),
                        Expr::CeilDiv(&Expr::Feature(Feature::Height), &BAND_ROWS),
                    ]),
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
    reason: "fixed work, per input byte, per input pixel and per output pixel of every frame",
    expr: Expr::Sum(&[
        Expr::Const(Constant::F0),
        Expr::Product(&[
            Expr::Const(Constant::FInputByte),
            Expr::Feature(Feature::InputBytes),
        ]),
        Expr::SumPages(&Expr::Sum(&[
            Expr::Product(&[
                Expr::Const(Constant::FInPixel),
                Expr::Feature(Feature::InPixels),
            ]),
            Expr::Product(&[
                Expr::Sum(&[
                    Expr::Const(Constant::FOutPixel),
                    Expr::Const(Constant::FConvert),
                ]),
                Expr::Feature(Feature::Frames),
                Expr::Feature(Feature::Pixels),
            ]),
        ])),
    ]),
};

const FUEL_VERIFY: Term = Term {
    quantity: Quantity::FuelVerify,
    tag: Tag::Frame,
    scope: Scope::Document,
    reason: "a Rows frame costs its header: samples are never parsed",
    expr: Expr::Sum(&[
        Expr::Const(Constant::V0),
        Expr::Product(&[
            Expr::Const(Constant::VFrame),
            Expr::SumPages(&Expr::Feature(Feature::Frames)),
        ]),
        Expr::Product(&[
            Expr::Const(Constant::VControlByte),
            Expr::Feature(Feature::ControlBytes),
        ]),
    ]),
};

const FUEL_ENCODE: Term = Term {
    quantity: Quantity::FuelEncode,
    tag: Tag::Frame,
    scope: Scope::Document,
    reason: "measured per layout: one unit of encoder work per output pixel",
    expr: Expr::Sum(&[
        Expr::Const(Constant::E0),
        Expr::Product(&[
            Expr::Const(Constant::EPixel),
            Expr::SumPages(&Expr::Product(&[
                Expr::Feature(Feature::Frames),
                Expr::Feature(Feature::Pixels),
            ])),
        ]),
    ]),
};

/// The terms every decoder shares.
const DECODER_COMMON: &[Term] = &[GLUE, BAND_BUFFER, COLOUR, CHANNELS];

/// The terms every document shares, whatever the format.
const DOCUMENT: &[Term] = &[
    HOST_BUFFER,
    VERIFIER,
    HOST_RESULT,
    IR_BYTES,
    FUEL_DECODE,
    FUEL_VERIFY,
    FUEL_ENCODE,
];

/// The PNG model: the common decoder terms, the PNG decoder (plus the Adam7 term when the input is
/// interlaced), the orientation term when the orientation needs the fitted page, the PNG encoder
/// and the document terms. Every formula is unevaluated until a [`super::Calibration`] supplies
/// its constants.
#[must_use]
pub fn png_model(interlaced: bool, orientation: Orientation) -> Vec<Term> {
    let capacity = DECODER_COMMON
        .len()
        .saturating_add(DOCUMENT.len())
        .saturating_add(4);
    let mut terms = Vec::with_capacity(capacity);
    terms.extend_from_slice(DECODER_COMMON);
    terms.push(PNG_DECODE);
    if interlaced {
        terms.push(PNG_ADAM7);
    }
    if orientation.needs_fitted_page() {
        terms.push(ORIENTATION);
    }
    terms.push(PNG_ENCODE);
    terms.extend_from_slice(DOCUMENT);
    terms
}

/// The TIFF output's model: the in-house writer's encoder term, then the terms every document shares. The output is a
/// classic little-endian TIFF written from the verified IR, so no decoder term applies to it. The page-count term of
/// earlier drafts (`k_pg × N`) is dropped: nothing is kept across pages (ADR-0003 decision 3). Every formula is
/// unevaluated until a [`super::Calibration`] supplies its constants.
#[must_use]
pub fn tiff_encode_model() -> Vec<Term> {
    let mut terms = Vec::with_capacity(DOCUMENT.len().saturating_add(1));
    terms.push(TIFF_ENCODE);
    terms.extend_from_slice(DOCUMENT);
    terms
}
