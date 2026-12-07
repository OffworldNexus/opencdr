//! The policy key spellings, defined once. The CLI flags and `policy.toml` spell a key in snake_case; each host reads
//! keys in exactly one spelling: Python in snake_case, Node in camelCase (`maxDimensions`), and the Rust builder names
//! them by method. [`Policy::from_pairs`](crate::Policy::from_pairs) is the text parser of the CLI and `policy.toml`;
//! [`Policy::from_values`](crate::Policy::from_values) takes the host's [`Spelling`].

/// The name of an alternative.
pub const NAME: &str = "name";
/// The shape of result an alternative accepts.
pub const KIND: &str = "kind";
/// The input formats an alternative accepts.
pub const INPUT_FORMATS: &str = "input_formats";
/// The box each page is fitted to, `WxH`.
pub const MAX_DIMENSIONS: &str = "max_dimensions";
/// The output pixels of one page.
pub const MAX_PIXELS: &str = "max_pixels";
/// `fit` or `reject` for a page over its box.
pub const OVERSIZE: &str = "oversize";
/// The channels of the output.
pub const CHANNELS: &str = "channels";
/// The bits per channel of the output.
pub const BIT_DEPTH: &str = "bit_depth";
/// The colour space of the output.
pub const COLOR_SPACE: &str = "color_space";
/// The tone mapping of HDR input.
pub const TONE_MAPPING: &str = "tone_mapping";
/// The background colour that flattens alpha, or `reject`.
pub const BACKGROUND: &str = "background";
/// The metadata mode.
pub const METADATA: &str = "metadata";
/// The metadata groups a policy keeps, as a comma-separated list. `keep` and `external` need it,
/// and it needs one of them.
///
/// The shipped (Lean) verifier enforces which fields may appear (`VerifierParams.meta_fields`): a `Meta`
/// frame outside the mask is `invalid-ir`. It is an upper bound: which in-mask fields are present is up
/// to an honest decoder. (The Rust reference check lands with #133; the proofs T1/T2 are #87.)
pub const METADATA_GROUPS: &str = "metadata_groups";
/// The output encoding.
pub const OUTPUT_FORMAT: &str = "output_format";
/// The lossy WebP quality.
pub const QUALITY: &str = "quality";
/// Lossless WebP.
pub const LOSSLESS: &str = "lossless";
/// The byte cap on the input.
pub const MAX_INPUT_BYTES: &str = "max_input_bytes";
/// The byte cap on the decoded IR stream.
pub const MAX_IR_BYTES: &str = "max_ir_bytes";
/// The byte cap on the output.
pub const MAX_OUTPUT_BYTES: &str = "max_output_bytes";
/// The memory cap of each VM.
pub const MAX_MEMORY: &str = "max_memory";
/// The CPU cap of each VM, in fuel units.
pub const MAX_FUEL: &str = "max_fuel";
/// The wall-clock backstop of each attempt.
pub const MAX_TIME: &str = "max_time";

/// Every key, in documentation order, in the snake_case spelling of the CLI and `policy.toml`.
pub const ALL: &[&str] = &[
    NAME,
    KIND,
    INPUT_FORMATS,
    MAX_DIMENSIONS,
    MAX_PIXELS,
    OVERSIZE,
    CHANNELS,
    BIT_DEPTH,
    COLOR_SPACE,
    TONE_MAPPING,
    BACKGROUND,
    METADATA,
    METADATA_GROUPS,
    OUTPUT_FORMAT,
    QUALITY,
    LOSSLESS,
    MAX_INPUT_BYTES,
    MAX_IR_BYTES,
    MAX_OUTPUT_BYTES,
    MAX_MEMORY,
    MAX_FUEL,
    MAX_TIME,
];

/// The camelCase spelling of each key of [`ALL`], in the same order (the Node host's spelling).
pub const CAMEL_ALL: &[&str] = &[
    "name",
    "kind",
    "inputFormats",
    "maxDimensions",
    "maxPixels",
    "oversize",
    "channels",
    "bitDepth",
    "colorSpace",
    "toneMapping",
    "background",
    "metadata",
    "metadataGroups",
    "outputFormat",
    "quality",
    "lossless",
    "maxInputBytes",
    "maxIrBytes",
    "maxOutputBytes",
    "maxMemory",
    "maxFuel",
    "maxTime",
];

/// The spelling a host reads its policy keys in. One per host: a key in the other spelling is a usage error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spelling {
    /// `max_dimensions`: the CLI, `policy.toml` and the Python keywords.
    Snake,
    /// `maxDimensions`: the Node options.
    Camel,
}

impl Spelling {
    /// Every key of this spelling, in documentation order.
    #[must_use]
    pub const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Snake => ALL,
            Self::Camel => CAMEL_ALL,
        }
    }

    /// The other spelling, which a host refuses with a did-you-mean hint.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::Snake => Self::Camel,
            Self::Camel => Self::Snake,
        }
    }
}

/// The key a spelling names, as its snake_case key. `None` for a name that is not a key of this spelling.
#[must_use]
pub fn canonical(text: &str, spelling: Spelling) -> Option<&'static str> {
    let index = spelling.keys().iter().position(|known| *known == text)?;
    ALL.get(index).copied()
}

/// The snake_case `key` in `spelling`: the key a result names, in the host's own spelling. `None` for a name that is not a key.
#[must_use]
pub fn spelled(key: &str, spelling: Spelling) -> Option<&'static str> {
    let index = ALL.iter().position(|known| *known == key)?;
    spelling.keys().get(index).copied()
}

