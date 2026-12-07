//! One row of the PNG size ladder: its input picture, how its PNG file is written, and the policy it is disarmed under.
//! The reference contents, their stream writers and the names a row prints are here too, since a row's flags depend on
//! them.

use std::time::Duration;

use opencdr_policy::{BitDepth, Channels, Format, Kind, Oversize, Policy};
use opencdr_testkit::{png, pngs};

use super::content::{self, Content, Filter};
use super::layout::InputLayout;
/// The byte cap of the input, the IR and the output of every row: above the largest row (4096 × 4096 RGBA8).
const CAP_BYTES: u64 = 1 << 30;
/// The memory cap of each VM of every row. Far above what any row uses; the measured figures are the usage.
const MEMORY_BYTES: u64 = 1 << 30;
/// The fuel cap of each VM of every row: far above the largest row's measured fuel.
const FUEL_UNITS: u64 = 1 << 40;
/// The wall-clock backstop of every row: generous, so no row is refused for time.
const MAX_TIME_SECS: u64 = 300;

/// The decode reference: literal-dense fixed-Huffman deflate with the paeth filter on every row (pass 1e: 1151.8 units
/// per input pixel at rgba8 1024, against 854.0 with no filter and 903.9 for the png crate's adaptive text rows). Its
/// rows, in its reference writer, carry `ref_decode` at every size.
pub const DECODE_REFERENCE: Content = Content::Flit(Filter::Paeth);

/// The encode reference: the content whose stored file costs the encoder the most per output pixel at rgba8 1024 (pass
/// 1f: alpha8 12,608.9 units per pixel, alpha4 11,385.5, alpha3 10,189.9, lit16 9,000.7, alpha2 8,273.8, period17
/// 4,574.5, alpha6 6,279.2, noise 5,255.8, period3 3,759.2). Its stored rows carry `ref_encode` at every size. The
/// encoder never sees how its input was compressed, so only stored rows of this content are references.
pub const ENCODE_REFERENCE: Content = Content::Alpha8;

/// The stream writer of a deflated row. Every writer emits scanlines (or the Adam7 passes) and wraps them in a zlib
/// stream; they differ only in the deflate stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Writer {
    /// The `png` crate's own writer (flate2, adaptive filters). It cannot write an interlaced file.
    Png,
    /// Filter-0 scanlines (or the content's filter) deflated by `miniz_oxide` at level 6.
    Miniz,
    /// Filter-0 scanlines (or the content's filter) in a hand-built fixed-Huffman stream of literals only.
    Fixed,
}

impl Writer {
    /// The writer's name, as a row prints it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Miniz => "miniz",
            Self::Fixed => "fixed",
        }
    }
}

/// The writer a content's deflated rows use.
#[must_use]
pub const fn writer_of(content: Content) -> Writer {
    match content {
        Content::Lit4 | Content::Lit16 => Writer::Miniz,
        Content::Flit(_) => Writer::Fixed,
        _ => Writer::Png,
    }
}

/// The writer of the reference rows of `content`: its own writer, except that the `png` crate cannot write an
/// interlaced file, so an interlaced reference is deflated by `miniz_oxide`.
#[must_use]
pub const fn reference_writer(content: Content, interlaced: bool) -> Writer {
    match (writer_of(content), interlaced) {
        (Writer::Png, true) => Writer::Miniz,
        (writer, _) => writer,
    }
}

/// One row of the ladder: an input picture, how its PNG is written, and the policy it is disarmed under.
#[derive(Debug, Clone)]
pub struct Case {
    /// The row's name, unique and made of ASCII letters, digits and `-x`, so it prints without escaping.
    pub name: String,
    /// The input width in pixels.
    pub width: u32,
    /// The input height in pixels.
    pub height: u32,
    /// The input's colour type and bit depth.
    pub layout: InputLayout,
    /// Whether the file is Adam7-interlaced.
    pub interlaced: bool,
    /// Whether the IDAT stream is deflated (`true`) or stored blocks (`false`).
    pub compressed: bool,
    /// The stream writer of a deflated row (`Png` for a stored one, where it is unused).
    pub writer: Writer,
    /// What the samples are.
    pub content: Content,
    /// The output's channels (`auto` keeps alpha when the source has it, else RGB).
    pub out_channels: Channels,
    /// The output's bit depth.
    pub out_depth: BitDepth,
    /// The box each page is fitted to; `None` for no box, which the format's own limit bounds.
    pub max_box: Option<(u32, u32)>,
}

