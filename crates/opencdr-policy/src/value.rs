//! Typed policy values, their spelling tables and their pure parsers (design §1). Every closed set
//! is spelled once, in a table; parsers take the text of a surface and return a typed value or
//! `None`, and never echo the text.

use core::time::Duration;

use opencdr_ir::{ColorSpace, Layout};

/// The largest side the IR carries: the IR's own constant, so the policy and the verifier share one
/// number.
pub use opencdr_ir::MAX_SIDE;

/// The longest name an alternative may carry.
const MAX_NAME_LENGTH: usize = 64;

spelled_enum! {
    /// The channels of the output. `auto` keeps the source's alpha when it has any, else RGB.
    pub enum Channels {
        /// Alpha if the source declares it, else RGB; resolved once per document.
        Auto = "auto",
        /// One grey channel.
        Gray = "gray",
        /// Grey and alpha.
        GrayAlpha = "gray-alpha",
        /// Red, green and blue.
        Rgb = "rgb",
        /// Red, green, blue and alpha.
        Rgba = "rgba",
    }
}

impl Channels {
    /// The IR layout these channels and this depth name. `Auto` names none: the decoder resolves it
    /// per document (the alpha twin when a page declares alpha, else RGB).
    #[must_use]
    pub const fn layout(self, depth: BitDepth) -> Option<Layout> {
        match (self, depth) {
            (Self::Auto, _) => None,
            (Self::Gray, BitDepth::Eight) => Some(Layout::Gray8),
            (Self::GrayAlpha, BitDepth::Eight) => Some(Layout::GrayAlpha8),
            (Self::Rgb, BitDepth::Eight) => Some(Layout::Rgb8),
            (Self::Rgba, BitDepth::Eight) => Some(Layout::Rgba8),
            (Self::Gray, BitDepth::Sixteen) => Some(Layout::Gray16),
            (Self::GrayAlpha, BitDepth::Sixteen) => Some(Layout::GrayAlpha16),
            (Self::Rgb, BitDepth::Sixteen) => Some(Layout::Rgb16),
            (Self::Rgba, BitDepth::Sixteen) => Some(Layout::Rgba16),
        }
    }
}

spelled_enum! {
    /// The bits per channel of the output.
    pub enum BitDepth {
        /// Eight bits per channel.
        Eight = "8",
        /// Sixteen bits per channel, little-endian in the IR.
        Sixteen = "16",
    }
}

impl BitDepth {
    /// The number of bits.
    #[must_use]
    pub const fn bits(self) -> u8 {
        match self {
            Self::Eight => 8,
            Self::Sixteen => 16,
        }
    }
}

spelled_enum! {
    /// What happens to a page larger than its box.
    pub enum Oversize {
        /// Fit the page into the box, never enlarging it. The default.
        Fit = "fit",
        /// Refuse the page.
        Reject = "reject",
    }
}

spelled_enum! {
    /// The metadata an outcome keeps (design §4.6; the field list is the closed table of the IR).
    pub enum MetadataMode {
        /// Only pixels survive. The default.
        None = "none",
        /// The allow-listed fields are written into the output.
        Keep = "keep",
        /// The allow-listed fields are returned typed beside a clean file.
        External = "external",
    }
}

spelled_enum! {
    /// The tone mapping of HDR input. In 0.1.x only `none` is enabled: HDR input is not supported (owner decision
    /// #258), so the HDR mappings are reserved and a usage error.
    pub enum ToneMapping {
        /// No tone mapping: HDR input is refused for an SDR target.
        None = "none",
    }
}

/// The tone-mapping spellings reserved in 0.1.x (owner decision #258): enabled with HDR, and a usage error until then.
pub const RESERVED_TONE_MAPPINGS: &[&str] = &["bt2408", "reinhard", "clip"];

/// What a `tone_mapping` spelling is in this build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneName {
    /// A tone mapping this build enables.
    Enabled(ToneMapping),
    /// A tone mapping reserved in 0.1.x (#258).
    Reserved,
    /// Not a tone mapping this build knows.
    Unknown,
}

/// Reads a `tone_mapping` spelling.
#[must_use]
pub fn tone_mapping(text: &str) -> ToneName {
    if let Some(mapping) = ToneMapping::parse(text) {
        return ToneName::Enabled(mapping);
    }
    if RESERVED_TONE_MAPPINGS.contains(&text) {
        ToneName::Reserved
    } else {
        ToneName::Unknown
    }
}