/// The key of the other spelling that a mistyped `text` is (`max_dimensions` for a Node host, `maxDimensions` for a
/// Python one), when `text` is exactly a key of the other spelling.
#[must_use]
pub fn swapped(text: &str, spelling: Spelling) -> Option<&'static str> {
    let other = spelling.other().keys();
    let index = other.iter().position(|known| *known == text)?;
    spelling.keys().get(index).copied()
}

/// The long spelling of a key, without its `--`: `max_dimensions` is `max-dimensions`. The one place `_` becomes `-`.
#[must_use]
pub fn long(key: &str) -> String {
    key.replace('_', "-")
}

/// The key a long spelling names, when it is one of [`ALL`]: `max-dimensions` is `max_dimensions`.
#[must_use]
pub fn from_long(name: &str) -> Option<&'static str> {
    ALL.iter().copied().find(|known| long(known) == name)
}

/// The key a mistyped long spelling is nearest to (within two edits), for the CLI's `did you mean` hint. An exact
/// spelling is its own key.
#[must_use]
pub fn nearest_long(name: &str) -> Option<&'static str> {
    from_long(name).or_else(|| crate::usage::nearest_key(&name.replace('-', "_")))
}

/// The CLI flag of a key, such as `--max-dimensions`. Empty for a name that is not a key.
#[must_use]
pub fn flag(key: &str) -> String {
    if ALL.contains(&key) {
        format!("--{}", long(key))
    } else {
        String::new()
    }
}

/// What a key takes and what it defaults to, for the help text and the reference: `(key, values, default)`. Every key of
/// [`ALL`] has one row (a test checks it), so no surface lists a key it cannot describe.
pub const HELP: &[(&str, &str, &str)] = &[
    (
        NAME,
        "text of 1 to 64 letters, digits, _ . or -, unique in the list",
        "its 1-based position",
    ),
    (
        KIND,
        "image | pages | animation",
        "none: required in every alternative",
    ),
    (
        INPUT_FORMATS,
        "png, jpeg, gif, webp, bmp, tiff (comma-separated)",
        "every format the kind reads",
    ),
    (
        MAX_DIMENSIONS,
        "WxH, the box each page is fitted to, e.g. 2048x2048",
        "the output's side limit",
    ),
    (
        MAX_PIXELS,
        "a count of output pixels per page",
        "the box's area",
    ),
    (
        OVERSIZE,
        "fit | reject",
        "fit: scale a page down into its box",
    ),
    (
        CHANNELS,
        "auto | gray | gray-alpha | rgb | rgba",
        "auto: alpha if the source has it, else rgb",
    ),
    (BIT_DEPTH, "8 | 16", "8"),
    (COLOR_SPACE, "srgb | display-p3", "srgb"),
    (TONE_MAPPING, "none", "none"),
    (BACKGROUND, "#RRGGBB | reject", "#ffffff"),
    (
        METADATA,
        "none | keep (external is not written in this release)",
        "none",
    ),
    (
        METADATA_GROUPS,
        "camera, lens, author, capture-time, exposure, gps (comma-separated)",
        "none: keep needs one",
    ),
    (
        OUTPUT_FORMAT,
        "webp | png | jpeg | tiff (png only in this release)",
        "the first offered output that holds the kind (png for image and animation in this build; tiff for pages)",
    ),
    (
        QUALITY,
        "1 to 100, lossy WebP and JPEG",
        "70 for WebP, 75 for JPEG",
    ),
    (LOSSLESS, "takes no value: lossless WebP", "false"),
    (
        MAX_INPUT_BYTES,
        "a size such as 64MiB",
        "generated from the model (see budget image)",
    ),
    (
        MAX_IR_BYTES,
        "a size such as 1GiB",
        "generated from the model (see budget image)",
    ),
    (
        MAX_OUTPUT_BYTES,
        "a size such as 256MiB",
        "generated from the model (see budget image)",
    ),
    (
        MAX_MEMORY,
        "a size such as 256MiB, per VM",
        "generated from the model (see budget image)",
    ),
    (
        MAX_FUEL,
        "a count of fuel units, per VM",
        "generated from the model (see budget image)",
    ),
    (
        MAX_TIME,
        "a duration such as 10s, per attempt",
        "30 s per attempt",
    ),
];

#[cfg(test)]
mod tests {
    use super::{ALL, MAX_DIMENSIONS, flag, from_long, long, nearest_long};

    #[test]
    fn every_key_has_one_long_spelling_that_reads_back_to_it() {
        for known in ALL {
            assert_eq!(from_long(&long(known)), Some(*known));
            assert_eq!(flag(known), format!("--{}", long(known)));
        }
    }

    #[test]
    fn a_name_that_is_not_a_key_has_no_key_and_no_flag() {
        assert_eq!(from_long("max_dimensions"), None);
        assert_eq!(from_long("frob"), None);
        assert!(flag("frob").is_empty());
    }

    #[test]
    fn a_mistyped_long_spelling_is_nearest_to_its_key() {
        assert_eq!(nearest_long("max-dimensons"), Some(MAX_DIMENSIONS));
        assert_eq!(nearest_long("max-dimensions"), Some(MAX_DIMENSIONS));
        assert_eq!(nearest_long("zzzzzzzz"), None);
    }
}
