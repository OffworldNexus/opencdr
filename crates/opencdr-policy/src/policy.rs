//! One policy: what an alternative accepts and what it can afford (design §1). The builder is the
//! typed Rust surface; [`PolicyBuilder::build`] checks every usage rule, so a [`Policy`] is always
//! valid. Hosts that take text (the CLI, `policy.toml`, a binding's pairs) use
//! [`Policy::from_pairs`](crate::Policy::from_pairs), which ends in the same `build`.

use core::time::Duration;

use opencdr_ir::ColorSpace;

use crate::formats::Format;
use crate::key;
use crate::kind::Kind;
use crate::limits::Limits;
use crate::usage::{UsageError, UsageReason};
use crate::value::{self, Background, BitDepth, Channels, MetadataMode, Oversize, ToneMapping};

/// The lossy WebP quality when none is set (design §1).
pub const DEFAULT_QUALITY: u8 = 70;

/// One valid policy: an alternative's kind, formats, box, layout, colour, metadata, output and
/// budgets. Build one with [`Policy::builder`] or [`Policy::from_pairs`].
///
/// # Examples
///
/// The policy of "images no bigger than 2048×2048":
///
/// ```
/// use opencdr_policy::{Kind, Policy};
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let policy = Policy::builder()
///     .kind(Kind::Image)
///     .max_dimensions(2048, 2048)
///     .build()?;
/// assert_eq!(policy.kind(), Kind::Image);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    name: Option<String>,
    kind: Kind,
    input_formats: Vec<Format>,
    max_dimensions: Option<(u32, u32)>,
    max_pixels: Option<u64>,
    oversize: Oversize,
    channels: Channels,
    bit_depth: BitDepth,
    color_space: ColorSpace,
    tone_mapping: ToneMapping,
    background: Background,
    metadata: MetadataMode,
    output_format: Format,
    quality: Option<u8>,
    lossless: Option<bool>,
    limits: Limits,
}

impl Policy {
    /// A builder with every key unset. [`PolicyBuilder::kind`] is required.
    ///
    /// # Examples
    ///
    /// ```
    /// use opencdr_policy::{Kind, Policy};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let policy = Policy::builder().kind(Kind::Image).max_dimensions(2048, 2048).build()?;
    /// assert_eq!(policy.max_dimensions(), Some((2048, 2048)));
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn builder() -> PolicyBuilder {
        PolicyBuilder::default()
    }

    /// The explicit name, if one was given. The effective name of an alternative is this, or its
    /// position as text.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The kind.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        self.kind
    }

    /// The formats this alternative accepts, resolved (every decodable format for the kind when
    /// none was named).
    #[must_use]
    pub fn input_formats(&self) -> &[Format] {
        &self.input_formats
    }

    /// Whether this alternative accepts `format`.
    #[must_use]
    pub fn accepts_format(&self, format: Format) -> bool {
        self.input_formats.contains(&format)
    }

    /// The explicit `max_dimensions` box, if one was given.
    #[must_use]
    pub const fn max_dimensions(&self) -> Option<(u32, u32)> {
        self.max_dimensions
    }

    /// The explicit `max_pixels` cap, if one was given.
    #[must_use]
    pub const fn max_pixels(&self) -> Option<u64> {
        self.max_pixels
    }

    /// What happens to a page over its box.
    #[must_use]
    pub const fn oversize(&self) -> Oversize {
        self.oversize
    }

    /// The channels.
    #[must_use]
    pub const fn channels(&self) -> Channels {
        self.channels
    }

    /// The bits per channel.
    #[must_use]
    pub const fn bit_depth(&self) -> BitDepth {
        self.bit_depth
    }

    /// The colour space.
    #[must_use]
    pub const fn color_space(&self) -> ColorSpace {
        self.color_space
    }

    /// The tone mapping of HDR input.
    #[must_use]
    pub const fn tone_mapping(&self) -> ToneMapping {
        self.tone_mapping
    }

    /// The background that flattens alpha, or its refusal.
    #[must_use]
    pub const fn background(&self) -> Background {
        self.background
    }

    /// The metadata mode.
    #[must_use]
    pub const fn metadata(&self) -> MetadataMode {
        self.metadata
    }

    /// The effective output: the explicit one, else the default of the kind.
    #[must_use]
    pub const fn output_format(&self) -> Format {
        self.output_format
    }

    /// The effective lossy WebP quality.
    #[must_use]
    pub fn quality(&self) -> u8 {
        self.quality.unwrap_or(DEFAULT_QUALITY)
    }

    /// Whether lossless WebP was asked for.
    #[must_use]
    pub fn lossless(&self) -> bool {
        self.lossless.unwrap_or(false)
    }

    /// The explicit budgets.
    #[must_use]
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    /// The page box and pixel cap a page is fitted to. Each side and the pixel count are the IR's
    /// structural maxima when the policy names no value; the generated defaults replace them when
    /// the measurement lands (see the resource model).
    #[must_use]
    pub fn page_caps(&self) -> crate::fit::PageCaps {
        let (max_width, max_height) = self
            .max_dimensions
            .unwrap_or((value::MAX_SIDE, value::MAX_SIDE));
        let box_pixels = u64::from(max_width).saturating_mul(u64::from(max_height));
        crate::fit::PageCaps {
            max_width,
            max_height,
            max_pixels: self.max_pixels.unwrap_or(box_pixels),
        }
    }
}

