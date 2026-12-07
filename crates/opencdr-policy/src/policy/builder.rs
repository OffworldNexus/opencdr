//! The typed builder of a [`Policy`]. Every setter takes a typed value; [`PolicyBuilder::build`]
//! checks every usage rule, so typed hosts and the text path end in the same checks.

use core::time::Duration;

use opencdr_ir::ColorSpace;

use super::{Policy, bad_value};
use crate::formats::Format;
use crate::key;
use crate::kind::Kind;
use crate::limits::Limits;
use crate::meta_group::{MetaGroup, MetaGroups};
use crate::usage::{UsageError, UsageReason};
use crate::value::{self, Background, BitDepth, Channels, MetadataMode, Oversize, ToneMapping};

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
    metadata_groups: Option<Vec<MetaGroup>>,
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

    /// The metadata groups to keep, in any order. Each may be named once. `metadata` `keep` or
    /// `external` needs a non-empty list, and a list needs one of those modes;
    /// [`PolicyBuilder::build`] checks both. Their union is the field mask the shipped (Lean) verifier
    /// enforces: a `Meta` frame outside it is `invalid-ir`. It is an upper bound: which in-mask fields are
    /// present is up to an honest decoder.
    ///
    /// # Examples
    ///
    /// ```
    /// use opencdr_policy::{Kind, MetaGroup, MetadataMode, Policy};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let policy = Policy::builder()
    ///     .kind(Kind::Image)
    ///     .metadata(MetadataMode::Keep)
    ///     .metadata_groups([MetaGroup::Camera, MetaGroup::Gps])
    ///     .build()?;
    /// assert_eq!(policy.meta_fields().iter().count(), 4);
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn metadata_groups(mut self, groups: impl IntoIterator<Item = MetaGroup>) -> Self {
        self.metadata_groups = Some(groups.into_iter().collect());
        self
    }

    /// The output encoding: `Format::Webp`, `Format::Png`, `Format::Jpeg` or `Format::Tiff`. Unset, it is the first
    /// output this build offers that holds the kind (see [`Format::resolved_default_for`]).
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
    /// out of range, a name outside its rule, a metadata group list that is empty, repeats a
    /// group, or names groups without a metadata mode that keeps something, or a quality or
    /// lossless choice the output does not take.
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
        let (output, unoffered_preference) = resolve_output(
            kind,
            self.output_format,
            quality.is_some() || self.lossless.is_some(),
        );
        if !Format::OUTPUTS.contains(&output) {
            return Err(bad_value(key::OUTPUT_FORMAT, Format::OUTPUT_NAMES));
        }
        check_output_conflicts(kind, output, quality, self.lossless)?;
        let metadata = self.metadata.unwrap_or(MetadataMode::None);
        let metadata_groups = resolve_groups(self.metadata_groups, metadata)?;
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
            metadata,
            metadata_groups,
            output_format: output,
            unoffered_preference,
            quality,
            lossless: self.lossless,
            limits: self.limits,
        })
    }
}

/// The output of an alternative and the preferred output it defaulted away from, if any. A named output is used as
/// it is. Quality and lossless are WebP settings, so without a named output they keep the preferred output:
/// the request is then refused while WebP is not offered, never written as another format.
fn resolve_output(
    kind: Kind,
    named: Option<Format>,
    webp_setting: bool,
) -> (Format, Option<Format>) {
    if let Some(format) = named {
        return (format, None);
    }
    let preferred = Format::preferred_for(kind);
    if webp_setting {
        return (preferred, None);
    }
    let resolved = Format::resolved_default_for(kind, Format::enabled);
    (resolved, (resolved != preferred).then_some(preferred))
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

/// The metadata groups a policy keeps. `keep` and `external` need a group list, and a group list
/// needs one of them. A named list must not be empty and must not repeat a group.
fn resolve_groups(
    named: Option<Vec<MetaGroup>>,
    mode: MetadataMode,
) -> Result<MetaGroups, UsageError> {
    let Some(named) = named else {
        return match mode {
            MetadataMode::None => Ok(MetaGroups::NONE),
            MetadataMode::Keep | MetadataMode::External => Err(UsageError::new(
                UsageReason::GroupsRequired,
                Some(key::METADATA_GROUPS),
                MetaGroup::NAMES,
            )),
        };
    };
    if named.is_empty() {
        return Err(UsageError::new(
            UsageReason::EmptyMetadataGroups,
            Some(key::METADATA_GROUPS),
            MetaGroup::NAMES,
        ));
    }
    if mode == MetadataMode::None {
        return Err(UsageError::new(
            UsageReason::GroupsWithoutKeep,
            Some(key::METADATA_GROUPS),
            &["omit metadata_groups", "metadata keep", "metadata external"],
        ));
    }
    let mut groups = MetaGroups::NONE;
    for group in named {
        if groups.contains(group) {
            return Err(UsageError::new(
                UsageReason::RepeatedGroup,
                Some(key::METADATA_GROUPS),
                MetaGroup::NAMES,
            )
            .with_detail(format!(
                "{} is listed twice: list each group once",
                group.name()
            )));
        }
        groups = groups.with(group);
    }
    Ok(groups)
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
                &["webp (lossy)", "jpeg"]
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
