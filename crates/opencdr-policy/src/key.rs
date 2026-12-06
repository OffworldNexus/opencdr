//! The policy key spellings, defined once. The CLI flags, `policy.toml`, the Python keywords
//! (`snake_case`), the Node options (`camelCase`) and the Rust builder methods all name a key by
//! these strings, and [`Policy::from_pairs`](crate::Policy::from_pairs) is the one parser of them.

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

/// Every key, in documentation order.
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

/// The CLI flag of a key, such as `--max-dimensions`. Empty for a name that is not a key.
#[must_use]
pub fn flag(key: &str) -> String {
    if ALL.contains(&key) {
        format!("--{}", key.replace('_', "-"))
    } else {
        String::new()
    }
}
