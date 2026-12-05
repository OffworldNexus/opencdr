//! The typed rejection (design §1, ADR-0001 decision 8, DX-2): every outcome that is not `Disarmed`
//! has a stable code, what happened, why (the limit and the page that exceeded it, when one did),
//! and the change that fixes it. No rejection carries input bytes, file names, metadata values or
//! runtime error text.
//!
//! [`Rejected::render`] is the text every surface prints, in the shape of `docs/policy.md` and
//! `docs/reference/rejections.md`.

use core::fmt;

use crate::formats::Format;
use crate::key;
use crate::kind::Kind;
use crate::limit::LimitValue;

/// A stable rejection code. The strings are the wire vocabulary of every surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Code {
    /// The identified format cannot be read as the alternative's kind.
    KindNotAllowed,
    /// The identified format is not in the alternative's `input_formats`.
    FormatNotAllowed,
    /// The identify guest matched no format it knows.
    UnknownFormat,
    /// Recognised, but OpenCDR has no decoder for it.
    UnsupportedFormat,
    /// A supported format using a feature outside the safe subset.
    UnsupportedInput,
    /// A recognised format with broken structure.
    MalformedInput,
    /// A page over `max_dimensions` under `oversize = reject`.
    DimensionsExceeded,
    /// A page over `max_pixels` under `oversize = reject`.
    PixelsExceeded,
    /// Several pages, and the kind is not `pages`.
    PagesNotAllowed,
    /// Animated input, and the kind is not `animation`.
    AnimationNotAllowed,
    /// The source has alpha, the channels have none, and `background = reject`.
    AlphaNotAllowed,
    /// The input is over `max_input_bytes`.
    InputBytesExceeded,
    /// The decoded IR stream is over `max_ir_bytes`.
    IrBytesExceeded,
    /// The output is over `max_output_bytes`.
    OutputBytesExceeded,
    /// A VM needs more memory than `max_memory`.
    MemoryExceeded,
    /// A VM needs more CPU than `max_fuel`.
    FuelExceeded,
    /// An attempt ran past `max_time`.
    TimeExceeded,
    /// The output cannot hold the request.
    OutputNotAvailable,
    /// Every alternative of a list refused the input.
    NoAlternativeAccepted,
    /// The verifier refused the decoder's output.
    InvalidIr,
    /// A fault inside OpenCDR.
    InternalError,
}

impl Code {
    /// Every code, in documentation order.
    pub const ALL: [Self; 21] = [
        Self::KindNotAllowed,
        Self::FormatNotAllowed,
        Self::UnknownFormat,
        Self::UnsupportedFormat,
        Self::UnsupportedInput,
        Self::MalformedInput,
        Self::DimensionsExceeded,
        Self::PixelsExceeded,
        Self::PagesNotAllowed,
        Self::AnimationNotAllowed,
        Self::AlphaNotAllowed,
        Self::InputBytesExceeded,
        Self::IrBytesExceeded,
        Self::OutputBytesExceeded,
        Self::MemoryExceeded,
        Self::FuelExceeded,
        Self::TimeExceeded,
        Self::OutputNotAvailable,
        Self::NoAlternativeAccepted,
        Self::InvalidIr,
        Self::InternalError,
    ];