impl Case {
    /// A stored, non-interlaced row of `layout` at `width × height`, with `auto` output at eight bits and no box. The
    /// name is `kind`, the size, the layout and the content; the modifiers below append their own parts.
    #[must_use]
    pub fn new(
        kind: &str,
        (width, height): (u32, u32),
        layout: InputLayout,
        content: Content,
    ) -> Self {
        let (layout_name, content_name) = (layout.name(), content.name());
        Self {
            name: format!("{kind}-{width}x{height}-{layout_name}-{content_name}"),
            width,
            height,
            layout,
            interlaced: false,
            compressed: false,
            writer: Writer::Png,
            content,
            out_channels: Channels::Auto,
            out_depth: BitDepth::Eight,
            max_box: None,
        }
    }

    /// Whether the row is the decode reference: the reference content, deflated in its reference writer, at a depth
    /// the sub-byte rows do not have.
    #[must_use]
    pub fn ref_decode(&self) -> bool {
        self.content == DECODE_REFERENCE
            && self.compressed
            && !self.layout.sub_byte()
            && self.writer == reference_writer(DECODE_REFERENCE, self.interlaced)
    }

    /// Whether the row is the encode reference: the encode reference content, stored, and not resized to its box. The
    /// encoder's cost depends on the decoded samples, not on how the input was compressed; a stored file keeps the
    /// reference to one form. A resized page's averaged pixels lose the reference content, so such a row is bounded
    /// from above only.
    #[must_use]
    pub fn ref_encode(&self) -> bool {
        self.content == ENCODE_REFERENCE && !self.compressed && !self.resized()
    }

    /// Whether the page is resized to its box: over a side of the box, or over the box's pixel count (a box sets that
    /// cap to its own area, as the policy does).
    #[must_use]
    pub fn resized(&self) -> bool {
        self.max_box.is_some_and(|(box_width, box_height)| {
            self.width > box_width
                || self.height > box_height
                || u64::from(self.width) * u64::from(self.height)
                    > u64::from(box_width) * u64::from(box_height)
        })
    }

