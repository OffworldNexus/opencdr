//! `Policy::from_pairs`: the text path. The CLI flags, the values of a `policy.toml` and a binding's
//! dict or object all reach a policy through it, so no surface translates a key or a value by hand.
//! Every value is parsed here once, and the result is checked by the same
//! [`PolicyBuilder::build`](crate::PolicyBuilder::build) that typed Rust hosts call.

use opencdr_ir::ColorSpace;

use crate::formats::{FORMAT_TABLE, Format};
use crate::key;
use crate::kind::Kind;
use crate::meta_group::MetaGroup;
use crate::policy::{Policy, PolicyBuilder, bad_value};
use crate::usage::{UsageError, UsageReason, nearest_key};
use crate::value::{
    self, Background, BitDepth, Channels, ColourName, MetadataMode, Oversize, ToneMapping,
};

const QUALITY_NAMES: &[&str] = &["1 to 100"];
const BOOL_NAMES: &[&str] = &["true", "false"];
const DIMENSION_NAMES: &[&str] = &["WxH, each side 1 to 65535"];
const SIZE_NAMES: &[&str] = &["a byte count, optionally with B, KiB, MiB or GiB"];
const PIXEL_NAMES: &[&str] = &["a count of pixels"];
const FUEL_NAMES: &[&str] = &["a count of fuel units"];
const TIME_NAMES: &[&str] = &["a duration such as 500ms or 10s"];

impl Policy {
    /// Builds a policy from `(key, value)` text: the CLI and `policy.toml` path.
    ///
    /// Keys are the spellings of [`crate::key`]. Values are the surface's text: `WxH` for
    /// `max_dimensions`, `4MiB` for a byte cap, `10s` for `max_time`, `png,jpeg` for
    /// `input_formats`, `#RRGGBB` or `reject` for `background`. Typed Rust hosts use
    /// [`Policy::builder`] instead; both end in the same checks.
    ///
    /// # Errors
    ///
    /// A [`UsageError`] for an unknown or repeated key, a value outside its set, a reserved value,
    /// or any rule [`PolicyBuilder::build`] checks. The error names the key and the valid choices.
    /// It echoes the text the developer typed only when that text is short printable ASCII, and an
    /// unknown key gets a `did you mean` hint when one is close.
    ///
    /// # Examples
    ///
    /// ```
    /// use opencdr_policy::Policy;
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let policy = Policy::from_pairs([("kind", "image"), ("max_dimensions", "2048x2048")])?;
    /// assert_eq!(policy.max_dimensions(), Some((2048, 2048)));
    /// let kept = Policy::from_pairs([
    ///     ("kind", "image"),
    ///     ("metadata", "keep"),
    ///     ("metadata_groups", "camera,gps"),
    /// ])?;
    /// assert_eq!(kept.meta_fields().iter().count(), 4);
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_pairs<'a>(
        pairs: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self, UsageError> {
        let mut builder = PolicyBuilder::default();
        let mut seen: Vec<&'static str> = Vec::new();
        for (text, value) in pairs {
            let Some(known) = canonical_key(text) else {
                let mut error =
                    UsageError::new(UsageReason::UnknownKey, None, key::ALL).with_echo(text);
                if let Some(hint) = nearest_key(text) {
                    error = error.with_hint(hint);
                }
                return Err(error);
            };
            if seen.contains(&known) {
                return Err(UsageError::new(UsageReason::DuplicateKey, Some(known), &[]));
            }
            seen.push(known);
            builder = apply(builder, known, value)?;
        }
        builder.build()
    }
}

fn canonical_key(text: &str) -> Option<&'static str> {
    key::ALL.iter().copied().find(|known| *known == text)
}