    /// The stable string of this code.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::KindNotAllowed => "kind-not-allowed",
            Self::FormatNotAllowed => "format-not-allowed",
            Self::UnknownFormat => "unknown-format",
            Self::UnsupportedFormat => "unsupported-format",
            Self::UnsupportedInput => "unsupported-input",
            Self::MalformedInput => "malformed-input",
            Self::DimensionsExceeded => "dimensions-exceeded",
            Self::PixelsExceeded => "pixels-exceeded",
            Self::PagesNotAllowed => "pages-not-allowed",
            Self::AnimationNotAllowed => "animation-not-allowed",
            Self::AlphaNotAllowed => "alpha-not-allowed",
            Self::InputBytesExceeded => "input-bytes-exceeded",
            Self::IrBytesExceeded => "ir-bytes-exceeded",
            Self::OutputBytesExceeded => "output-bytes-exceeded",
            Self::MemoryExceeded => "memory-exceeded",
            Self::FuelExceeded => "fuel-exceeded",
            Self::TimeExceeded => "time-exceeded",
            Self::OutputNotAvailable => "output-not-available",
            Self::NoAlternativeAccepted => "no-alternative-accepted",
            Self::InvalidIr => "invalid-ir",
            Self::InternalError => "internal-error",
        }
    }

    /// The exit status of a rejection with this code: `4` for `internal-error`, else `3`.
    #[must_use]
    pub const fn exit_status(self) -> u8 {
        match self {
            Self::InternalError => 4,
            _ => 3,
        }
    }

    /// What happened, in words that name no value and no file content.
    const fn describe(self) -> &'static str {
        match self {
            Self::KindNotAllowed => "the input cannot be read as this kind",
            Self::FormatNotAllowed => "the input's format is not in input_formats",
            Self::UnknownFormat => "the input matches no format OpenCDR knows",
            Self::UnsupportedFormat => "the input is a recognised format OpenCDR cannot decode",
            Self::UnsupportedInput => "the input uses a feature outside the supported subset",
            Self::MalformedInput => "the input is a recognised format with broken structure",
            Self::DimensionsExceeded => "a page is larger than max_dimensions",
            Self::PixelsExceeded => "a page has more pixels than max_pixels",
            Self::PagesNotAllowed => "the input has several pages and the kind is not pages",
            Self::AnimationNotAllowed => "the input is animated and the kind is not animation",
            Self::AlphaNotAllowed => {
                "the input has alpha, the channels have none, and background is reject"
            }
            Self::InputBytesExceeded => "the input is larger than max_input_bytes",
            Self::IrBytesExceeded => "the decoded picture is larger than max_ir_bytes",
            Self::OutputBytesExceeded => "the output is larger than max_output_bytes",
            Self::MemoryExceeded => "a decoder or encoder needs more memory than max_memory",
            Self::FuelExceeded => "a decoder or encoder needs more CPU than max_fuel",
            Self::TimeExceeded => "the attempt ran past max_time",
            Self::OutputNotAvailable => "the output cannot hold the request",
            Self::NoAlternativeAccepted => "no alternative of the list accepts the input",
            Self::InvalidIr => "the decoder's output failed verification",
            Self::InternalError => "a fault inside OpenCDR",
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One alternative's refusal, listed under [`Code::NoAlternativeAccepted`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    position: u8,
    name: String,
    code: Code,
    key: Option<&'static str>,
    limit: Option<LimitValue>,
    allowed: Vec<Format>,
    what: String,
    why: Option<String>,
    change: String,
}

impl Reason {
    /// The reason of the alternative at `position` (1-based) named `name`, from its rejection.
    #[must_use]
    pub fn new(position: u8, name: &str, rejected: &Rejected) -> Self {
        Self {
            position,
            name: name.to_owned(),
            code: rejected.code,
            key: rejected.key,
            limit: rejected.limit,
            allowed: rejected.allowed.clone(),
            what: rejected.what(),
            why: rejected.why(),
            change: rejected.change(),
        }
    }

    /// The 1-based position of the alternative.
    #[must_use]
    pub const fn position(&self) -> u8 {
        self.position
    }

    /// The effective name of the alternative.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The code of this alternative's refusal.
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// The key that changes this refusal, when one does.
    #[must_use]
    pub const fn key(&self) -> Option<&'static str> {
        self.key
    }

    /// The limit of this refusal, when it has one.
    #[must_use]
    pub const fn limit(&self) -> Option<LimitValue> {
        self.limit
    }

    /// The enabled outputs that could hold the request.
    #[must_use]
    pub fn allowed(&self) -> &[Format] {
        &self.allowed
    }

    /// The change that fixes this alternative's refusal.
    #[must_use]
    pub fn change(&self) -> &str {
        &self.change
    }
}

/// A rejection: the code, what happened, the setting that changes it and the values that explain
/// it. `reasons` is set only for `no-alternative-accepted`.
///
/// # Examples
///
/// The rendering a HEIC input gets, in the shape of `docs/reference/rejections.md`:
///
/// ```
/// use opencdr_policy::{Code, Rejected};
///
/// let rejected = Rejected::new(Code::UnsupportedFormat).with_input_format("heic");
/// assert_eq!(
///     rejected.render(),
///     "error[unsupported-format]: the input is heic, which OpenCDR recognises but does not decode\n  change: send a JPEG or PNG copy; no OpenCDR setting changes this"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejected {
    code: Code,
    key: Option<&'static str>,
    limit: Option<LimitValue>,
    allowed: Vec<Format>,
    input_format: Option<&'static str>,
    kind: Option<Kind>,
    page: Option<(u32, u32)>,
    value: Option<&'static str>,
    output: Option<Format>,
    reasons: Vec<Reason>,
}

impl Rejected {
    /// A rejection with `code` and nothing else yet.
    #[must_use]
    pub const fn new(code: Code) -> Self {
        Self {
            code,
            key: None,
            limit: None,
            allowed: Vec::new(),
            input_format: None,
            kind: None,
            page: None,
            value: None,
            output: None,
            reasons: Vec::new(),
        }
    }