/// A builder for [`Policy`]. Every setter takes a typed value; [`PolicyBuilder::build`] checks
/// every usage rule and returns the first one broken.
#[derive(Debug, Clone, Default)]
pub struct PolicyBuilder {
    name: Option<String>,
    kind: Option<Kind>,
    input_formats: Option<Vec<Format>>,
    max_dimensions: Option<(u32, u32)>,
    max_pixels: Option<u64>,
    oversize: Option<Oversize>,
    channels: Option<Channels>,
    bit_depth: Option<BitDepth>,
    color_space: Option<ColorSpace>,
    tone_mapping: Option<ToneMapping>,
    background: Option<Background>,
    metadata: Option<MetadataMode>,
    output_format: Option<Format>,
    quality: Option<u32>,
    lossless: Option<bool>,
    limits: Limits,
}

impl PolicyBuilder {
    /// The alternative's name: 1 to 64 ASCII letters, digits, `_`, `.` or `-`.
    #[must_use]
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The kind. Required.
    #[must_use]
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// The formats to accept. Every decodable format for the kind when none is set.
    #[must_use]
    pub fn input_formats(mut self, formats: impl IntoIterator<Item = Format>) -> Self {
        self.input_formats = Some(formats.into_iter().collect());
        self
    }

    /// The box each page is fitted to.
    #[must_use]
    pub const fn max_dimensions(mut self, width: u32, height: u32) -> Self {
        self.max_dimensions = Some((width, height));
        self
    }

    /// The output pixels of one page.
    #[must_use]
    pub const fn max_pixels(mut self, pixels: u64) -> Self {
        self.max_pixels = Some(pixels);
        self
    }

    /// What happens to a page over its box.
    #[must_use]
    pub const fn oversize(mut self, oversize: Oversize) -> Self {
        self.oversize = Some(oversize);
        self
    }

    /// The channels.
    #[must_use]
    pub const fn channels(mut self, channels: Channels) -> Self {
        self.channels = Some(channels);
        self
    }

    /// The bits per channel.
    #[must_use]
    pub const fn bit_depth(mut self, depth: BitDepth) -> Self {
        self.bit_depth = Some(depth);
        self
    }

    /// The colour space.
    #[must_use]
    pub const fn color_space(mut self, space: ColorSpace) -> Self {
        self.color_space = Some(space);
        self
    }

    /// The tone mapping of HDR input (only `none` exists).
    #[must_use]
    pub const fn tone_mapping(mut self, mapping: ToneMapping) -> Self {
        self.tone_mapping = Some(mapping);
        self
    }

    /// The background, or its refusal.
    #[must_use]
    pub const fn background(mut self, background: Background) -> Self {
        self.background = Some(background);
        self
    }

    /// The metadata mode.
    #[must_use]
    pub const fn metadata(mut self, mode: MetadataMode) -> Self {
        self.metadata = Some(mode);
        self
    }

    /// The output encoding: `Format::Webp`, `Format::Png` or `Format::Tiff`.
    #[must_use]
    pub const fn output_format(mut self, format: Format) -> Self {
        self.output_format = Some(format);
        self
    }

    /// The lossy WebP quality, `1` to `100`. Checked by [`PolicyBuilder::build`].
    #[must_use]
    pub const fn quality(mut self, quality: u32) -> Self {
        self.quality = Some(quality);
        self
    }

    /// Lossless WebP.
    #[must_use]
    pub const fn lossless(mut self, lossless: bool) -> Self {
        self.lossless = Some(lossless);
        self
    }

    /// The byte cap on the input.
    #[must_use]
    pub const fn max_input_bytes(mut self, bytes: u64) -> Self {
        self.limits.max_input_bytes = Some(bytes);
        self
    }

    /// The byte cap on the decoded IR stream.
    #[must_use]
    pub const fn max_ir_bytes(mut self, bytes: u64) -> Self {
        self.limits.max_ir_bytes = Some(bytes);
        self
    }

    /// The byte cap on the output.
    #[must_use]
    pub const fn max_output_bytes(mut self, bytes: u64) -> Self {
        self.limits.max_output_bytes = Some(bytes);
        self
    }

    /// The memory cap of each VM.
    #[must_use]
    pub const fn max_memory(mut self, bytes: u64) -> Self {
        self.limits.max_memory = Some(bytes);
        self
    }

    /// The CPU cap of each VM, in fuel units.
    #[must_use]
    pub const fn max_fuel(mut self, units: u64) -> Self {
        self.limits.max_fuel = Some(units);
        self
    }

    /// The wall-clock backstop of each attempt.
    #[must_use]
    pub const fn max_time(mut self, time: Duration) -> Self {
        self.limits.max_time = Some(time);
        self
    }