    /// The writer's name for a row: `stored` for a stored file, else the deflate writer's name.
    #[must_use]
    pub fn writer_name(&self) -> &'static str {
        if self.compressed {
            self.writer.name()
        } else {
            "stored"
        }
    }

    /// The same row deflated by the `png` crate.
    #[must_use]
    pub fn compressed(self) -> Self {
        self.deflate(Writer::Png)
    }

    /// The same row deflated by `writer`: its name gains `-z` in every case, and the writer is printed.
    #[must_use]
    pub fn deflate(mut self, writer: Writer) -> Self {
        self.compressed = true;
        self.writer = writer;
        self.name.push_str("-z");
        self
    }

    /// The same row, Adam7-interlaced.
    #[must_use]
    pub const fn adam7(mut self) -> Self {
        self.interlaced = true;
        self
    }

    /// The same row with the given output channels and depth.
    #[must_use]
    pub fn out(mut self, channels: Channels, depth: BitDepth) -> Self {
        let bits = depth.bits();
        self.name = format!("{}-{}-{bits}", self.name, channels_name(channels));
        self.out_channels = channels;
        self.out_depth = depth;
        self
    }

    /// The same row fitted into a `width × height` box.
    #[must_use]
    pub fn boxed(mut self, (width, height): (u32, u32)) -> Self {
        self.name = format!("{}-to-{width}x{height}", self.name);
        self.max_box = Some((width, height));
        self
    }

    /// The same row under `name`, for rows named by their own scheme.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// The row's PNG file. A stored file is written by the testkit's stored-block writer (interlaced or not). A
    /// deflated file is written by its writer: the `png` crate for a plain file, or the testkit's scanlines and Adam7
    /// passes, filtered by the content's filter, wrapped in `miniz_oxide` or the fixed-literal stream.
    ///
    /// # Errors
    ///
    /// A message when the row asks for a file no writer here makes: a stored sub-byte file, a deflated interlaced file
    /// by the `png` crate, or a `png` crate refusal.
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let pixels = self.pixels();
        let (colour, depth) = self.layout.codes();
        let (w, h) = (self.width, self.height);
        if !self.compressed {
            if self.layout.sub_byte() {
                return Err(format!(
                    "{}: a stored sub-byte file needs packed rows the stored writer does not make",
                    self.name
                ));
            }
            return Ok(pngs::build(
                (w, h),
                (colour, depth),
                self.interlaced,
                &pixels,
                &[],
            ));
        }
        match self.writer {
            Writer::Png => {
                if self.interlaced {
                    return Err(format!(
                        "{}: the png crate writes no interlaced file",
                        self.name
                    ));
                }
                let mut out = Vec::new();
                let mut encoder = png::Encoder::new(&mut out, w, h);
                encoder.set_color(self.layout.colour_type());
                encoder.set_depth(self.layout.bit_depth());
                let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
                writer
                    .write_image_data(&pixels)
                    .map_err(|e| e.to_string())?;
                writer.finish().map_err(|e| e.to_string())?;
                Ok(out)
            }
            Writer::Miniz | Writer::Fixed => {
                // The row filter is the content's (literal-dense rows have one); the others are unfiltered.
                let filter = match self.content {
                    Content::Flit(filter) => filter,
                    _ => Filter::None,
                };
                let data = if self.interlaced {
                    pngs::adam7_filtered(
                        &pixels,
                        w as usize,
                        h as usize,
                        self.layout.pixel_bytes(),
                        |row| filter.kind_for_row(row),
                    )
                } else {
                    pngs::scanlines_filtered(
                        &pixels,
                        self.layout.row_bytes(w as usize),
                        self.layout.pixel_bytes(),
                        |row| filter.kind_for_row(row),
                    )
                };
                let idat = if self.writer == Writer::Miniz {
                    pngs::zlib_deflate(&data)
                } else {
                    pngs::zlib_fixed_literals(&data)
                };
                let ihdr = pngs::ihdr_body(w, h, depth, colour, u8::from(self.interlaced));
                Ok(pngs::assemble(&ihdr, &idat))
            }
        }
    }

    /// The row's picture in the file's byte order.
    fn pixels(&self) -> Vec<u8> {
        content::pixels(self.content, self.width, self.height, self.layout)
    }

    /// The policy this row is disarmed under: PNG out, the row's channels and depth, the row's box, and caps large
    /// enough that only the measured usage matters.
    ///
    /// # Errors
    ///
    /// The policy builder's refusal, as text.
    pub fn policy(&self) -> Result<Policy, String> {
        let builder = Policy::builder()
            .kind(Kind::Image)
            .output_format(Format::Png)
            .channels(self.out_channels)
            .bit_depth(self.out_depth)
            .oversize(Oversize::Fit)
            .max_input_bytes(CAP_BYTES)
            .max_ir_bytes(CAP_BYTES)
            .max_output_bytes(CAP_BYTES)
            .max_memory(MEMORY_BYTES)
            .max_fuel(FUEL_UNITS)
            .max_time(Duration::from_secs(MAX_TIME_SECS));
        let builder = match self.max_box {
            Some((width, height)) => builder.max_dimensions(width, height),
            None => builder,
        };
        builder
            .build()
            .map_err(|error| format!("{}: the policy is refused: {error:?}", self.name))
    }
}

/// The name a policy's channels have in a row.
#[must_use]
pub const fn channels_name(channels: Channels) -> &'static str {
    match channels {
        Channels::Auto => "auto",
        Channels::Gray => "gray",
        Channels::GrayAlpha => "gray-alpha",
        Channels::Rgb => "rgb",
        Channels::Rgba => "rgba",
    }
}
