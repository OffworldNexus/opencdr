//! The layout cross at 128 × 128 (issue #33): every input layout against every output request the PNG output holds.
//! Each pair is two rows: stored noise (the encode reference) and the decode reference deflated (`DECODE_REFERENCE`,
//! in its writer). The policy holds every request here (PNG takes all four channel sets at 8 and 16 bits, and `auto`
//! at both), so none is skipped.

use opencdr_policy::{BitDepth, Channels};

use super::{
    Case, DECODE_REFERENCE, ENCODE_REFERENCE, InputLayout, channels_name, reference_writer,
};

/// The input layouts of the cross: the eight non-sub-byte layouts.
const INPUTS: [InputLayout; 8] = [
    InputLayout::Gray8,
    InputLayout::GrayAlpha8,
    InputLayout::Rgb8,
    InputLayout::Rgba8,
    InputLayout::Rgb16,
    InputLayout::Rgba16,
    InputLayout::Gray16,
    InputLayout::GrayAlpha16,
];

/// The output requests of the cross: gray, gray-alpha, rgb and rgba at 8 and at 16 bits, then `auto` at 8 and at 16.
const OUTPUTS: [(Channels, BitDepth); 10] = [
    (Channels::Gray, BitDepth::Eight),
    (Channels::Gray, BitDepth::Sixteen),
    (Channels::GrayAlpha, BitDepth::Eight),
    (Channels::GrayAlpha, BitDepth::Sixteen),
    (Channels::Rgb, BitDepth::Eight),
    (Channels::Rgb, BitDepth::Sixteen),
    (Channels::Rgba, BitDepth::Eight),
    (Channels::Rgba, BitDepth::Sixteen),
    (Channels::Auto, BitDepth::Eight),
    (Channels::Auto, BitDepth::Sixteen),
];

/// The cross rows, input by input and output by output: for each pair a stored noise row, named
/// `cross-128x128-<in>-to-<channels>-<depth>-noise`, and the reference row, named `…-<reference>-z`. Eighty pairs make
/// 160 rows.
#[must_use]
pub fn rows() -> Vec<Case> {
    let mut rows = Vec::new();
    for layout in INPUTS {
        for (channels, depth) in OUTPUTS {
            let stem = format!(
                "cross-128x128-{}-to-{}-{}",
                layout.name(),
                channels_name(channels),
                depth.bits()
            );
            rows.push(
                Case::new("cross", (128, 128), layout, ENCODE_REFERENCE)
                    .out(channels, depth)
                    .named(format!("{stem}-{}", ENCODE_REFERENCE.name())),
            );
            rows.push(
                Case::new("cross", (128, 128), layout, DECODE_REFERENCE)
                    .deflate(reference_writer(DECODE_REFERENCE, false))
                    .out(channels, depth)
                    .named(format!("{stem}-{}-z", DECODE_REFERENCE.name())),
            );
        }
    }
    rows
}