    /// The `no-alternative-accepted` rejection of a list, one reason per alternative in order.
    #[must_use]
    pub fn no_alternative(reasons: Vec<Reason>) -> Self {
        let mut rejected = Self::new(Code::NoAlternativeAccepted);
        rejected.reasons = reasons;
        rejected
    }

    /// Names the setting that changes this rejection.
    #[must_use]
    pub const fn with_key(mut self, key: &'static str) -> Self {
        self.key = Some(key);
        self
    }

    /// Records the limit that was exceeded, with its unit.
    #[must_use]
    pub const fn with_limit(mut self, limit: LimitValue) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Lists the enabled outputs that could hold the request.
    #[must_use]
    pub fn with_allowed(mut self, allowed: Vec<Format>) -> Self {
        self.allowed = allowed;
        self
    }

    /// Names the format the identify guest (or the TIFF decoder's status 11) reported.
    #[must_use]
    pub const fn with_input_format(mut self, name: &'static str) -> Self {
        self.input_format = Some(name);
        self
    }

    /// Records the kind the alternative asked for.
    #[must_use]
    pub const fn with_kind(mut self, kind: Kind) -> Self {
        self.kind = Some(kind);
        self
    }

    /// Records the size of the page that exceeded a cap.
    #[must_use]
    pub const fn with_page(mut self, width: u32, height: u32) -> Self {
        self.page = Some((width, height));
        self
    }

    /// Records the requested value of the setting, such as `16` for `bit_depth`.
    #[must_use]
    pub const fn with_value(mut self, value: &'static str) -> Self {
        self.value = Some(value);
        self
    }

    /// Records the output the request was made for.
    #[must_use]
    pub const fn with_output(mut self, output: Format) -> Self {
        self.output = Some(output);
        self
    }

