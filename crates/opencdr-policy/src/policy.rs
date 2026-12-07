//! One policy: what an alternative accepts and what it can afford (design §1). The typed
//! [`PolicyBuilder`] checks every usage rule in [`PolicyBuilder::build`], so a [`Policy`] is always
//! valid.
//! Hosts that take text (the CLI, `policy.toml`, a binding's pairs) use
//! [`Policy::from_pairs`](crate::Policy::from_pairs), which ends in the same `build`.

use opencdr_ir::{ColorSpace, MetaFields};

use crate::formats::Format;
use crate::key;
use crate::kind::Kind;
use crate::limits::Limits;
use crate::meta_group::MetaGroups;
use crate::usage::{UsageError, UsageReason};
use crate::value::{self, Background, BitDepth, Channels, MetadataMode, Oversize, ToneMapping};

mod builder;

pub use builder::PolicyBuilder;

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
    metadata_groups: MetaGroups,
    output_format: Format,
    unoffered_preference: Option<Format>,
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

    /// The metadata groups this policy keeps. Empty unless a group is named, and a group is only
    /// accepted with a metadata mode that keeps something. The shipped (Lean) verifier enforces which
    /// fields may appear (see [`Policy::meta_fields`]): a `Meta` frame outside the mask is `invalid-ir`.
    /// It is an upper bound: which in-mask fields are present is up to an honest decoder.
    #[must_use]
    pub const fn metadata_groups(&self) -> MetaGroups {
        self.metadata_groups
    }

    /// The metadata field mask of this policy: the union of the chosen groups, which becomes
    /// `VerifierParams.meta_fields` and the decoder's sixth argument (#181). The shipped (Lean) verifier
    /// enforces it: a `Meta` frame outside the mask is `invalid-ir`. It is an upper bound: which in-mask
    /// fields are present is up to an honest decoder. (The Rust reference check lands with #133; the
    /// proofs T1/T2 are #87.)
    #[must_use]
    pub fn meta_fields(&self) -> MetaFields {
        self.metadata_groups.mask()
    }

    /// The effective output: the explicit one, else the first output this build offers that holds the kind
    /// (see [`Format::resolved_default_for`]).
    #[must_use]
    pub const fn output_format(&self) -> Format {
        self.output_format
    }

    /// The preferred output this build does not offer, when the output was defaulted to another format: `Some(Webp)`
    /// for an image written as PNG. `None` when the output was named, or when the default is the preferred one.
    #[must_use]
    pub const fn unoffered_preference(&self) -> Option<Format> {
        self.unoffered_preference
    }

    /// The WebP-only setting the policy names, if any: `quality` or `lossless`. Without an explicit output such a
    /// setting resolves the output to WebP, so a refusal of it names PNG and drops this setting.
    #[must_use]
    pub fn webp_only_setting(&self) -> Option<&'static str> {
        if self.quality.is_some() {
            Some(key::QUALITY)
        } else if self.lossless.is_some() {
            Some(key::LOSSLESS)
        } else {
            None
        }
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

    /// The page box and pixel cap a page is fitted to. Each side is the named `max_dimensions` (or the IR's `MAX_SIDE`)
    /// clamped to the output's largest side ([`Format::max_side`]), and the pixel count defaults to that clamped box.
    /// The same value reaches the decoder and the verifier through [`Policy::attempt_params`].
    #[must_use]
    pub fn page_caps(&self) -> crate::fit::PageCaps {
        let side = self.output_format.max_side(self.lossless.unwrap_or(false));
        let (named_width, named_height) = self
            .max_dimensions
            .unwrap_or((value::MAX_SIDE, value::MAX_SIDE));
        let max_width = named_width.min(side);
        let max_height = named_height.min(side);
        let box_pixels = u64::from(max_width).saturating_mul(u64::from(max_height));
        crate::fit::PageCaps {
            max_width,
            max_height,
            max_pixels: self.max_pixels.unwrap_or(box_pixels),
        }
    }
}

impl Policy {
    /// The budgets this policy runs under: each one it names, else its interim default. Every field is `Some`.
    #[must_use]
    pub fn resolved_limits(&self) -> Limits {
        use crate::limits::{
            INTERIM_DEFAULT_MAX_FUEL, INTERIM_DEFAULT_MAX_INPUT_BYTES,
            INTERIM_DEFAULT_MAX_IR_BYTES, INTERIM_DEFAULT_MAX_MEMORY,
            INTERIM_DEFAULT_MAX_OUTPUT_BYTES, INTERIM_DEFAULT_MAX_TIME,
        };
        Limits {
            max_input_bytes: Some(
                self.limits
                    .max_input_bytes
                    .unwrap_or(INTERIM_DEFAULT_MAX_INPUT_BYTES),
            ),
            max_ir_bytes: Some(
                self.limits
                    .max_ir_bytes
                    .unwrap_or(INTERIM_DEFAULT_MAX_IR_BYTES),
            ),
            max_output_bytes: Some(
                self.limits
                    .max_output_bytes
                    .unwrap_or(INTERIM_DEFAULT_MAX_OUTPUT_BYTES),
            ),
            max_memory: Some(self.limits.max_memory.unwrap_or(INTERIM_DEFAULT_MAX_MEMORY)),
            max_fuel: Some(self.limits.max_fuel.unwrap_or(INTERIM_DEFAULT_MAX_FUEL)),
            max_time: Some(self.limits.max_time.unwrap_or(INTERIM_DEFAULT_MAX_TIME)),
        }
    }

    /// This policy with each unset budget filled by its interim default. A policy that names every budget is
    /// returned unchanged, so the same policy always runs the same way.
    #[must_use]
    pub fn with_default_limits(&self) -> Self {
        let mut policy = self.clone();
        policy.limits = self.resolved_limits();
        policy
    }
}

/// A usage error for a key whose value is out of its set or range.
pub(crate) const fn bad_value(key: &'static str, valid: &'static [&'static str]) -> UsageError {
    UsageError::new(UsageReason::UnknownValue, Some(key), valid)
}