/// The background that flattens alpha, or the refusal to flatten it (owner decision Q8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    /// Composite onto this `0xRRGGBB` colour.
    Colour(u32),
    /// Refuse a source with alpha instead of flattening it.
    Reject,
}

impl Background {
    /// The default: white.
    pub const WHITE: Self = Self::Colour(0x00FF_FFFF);

    /// The accepted spellings, for usage errors.
    pub const NAMES: &'static [&'static str] = &["#RRGGBB", "reject"];

    /// Parses `#RRGGBB` (hex digits in either case) or `reject`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        if text == "reject" {
            return Some(Self::Reject);
        }
        let hex = text.strip_prefix('#')?;
        if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(hex, 16).ok().map(Self::Colour)
    }
}

spelling_table!(COLOUR_SPACES, COLOUR_NAMES: ColorSpace = [
    "srgb" => ColorSpace::Srgb,
    "display-p3" => ColorSpace::DisplayP3,
]);

/// Colour spaces the IR reserves until an ADR enables them (ADR-0002 decision 3).
const RESERVED_COLOUR_SPACES: &[&str] = &[
    "adobe-rgb",
    "rec2020",
    "rec2100-pq",
    "rec2100-hlg",
    "linear-srgb",
    "linear-rec2020",
];

/// The result of reading a `color_space` spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourName {
    /// A colour space this build enables.
    Enabled(ColorSpace),
    /// A colour space reserved until an ADR enables it.
    Reserved,
    /// Not a colour space this build knows.
    Unknown,
}

/// Reads a `color_space` spelling.
#[must_use]
pub fn colour_space(text: &str) -> ColourName {
    if let Some(entry) = COLOUR_SPACES.iter().find(|entry| entry.0 == text) {
        return ColourName::Enabled(entry.1);
    }
    if RESERVED_COLOUR_SPACES.contains(&text) {
        ColourName::Reserved
    } else {
        ColourName::Unknown
    }
}

/// The spelling of an enabled colour space.
#[must_use]
pub fn colour_name(space: ColorSpace) -> &'static str {
    COLOUR_SPACES
        .iter()
        .find(|entry| entry.1 == space)
        .map_or("srgb", |entry| entry.0)
}

/// Whether `side` is a page side the IR can carry: `1` to [`MAX_SIDE`].
#[must_use]
pub fn valid_side(side: u32) -> bool {
    (1..=MAX_SIDE).contains(&side)
}

/// Whether `width × height` is a box a page can be fitted to.
#[must_use]
pub fn valid_dimensions(width: u32, height: u32) -> bool {
    valid_side(width) && valid_side(height)
}

/// Whether `text` is a usable alternative name: 1 to 64 characters of ASCII letters, digits, `_`,
/// `.` or `-`. Names print in CLI output, so the rule keeps them printable and short.
#[must_use]
pub fn valid_name(text: &str) -> bool {
    (1..=MAX_NAME_LENGTH).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-'))
}

/// Parses a plain decimal count: digits only, no sign, no unit.
#[must_use]
pub fn count(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Parses a byte size: a count with an optional unit `B`, `KiB`, `MiB` or `GiB`.
#[must_use]
pub fn size(text: &str) -> Option<u64> {
    let split = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());
    let (digits, unit) = text.split_at(split);
    let factor = match unit {
        "" | "B" => 1,
        "KiB" => 1_024,
        "MiB" => 1_048_576,
        "GiB" => 1_073_741_824,
        _ => return None,
    };
    count(digits)?.checked_mul(factor)
}

/// Parses a duration: a count with unit `ms` or `s`.
#[must_use]
pub fn duration(text: &str) -> Option<Duration> {
    if let Some(millis) = text.strip_suffix("ms") {
        return count(millis).map(Duration::from_millis);
    }
    let seconds = count(text.strip_suffix('s')?)?;
    seconds.checked_mul(1_000).map(Duration::from_millis)
}

/// Parses a `WxH` box, each side `1` to [`MAX_SIDE`].
#[must_use]
pub fn dimensions(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    let width = u32::try_from(count(width)?).ok()?;
    let height = u32::try_from(count(height)?).ok()?;
    valid_dimensions(width, height).then_some((width, height))
}
