//! The output capability table (ADR-0002 decision 6, design §1): which output can hold which kind,
//! depth and channels. A request an output cannot hold is `output-not-available`, decided from the
//! policy alone, before any decoder runs.

use opencdr_core::{WEBP_LOSSLESS_MAX_SIDE, WEBP_LOSSY_MAX_SIDE};
use opencdr_ir::{ColorSpace, MAX_SIDE};

use crate::code::Code;
use crate::formats::Format;
use crate::key;
use crate::kind::Kind;
use crate::policy::Policy;
use crate::rejected::Rejected;
use crate::value::{BitDepth, Channels, MetadataMode};

impl Format {
    /// Whether this build writes the format as an output: PNG and WebP (lossy and lossless). JPEG and TIFF each stay
    /// off until their encoder passes its trust gate (ADR-0002 decision 7), so a request for them is
    /// `output-not-available`, and `allowed` names the enabled outputs that hold the request.
    #[must_use]
    pub const fn enabled(self) -> bool {
        matches!(self, Self::Png | Self::Webp)
    }

    /// The largest side this output can hold (ADR-0002 decision 6, amendment #209): lossy WebP 16,383 (the VP8 limit),
    /// lossless WebP 16,384 (VP8L), every other output the IR's `MAX_SIDE`. `lossless` is read for WebP only.
    #[must_use]
    pub const fn max_side(self, lossless: bool) -> u32 {
        match (self, lossless) {
            (Self::Webp, false) => WEBP_LOSSY_MAX_SIDE,
            (Self::Webp, true) => WEBP_LOSSLESS_MAX_SIDE,
            _ => MAX_SIDE,
        }
    }

    /// The preferred output of a kind, whether or not this build offers it: WebP for an image and an
    /// animation, TIFF for pages.
    #[must_use]
    pub const fn preferred_for(kind: Kind) -> Self {
        match kind {
            Kind::Image | Kind::Animation => Self::Webp,
            Kind::Pages => Self::Tiff,
        }
    }

    /// The order a default prefers the outputs in: the first one that holds the kind and is offered wins.
    pub const PREFERENCE: [Self; 4] = [Self::Webp, Self::Png, Self::Jpeg, Self::Tiff];

    /// The output an alternative writes when it names none: the first of [`Format::PREFERENCE`] that `offered`
    /// accepts and that can hold `kind`. When no output qualifies (pages, until TIFF is offered), it is the preferred
    /// output, which the policy then refuses with `output-not-available`. The builder passes [`Format::enabled`].
    #[must_use]
    pub fn resolved_default_for(kind: Kind, offered: impl Fn(Self) -> bool) -> Self {
        Self::PREFERENCE
            .into_iter()
            .find(|output| offered(*output) && output.holds_kind(kind))
            .unwrap_or_else(|| Self::preferred_for(kind))
    }

    /// Whether the output can hold `kind`: PNG holds one still or an animation (APNG), TIFF holds still pages, and WebP
    /// holds one still. WebP does not hold an animation until the animated WebP muxer (#316) lands: the encoder writes
    /// one frame only, so an animation under WebP is `output-not-available`.
    #[must_use]
    pub const fn holds_kind(self, kind: Kind) -> bool {
        !matches!(
            (self, kind),
            (Self::Webp | Self::Png | Self::Jpeg, Kind::Pages)
                | (Self::Webp | Self::Tiff | Self::Jpeg, Kind::Animation)
        )
    }

    /// Whether the output can hold `depth`: WebP holds 8 bits only.
    #[must_use]
    pub const fn holds_depth(self, depth: BitDepth) -> bool {
        !matches!((self, depth), (Self::Webp, BitDepth::Sixteen))
    }

    /// Whether the output can hold `channels`: WebP holds RGB and RGBA, and `auto` resolves to one
    /// of them.
    #[must_use]
    pub const fn holds_channels(self, channels: Channels) -> bool {
        !matches!(
            (self, channels),
            (Self::Webp, Channels::Gray | Channels::GrayAlpha)
        )
    }

    /// Whether the output can carry `colour`. PNG holds sRGB only: a Display P3 PNG needs a `cICP` chunk and a
    /// generated `iCCP` (ADR-0002 decision 6), which the colour work (#189) adds. Until then the request is refused
    /// here, from the policy, so no decoder runs for it.
    #[must_use]
    pub const fn holds_colour(self, colour: ColorSpace) -> bool {
        !matches!((self, colour), (Self::Png, ColorSpace::DisplayP3))
    }

    /// Whether the output holds this channel layout at this depth.
    #[must_use]
    pub const fn holds(self, channels: Channels, depth: BitDepth) -> bool {
        self.holds_depth(depth) && self.holds_channels(channels)
    }
}

/// The enabled outputs that satisfy `holds`, in documentation order.
fn enabled_that(holds: impl Fn(Format) -> bool) -> Vec<Format> {
    Format::OUTPUTS
        .into_iter()
        .filter(|output| output.enabled() && holds(*output))
        .collect()
}

/// The policy-only refusal of an alternative whose output cannot hold its request, checked in this
/// order: the kind (`output_format`), the enabled state (`output_format`), the depth
/// (`bit_depth`), the colour space (`color_space`), the channels (`channels`). `None` when the
/// output holds the request. The `allowed` list names only enabled outputs; a colour refusal names
/// its change in `change:` (`--color-space srgb`).
#[must_use]
pub fn output_refusal(policy: &Policy) -> Option<Rejected> {
    let output = policy.output_format();
    let kind = policy.kind();
    let channels = policy.channels();
    let depth = policy.bit_depth();
    let colour = policy.color_space();
    let not_available = |key: &'static str, allowed: Vec<Format>| {
        Rejected::new(Code::OutputNotAvailable)
            .with_key(key)
            .with_allowed(allowed)
            .with_output(output)
    };
    if !output.holds_kind(kind) {
        return Some(
            not_available(
                key::OUTPUT_FORMAT,
                enabled_that(|other| other.holds_kind(kind)),
            )
            .with_kind(kind),
        );
    }
    if !output.holds_depth(depth) {
        let allowed = enabled_that(|other| other.holds(channels, depth));
        return Some(not_available(key::BIT_DEPTH, allowed).with_value(depth.name()));
    }
    if !output.holds_colour(colour) {
        return Some(not_available(key::COLOR_SPACE, Vec::new()).with_value("display-p3"));
    }
    if !output.holds_channels(channels) {
        let allowed = enabled_that(|other| other.holds(channels, depth));
        return Some(not_available(key::CHANNELS, allowed).with_value(channels.name()));
    }
    // The release gate comes after the capability table: a request the output cannot hold names that reason, and an
    // output that holds it but is not released names the released outputs that do.
    if !output.enabled() {
        let allowed = enabled_that(|other| other.holds_kind(kind) && other.holds(channels, depth));
        let mut rejection = not_available(key::OUTPUT_FORMAT, allowed).with_kind(kind);
        // A WebP-only setting resolves the output to WebP, so its remedy is PNG without that setting.
        if let Some(setting) = policy.webp_only_setting() {
            rejection = rejection.with_drop_setting(setting);
        }
        return Some(rejection);
    }
    if policy.metadata() == MetadataMode::External {
        // No sidecar is written in this release: the fields are refused, never dropped without a word.
        return Some(
            Rejected::new(Code::OutputNotAvailable)
                .with_key(key::METADATA)
                .with_value("external"),
        );
    }
    None
}