    /// Checks every usage rule and returns the policy.
    ///
    /// # Errors
    ///
    /// The first usage rule broken: a missing kind, an empty or unsupported format list, a value
    /// out of range, a name outside its rule, or a quality or lossless choice the output does not
    /// take.
    pub fn build(self) -> Result<Policy, UsageError> {
        let kind = self.kind.ok_or(UsageError::new(
            UsageReason::MissingKind,
            Some(key::KIND),
            Kind::NAMES,
        ))?;
        if self
            .name
            .as_deref()
            .is_some_and(|name| !value::valid_name(name))
        {
            return Err(UsageError::new(
                UsageReason::InvalidName,
                Some(key::NAME),
                &["1 to 64 letters, digits, _ . or -"],
            ));
        }
        let input_formats = resolve_formats(kind, self.input_formats)?;
        if self
            .max_dimensions
            .is_some_and(|(width, height)| !value::valid_dimensions(width, height))
        {
            return Err(bad_value(
                key::MAX_DIMENSIONS,
                &["WxH, each side 1 to 65535"],
            ));
        }
        if self.max_pixels == Some(0) {
            return Err(bad_value(key::MAX_PIXELS, &["a count of at least 1"]));
        }
        let quality = match self.quality {
            None => None,
            Some(quality) => Some(
                u8::try_from(quality)
                    .ok()
                    .filter(|quality| (1..=100).contains(quality))
                    .ok_or_else(|| bad_value(key::QUALITY, &["1 to 100"]))?,
            ),
        };
        let output = self
            .output_format
            .unwrap_or_else(|| Format::default_for(kind));
        if !Format::OUTPUTS.contains(&output) {
            return Err(bad_value(key::OUTPUT_FORMAT, Format::OUTPUT_NAMES));
        }
        check_output_conflicts(kind, output, quality, self.lossless)?;
        Ok(Policy {
            name: self.name,
            kind,
            input_formats,
            max_dimensions: self.max_dimensions,
            max_pixels: self.max_pixels,
            oversize: self.oversize.unwrap_or(Oversize::Fit),
            channels: self.channels.unwrap_or(Channels::Auto),
            bit_depth: self.bit_depth.unwrap_or(BitDepth::Eight),
            color_space: self.color_space.unwrap_or(ColorSpace::Srgb),
            tone_mapping: self.tone_mapping.unwrap_or(ToneMapping::None),
            background: self.background.unwrap_or(Background::WHITE),
            metadata: self.metadata.unwrap_or(MetadataMode::None),
            output_format: output,
            quality,
            lossless: self.lossless,
            limits: self.limits,
        })
    }
}

/// A usage error for a key whose value is out of its set or range.
pub(crate) const fn bad_value(key: &'static str, valid: &'static [&'static str]) -> UsageError {
    UsageError::new(UsageReason::UnknownValue, Some(key), valid)
}

/// The formats an alternative accepts: every decodable format for the kind when none is named, else
/// the named ones, without duplicates, each decodable for the kind.
fn resolve_formats(kind: Kind, named: Option<Vec<Format>>) -> Result<Vec<Format>, UsageError> {
    let Some(named) = named else {
        return Ok(Format::SPELLINGS
            .iter()
            .map(|entry| entry.1)
            .filter(|format| format.decodes(kind))
            .collect());
    };
    if named.is_empty() {
        return Err(UsageError::new(
            UsageReason::EmptyInputFormats,
            Some(key::INPUT_FORMATS),
            Format::NAMES,
        ));
    }
    let mut resolved = Vec::with_capacity(named.len());
    for format in named {
        if !format.decodes(kind) {
            return Err(UsageError::new(
                UsageReason::UnsupportedInputFormat,
                Some(key::INPUT_FORMATS),
                Format::NAMES,
            ));
        }
        if !resolved.contains(&format) {
            resolved.push(format);
        }
    }
    Ok(resolved)
}

/// The conflicts between the lossy and lossless settings and the output. Only an explicit setting
/// conflicts, but the output a kind implies counts as explicit: `quality` with `kind = "pages"` is
/// a usage error, and its valid choice says to omit it (IMG-15).
fn check_output_conflicts(
    kind: Kind,
    output: Format,
    quality: Option<u8>,
    lossless: Option<bool>,
) -> Result<(), UsageError> {
    let implied_tiff = kind == Kind::Pages;
    if lossless.is_some() && output != Format::Webp {
        return Err(UsageError::new(
            UsageReason::LosslessWithOutput,
            Some(key::LOSSLESS),
            if implied_tiff {
                &["omit lossless: pages are written as TIFF"]
            } else {
                &["omit lossless", "output_format webp"]
            },
        ));
    }
    if quality.is_some() && output != Format::Webp {
        return Err(UsageError::new(
            UsageReason::QualityWithOutput,
            Some(key::QUALITY),
            if implied_tiff {
                &["omit quality: pages are written as TIFF"]
            } else {
                &["omit quality", "output_format webp"]
            },
        ));
    }
    if quality.is_some() && lossless == Some(true) {
        return Err(UsageError::new(
            UsageReason::QualityWithLossless,
            Some(key::QUALITY),
            &["omit lossless", "lossless = false"],
        ));
    }
    Ok(())
}
