//! The rows of the PNG size ladder: the shapes, contents, layouts, channels and depths each row is built from, in the order
//! the example prints them. Every row is a real file.

use opencdr_policy::{BitDepth, Channels};

use super::case::{Case, DECODE_REFERENCE, ENCODE_REFERENCE, Writer, reference_writer, writer_of};
use super::content::{Content, Filter};
use super::cross;
use super::layout::InputLayout;
/// A deflated decode-reference row of `kind` at `size` and `layout`, in the reference content's writer.
fn reference(kind: &str, size: (u32, u32), layout: InputLayout) -> Case {
    Case::new(kind, size, layout, DECODE_REFERENCE)
        .deflate(reference_writer(DECODE_REFERENCE, false))
}

/// A stored encode-reference row of `kind` at `size` and `layout`.
fn encode_reference(kind: &str, size: (u32, u32), layout: InputLayout) -> Case {
    Case::new(kind, size, layout, ENCODE_REFERENCE)
}

/// The PNG size ladder, in the order the example prints it. Every row is a real file.
///
/// Each shape carries its encode reference (`ENCODE_REFERENCE`, stored) and its decode reference (`DECODE_REFERENCE`,
/// deflated in its writer). At 1024 and 4096 square the noise rows stay with `ref_encode` false, and the other
/// contents are kept as rows with both flags false, so the spread stays visible. The 1024 candidates for the encode
/// reference are stored files, and three stored rows (lit4, lit16, text) check that the encoder's cost does not depend on
/// how a file is compressed.
#[must_use]
pub fn png_ladder() -> Vec<Case> {
    use Content::{Checker, Flat, Gradient, Lit4, Lit16, Noise, Stripes, Text};
    use InputLayout::{GrayAlpha8, Rgb8, Rgb16, Rgba8, Rgba16};
    let mut ladder = vec![
        // The size ladder, RGBA8: the encode reference stored at every size, and noise kept at 1024 and 4096.
        encode_reference("size", (8, 8), Rgba8),
        reference("size", (8, 8), Rgba8),
        encode_reference("size", (64, 64), Rgba8),
        reference("size", (64, 64), Rgba8),
        Case::new("size", (1024, 1024), Rgba8, Noise),
        Case::new("size", (1024, 1024), Rgba8, Noise).compressed(),
        encode_reference("size", (1024, 1024), Rgba8),
        Case::new("size", (1024, 1024), Rgba8, Gradient),
        reference("size", (1024, 1024), Rgba8),
        encode_reference("size", (4000, 3000), Rgba8),
        reference("size", (4000, 3000), Rgba8),
        Case::new("size", (4096, 4096), Rgba8, Noise),
        Case::new("size", (4096, 4096), Rgba8, Noise).compressed(),
        encode_reference("size", (4096, 4096), Rgba8),
        reference("size", (4096, 4096), Rgba8),
        // Flat content, as before: stored at 64 and 4096, deflated at 1024 and 4096.
        Case::new("size", (64, 64), Rgba8, Flat),
        Case::new("size", (4096, 4096), Rgba8, Flat),
        Case::new("size", (1024, 1024), Rgba8, Flat).compressed(),
        Case::new("size", (4096, 4096), Rgba8, Flat).compressed(),
        // Doubling pairs at 1024: the height doubles, then the width.
        encode_reference("pair", (1024, 2048), Rgba8),
        encode_reference("pair", (2048, 1024), Rgba8),
        reference("pair", (1024, 2048), Rgba8),
        reference("pair", (2048, 1024), Rgba8),
        Case::new("pair", (1024, 2048), Rgba8, Flat).compressed(),
        Case::new("pair", (2048, 1024), Rgba8, Flat).compressed(),
    ];
    // Very wide and very tall: the encode reference, the decode reference, and flat deflated.
    for (width, height) in [(65_535, 16), (16_384, 64), (16, 65_535), (64, 16_384)] {
        let kind = if width > height { "wide" } else { "tall" };
        ladder.push(encode_reference(kind, (width, height), Rgba8));
        ladder.push(reference(kind, (width, height), Rgba8));
        ladder.push(Case::new(kind, (width, height), Rgba8, Flat).compressed());
    }
    // Adam7 at three sizes: the encode reference (stored) and the decode reference (deflated by miniz, which writes
    // interlaced files). The whole frame is held, so these rows carry the documented frame term.
    for side in [256, 1024, 2048] {
        ladder.push(encode_reference("adam7", (side, side), Rgba8).adam7());
        ladder.push(
            Case::new("adam7", (side, side), Rgba8, DECODE_REFERENCE)
                .adam7()
                .deflate(reference_writer(DECODE_REFERENCE, true)),
        );
    }
    // Downscales: a page fitted into a box, with the source far larger than the box.
    ladder.push(encode_reference("fit", (4096, 4096), Rgba8).boxed((1024, 1024)));
    ladder.push(reference("fit", (4096, 4096), Rgba8).boxed((1024, 1024)));
    ladder.push(encode_reference("fit", (4000, 3000), Rgba8).boxed((800, 600)));
    ladder.push(reference("fit", (4000, 3000), Rgba8).boxed((800, 600)));
    // Every input layout at 256 × 256: the encode reference, and the decode reference.
    for layout in [
        InputLayout::Gray8,
        GrayAlpha8,
        Rgb8,
        Rgba8,
        Rgb16,
        Rgba16,
        InputLayout::Gray16,
        InputLayout::GrayAlpha16,
    ] {
        ladder.push(encode_reference("layout", (256, 256), layout));
        ladder.push(reference("layout", (256, 256), layout));
    }
    // Every output channel and depth, from RGBA8 at 256 × 256: the encode reference, and the decode reference.
    for channels in [
        Channels::Auto,
        Channels::Gray,
        Channels::GrayAlpha,
        Channels::Rgb,
        Channels::Rgba,
    ] {
        for depth in [BitDepth::Eight, BitDepth::Sixteen] {
            ladder.push(encode_reference("out", (256, 256), Rgba8).out(channels, depth));
            ladder.push(reference("out", (256, 256), Rgba8).out(channels, depth));
        }
    }
    // The 1024 × 1024 layouts with `auto` output at 8 and at 16 bits: the decode reference and the encode reference.
    for depth in [BitDepth::Eight, BitDepth::Sixteen] {
        for layout in [InputLayout::Gray8, Rgb8, Rgba16] {
            ladder.push(reference("layout", (1024, 1024), layout).out(Channels::Auto, depth));
            ladder
                .push(encode_reference("layout", (1024, 1024), layout).out(Channels::Auto, depth));
        }
    }
    // Two shapes that are not squares, RGBA8: the encode reference and the decode reference.
    ladder.push(encode_reference("shape", (4096, 256), Rgba8));
    ladder.push(reference("shape", (4096, 256), Rgba8));
    ladder.push(encode_reference("shape", (256, 4096), Rgba8));
    ladder.push(reference("shape", (256, 4096), Rgba8));
    // The two sub-byte greys, packed and deflated by the `png` crate; the decoder expands them to eight-bit grey.
    for layout in [InputLayout::Gray1, InputLayout::Gray4] {
        ladder.push(
            Case::new("lowdepth", (256, 256), layout, Gradient)
                .compressed()
                .named(format!("lowdepth-256x256-{}-z", layout.name())),
        );
    }
    // The contents other than the references, at 1024 and 4096 square, each in its own writer.
    for size in [(1024, 1024), (4096, 4096)] {
        for content in [Gradient, Text, Lit4, Lit16, Content::Flit(Filter::None)] {
            if content != DECODE_REFERENCE {
                ladder.push(Case::new("content", size, Rgba8, content).deflate(writer_of(content)));
            }
        }
    }
    // The filtered literal rows, at 1024 square only: each filter type on every row, and the cycling mix.
    for filter in [
        Filter::Sub,
        Filter::Up,
        Filter::Average,
        Filter::Paeth,
        Filter::Mix,
    ] {
        let content = Content::Flit(filter);
        if content != DECODE_REFERENCE {
            ladder.push(
                Case::new("content", (1024, 1024), Rgba8, content).deflate(writer_of(content)),
            );
        }
    }
    // Paeth on the other layouts at 1024: the filter's cost depends on the bytes per pixel.
    for layout in [InputLayout::Gray8, InputLayout::Rgb16] {
        ladder.push(
            Case::new(
                "content",
                (1024, 1024),
                layout,
                Content::Flit(Filter::Paeth),
            )
            .deflate(writer_of(Content::Flit(Filter::Paeth))),
        );
    }
    for content in [Checker, Stripes] {
        ladder.push(Case::new("content", (1024, 1024), Rgba8, content).compressed());
    }
    // The encoder candidates at 1024 square, stored: each uniform alphabet, the periodic patterns, and text, plus the
    // stored forms of lit4, lit16 and text that check the encoder does not see the compression.
    for content in [
        Content::Alpha2,
        Content::Alpha3,
        Lit4,
        Content::Alpha6,
        Content::Alpha8,
        Lit16,
        Content::Period3,
        Content::Period17,
        Text,
    ] {
        if content != ENCODE_REFERENCE {
            ladder.push(Case::new("content", (1024, 1024), Rgba8, content));
        }
    }
    // The encoder at gray8 and rgb16, 1024 square, `auto` output at 8 bits: noise, and the encode reference (stored).
    for layout in [InputLayout::Gray8, InputLayout::Rgb16] {
        ladder.push(Case::new("content", (1024, 1024), layout, Noise));
        ladder.push(Case::new("content", (1024, 1024), layout, ENCODE_REFERENCE));
    }
    // Writer controls at 1024: gradient and text through the miniz writer, the same writer the lit rows use.
    for content in [Gradient, Text] {
        ladder.push(
            Case::new("control", (1024, 1024), Rgba8, content)
                .deflate(Writer::Miniz)
                .named(format!(
                    "control-1024x1024-rgba8-{}-miniz-z",
                    content.name()
                )),
        );
    }
    ladder.extend(cross::rows());
    ladder
}