/// A value error for `known`, echoing the text when it is printable.
fn invalid(known: &'static str, valid: &'static [&'static str], text: &str) -> UsageError {
    bad_value(known, valid).with_echo(text)
}

fn apply(
    builder: PolicyBuilder,
    known: &'static str,
    text: &str,
) -> Result<PolicyBuilder, UsageError> {
    let bad = |valid: &'static [&'static str]| invalid(known, valid, text);
    Ok(match known {
        key::NAME => builder.name(text),
        key::KIND => builder.kind(Kind::parse(text).ok_or_else(|| bad(Kind::NAMES))?),
        key::INPUT_FORMATS => builder.input_formats(parse_formats(text)?),
        key::MAX_DIMENSIONS => {
            let (width, height) = value::dimensions(text).ok_or_else(|| bad(DIMENSION_NAMES))?;
            builder.max_dimensions(width, height)
        }
        key::MAX_PIXELS => builder.max_pixels(value::count(text).ok_or_else(|| bad(PIXEL_NAMES))?),
        key::OVERSIZE => {
            builder.oversize(Oversize::parse(text).ok_or_else(|| bad(Oversize::NAMES))?)
        }
        key::CHANNELS => {
            builder.channels(Channels::parse(text).ok_or_else(|| bad(Channels::NAMES))?)
        }
        key::BIT_DEPTH => {
            builder.bit_depth(BitDepth::parse(text).ok_or_else(|| bad(BitDepth::NAMES))?)
        }
        key::COLOR_SPACE => builder.color_space(parse_colour(text)?),
        key::TONE_MAPPING => builder.tone_mapping(parse_tone(text)?),
        key::BACKGROUND => {
            builder.background(Background::parse(text).ok_or_else(|| bad(Background::NAMES))?)
        }
        key::METADATA => {
            builder.metadata(MetadataMode::parse(text).ok_or_else(|| bad(MetadataMode::NAMES))?)
        }
        key::METADATA_GROUPS => builder.metadata_groups(parse_groups(text)?),
        key::OUTPUT_FORMAT => {
            builder.output_format(parse_output(text).ok_or_else(|| bad(Format::OUTPUT_NAMES))?)
        }
        key::QUALITY => {
            let quality = value::count(text).and_then(|count| u32::try_from(count).ok());
            builder.quality(quality.ok_or_else(|| bad(QUALITY_NAMES))?)
        }
        key::LOSSLESS => builder.lossless(parse_bool(text).ok_or_else(|| bad(BOOL_NAMES))?),
        key::MAX_INPUT_BYTES => {
            builder.max_input_bytes(value::size(text).ok_or_else(|| bad(SIZE_NAMES))?)
        }
        key::MAX_IR_BYTES => {
            builder.max_ir_bytes(value::size(text).ok_or_else(|| bad(SIZE_NAMES))?)
        }
        key::MAX_OUTPUT_BYTES => {
            builder.max_output_bytes(value::size(text).ok_or_else(|| bad(SIZE_NAMES))?)
        }
        key::MAX_MEMORY => builder.max_memory(value::size(text).ok_or_else(|| bad(SIZE_NAMES))?),
        key::MAX_FUEL => builder.max_fuel(value::count(text).ok_or_else(|| bad(FUEL_NAMES))?),
        key::MAX_TIME => builder.max_time(value::duration(text).ok_or_else(|| bad(TIME_NAMES))?),
        _ => return Err(UsageError::new(UsageReason::UnknownKey, None, key::ALL)),
    })
}

fn parse_formats(text: &str) -> Result<Vec<Format>, UsageError> {
    if text.trim().is_empty() {
        return Err(UsageError::new(
            UsageReason::EmptyInputFormats,
            Some(key::INPUT_FORMATS),
            Format::NAMES,
        ));
    }
    text.split(',')
        .map(str::trim)
        .map(|name| {
            Format::parse(name).ok_or_else(|| {
                let recognised = FORMAT_TABLE.iter().any(|row| row.name == name);
                let reason = if recognised {
                    UsageReason::UnsupportedInputFormat
                } else {
                    UsageReason::UnknownValue
                };
                UsageError::new(reason, Some(key::INPUT_FORMATS), Format::NAMES).with_echo(name)
            })
        })
        .collect()
}

fn parse_output(text: &str) -> Option<Format> {
    Format::parse(text).filter(|format| Format::OUTPUTS.contains(format))
}

fn parse_colour(text: &str) -> Result<ColorSpace, UsageError> {
    match value::colour_space(text) {
        ColourName::Enabled(space) => Ok(space),
        ColourName::Reserved => Err(UsageError::new(
            UsageReason::ReservedValue,
            Some(key::COLOR_SPACE),
            value::COLOUR_NAMES,
        )),
        ColourName::Unknown => Err(invalid(key::COLOR_SPACE, value::COLOUR_NAMES, text)),
    }
}

/// A `tone_mapping` value: only `none` is enabled in 0.1.x, and the HDR mappings are reserved (owner decision #258).
fn parse_tone(text: &str) -> Result<ToneMapping, UsageError> {
    match value::tone_mapping(text) {
        value::ToneName::Enabled(mapping) => Ok(mapping),
        value::ToneName::Reserved => Err(UsageError::new(
            UsageReason::ToneMappingReserved,
            Some(key::TONE_MAPPING),
            ToneMapping::NAMES,
        )
        .with_echo(text)),
        value::ToneName::Unknown => Err(invalid(key::TONE_MAPPING, ToneMapping::NAMES, text)),
    }
}

fn parse_groups(text: &str) -> Result<Vec<MetaGroup>, UsageError> {
    if text.trim().is_empty() {
        return Err(UsageError::new(
            UsageReason::EmptyMetadataGroups,
            Some(key::METADATA_GROUPS),
            MetaGroup::NAMES,
        ));
    }
    text.split(',')
        .map(str::trim)
        .map(|name| {
            if name.is_empty() {
                return Err(bad_value(key::METADATA_GROUPS, MetaGroup::NAMES)
                    .with_detail("an empty name between commas".to_owned()));
            }
            MetaGroup::parse(name)
                .ok_or_else(|| bad_value(key::METADATA_GROUPS, MetaGroup::NAMES).with_echo(name))
        })
        .collect()
}

fn parse_bool(text: &str) -> Option<bool> {
    match text {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}