    /// The code.
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// The key that changes this rejection, when one does.
    #[must_use]
    pub const fn key(&self) -> Option<&'static str> {
        self.key
    }

    /// The limit, with its unit, when there is one.
    #[must_use]
    pub const fn limit(&self) -> Option<LimitValue> {
        self.limit
    }

    /// The enabled outputs that could hold the request.
    #[must_use]
    pub fn allowed(&self) -> &[Format] {
        &self.allowed
    }

    /// The format named after identification.
    #[must_use]
    pub const fn input_format(&self) -> Option<&'static str> {
        self.input_format
    }

    /// The kind the alternative asked for, when the refusal depends on it.
    #[must_use]
    pub const fn kind(&self) -> Option<Kind> {
        self.kind
    }

    /// The size of the page that exceeded a cap, when known.
    #[must_use]
    pub const fn page(&self) -> Option<(u32, u32)> {
        self.page
    }

    /// The per-alternative reasons; empty unless the code is `no-alternative-accepted`.
    #[must_use]
    pub fn reasons(&self) -> &[Reason] {
        &self.reasons
    }

    /// What happened, in one sentence that names the setting or format involved.
    #[must_use]
    pub fn what(&self) -> String {
        match self.code {
            Code::KindNotAllowed => match self.kind {
                Some(kind) => format!("the input cannot be read as kind = {}", kind.name()),
                None => self.code_text(),
            },
            Code::FormatNotAllowed => match self.input_format {
                Some(format) => format!("the input is {format}, which input_formats does not list"),
                None => self.code_text(),
            },
            Code::UnsupportedFormat => match self.input_format {
                Some("raw") => "camera RAW has no decoder (input_format raw)".to_owned(),
                Some(format) => {
                    format!("the input is {format}, which OpenCDR recognises but does not decode")
                }
                None => self.code_text(),
            },
            Code::PagesNotAllowed => match self.kind {
                Some(kind) => format!("the input has several pages, kind = {}", kind.name()),
                None => self.code_text(),
            },
            Code::AnimationNotAllowed => match self.kind {
                Some(Kind::Image) => {
                    "the input is animated; kind = image accepts one still image".to_owned()
                }
                Some(kind) => format!(
                    "the input is animated; kind = {} does not take animation",
                    kind.name()
                ),
                None => self.code_text(),
            },
            Code::OutputNotAvailable => self.output_text(),
            Code::NoAlternativeAccepted => format!(
                "none of the {} alternatives accepts this input",
                self.reasons.len()
            ),
            _ => self.code_text(),
        }
    }

    /// The limit and the page that exceeded it, when the rejection has a limit.
    #[must_use]
    pub fn why(&self) -> Option<String> {
        let (Some(key), Some(limit)) = (self.key, self.limit) else {
            return None;
        };
        let mut text = format!("{key} is {limit}");
        if let Some((width, height)) = self.page {
            text.push_str(&format!("; the page is {width}x{height}"));
        }
        Some(text)
    }

    /// What changes the outcome: a concrete setting, a format or kind to use, or the statement that
    /// no setting changes it.
    #[must_use]
    pub fn change(&self) -> String {
        match self.code {
            Code::KindNotAllowed => {
                "--kind pages, or another kind the input can be read as".to_owned()
            }
            Code::FormatNotAllowed => match self.input_format {
                Some(format) => {
                    format!("add {format} to input_formats: --input-formats <list>,{format}")
                }
                None => "add its format to --input-formats".to_owned(),
            },
            Code::UnknownFormat => format!(
                "use an input in a supported format: {}",
                Format::NAMES.join(", ")
            ),
            Code::UnsupportedFormat => {
                "send a JPEG or PNG copy; no OpenCDR setting changes this".to_owned()
            }
            Code::UnsupportedInput => {
                "send a file within the supported subset of its format".to_owned()
            }
            Code::MalformedInput => "none: the file is broken".to_owned(),
            Code::DimensionsExceeded => "--oversize fit, or a larger --max-dimensions".to_owned(),
            Code::PixelsExceeded => "--oversize fit, or a larger --max-pixels".to_owned(),
            Code::PagesNotAllowed => {
                "--kind pages, with a multi-page output (TIFF, once it ships)".to_owned()
            }
            Code::AnimationNotAllowed => "--kind animation".to_owned(),
            Code::AlphaNotAllowed => "--background #ffffff, or --channels rgba".to_owned(),
            Code::OutputNotAvailable => self.output_change(),
            Code::NoAlternativeAccepted => "see the change of each alternative".to_owned(),
            Code::InvalidIr | Code::InternalError => {
                "report the input's format and size".to_owned()
            }
            _ => match self.key {
                Some(key) => format!("a larger {}", key::flag(key)),
                None => "a larger value of the cap".to_owned(),
            },
        }
    }

    /// The multi-line rendering every surface prints, in the shape of `docs/policy.md`.
    #[must_use]
    pub fn render(&self) -> String {
        let mut text = format!("error[{}]: {}", self.code, self.what());
        if self.code == Code::NoAlternativeAccepted {
            for reason in &self.reasons {
                text.push_str(&format!(
                    "\n  {} {}: {}: {}",
                    reason.position, reason.name, reason.code, reason.what
                ));
                if let Some(why) = &reason.why {
                    text.push_str(&format!(" ({why})"));
                }
                text.push_str(&format!("\n    change: {}", reason.change));
            }
            return text;
        }
        if let Some(why) = self.why() {
            text.push_str(&format!("\n  why: {why}"));
        }
        text.push_str(&format!("\n  change: {}", self.change()));
        text
    }

    /// The description of the code, used when no detail is known.
    fn code_text(&self) -> String {
        self.code.describe().to_owned()
    }

    /// The sentence for an output the request cannot use.
    fn output_text(&self) -> String {
        match (self.key, self.output) {
            (Some(key::OUTPUT_FORMAT), Some(output)) if self.allowed.is_empty() => {
                format!(
                    "output_format {} is not available in this release",
                    output.name()
                )
            }
            (Some(key::OUTPUT_FORMAT), Some(output)) => match self.kind {
                Some(kind) => format!(
                    "output_format {} cannot hold kind = {}",
                    output.name(),
                    kind.name()
                ),
                None => format!("output_format {} cannot hold this request", output.name()),
            },
            (Some(key::OUTPUT_FORMAT), None) => {
                "output_format is not available in this release".to_owned()
            }
            (Some(key::BIT_DEPTH), Some(output)) => format!(
                "bit_depth {} is not available for {}",
                self.value.unwrap_or("this"),
                output.name()
            ),
            (Some(key::CHANNELS), Some(output)) => format!(
                "channels {} are not available for {}",
                self.value.unwrap_or("this"),
                output.name()
            ),
            (Some(key::TONE_MAPPING), _) => {
                "HDR input needs tone mapping, and tone_mapping is none".to_owned()
            }
            _ => "the output cannot hold this request".to_owned(),
        }
    }

    /// The concrete change for an output the request cannot use: the setting that the output can
    /// hold, and the enabled outputs that can hold it, joined with `, or`.
    fn output_change(&self) -> String {
        let mut options: Vec<String> = Vec::new();
        match self.key {
            Some(key::BIT_DEPTH) => options.push("--bit-depth 8".to_owned()),
            Some(key::CHANNELS) => options.push("--channels rgb".to_owned()),
            _ => {}
        }
        options.extend(
            self.allowed
                .iter()
                .map(|output| format!("--output-format {}", output.name())),
        );
        if options.is_empty() {
            "none in this release".to_owned()
        } else {
            options.join(", or ")
        }
    }
}

impl fmt::Display for Rejected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render())
    }
}

impl std::error::Error for Rejected {}
