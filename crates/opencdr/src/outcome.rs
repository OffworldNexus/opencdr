//! The outcome of one call as plain data (ARCH 14). A binding maps these fields one to one into its own objects; nothing
//! here knows a host. The `summary` is the one-line-plus-render record the conformance driver compares across surfaces,
//! so it is the only place the record is printed.
//!
//! [`guarded`] runs a call under `catch_unwind`: a panic anywhere in the host becomes `internal-error`, and the process
//! lives (SEC 1). The bindings build with `panic = "unwind"` (the `host` profile) so the catch is reachable.

use std::panic::{AssertUnwindSafe, catch_unwind};

use opencdr_host::Disarmed;
use opencdr_policy::{
    Alternatives, Code, LimitValue, Reason, Rejected, ReportName, UsageError, colour_name,
    input_bytes_refusal,
};

/// One call's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The document was disarmed.
    Disarmed(DisarmedRecord),
    /// The document was refused (or the host failed: `internal-error`).
    Rejected(RejectedRecord),
    /// The policy was wrong, before any input was read.
    Usage(UsageRecord),
}

/// A disarmed document: the output bytes and the report fields of [`Disarmed`], flattened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisarmedRecord {
    /// The output bytes; the only bytes a caller may release.
    pub bytes: Vec<u8>,
    /// The output format's stable name.
    pub format: &'static str,
    /// The winning alternative's 1-based position.
    pub matched_position: u8,
    /// The winning alternative's effective name.
    pub matched_name: String,
    /// Every page of the output.
    pub pages: Vec<PageRecord>,
    /// Whether the decoder fitted a page to its box.
    pub fitted: bool,
    /// Whether the decoder composited alpha onto the background.
    pub background_applied: bool,
    /// Metadata fields the decoder dropped (`0` when none).
    pub metadata_dropped: u8,
    /// The output's colour space.
    pub color_space: &'static str,
    /// The source colour the decoder read, `None` when the pages differ.
    pub source_color_space: Option<&'static str>,
    /// Whether the input had no colour description and was read as sRGB.
    pub source_color_assumed: bool,
    /// The tone mapping applied (never, in 0.1.x).
    pub tone_mapping_applied: Option<&'static str>,
    /// The gamut mapping applied, if any.
    pub gamut_mapping_applied: Option<&'static str>,
    /// The encoder's pinned name.
    pub encoder_name: String,
    /// The encoder's pinned version.
    pub encoder_version: String,
}

/// One page of a disarmed document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRecord {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Frames the page declares.
    pub frames: u32,
}

/// A refused document, as [`Rejected`] states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedRecord {
    /// The stable code.
    pub code: &'static str,
    /// The setting that changes it, when one does (snake_case, the policy's key).
    pub key: Option<&'static str>,
    /// The limit, with its unit.
    pub limit: Option<LimitValue>,
    /// The enabled outputs that could hold the request.
    pub allowed: Vec<&'static str>,
    /// The format named after identification, when there is one.
    pub input_format: Option<&'static str>,
    /// Why: the limit and the value that explains it.
    pub why: Option<String>,
    /// What to change.
    pub change: String,
    /// The full rendering every CLI and library prints.
    pub render: String,
    /// One entry per alternative, for `no-alternative-accepted`.
    pub reasons: Vec<ReasonRecord>,
}

/// One alternative's refusal of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReasonRecord {
    /// The 1-based position.
    pub position: u8,
    /// The effective name.
    pub name: String,
    /// The code.
    pub code: &'static str,
    /// The setting that changes it.
    pub key: Option<&'static str>,
    /// The limit.
    pub limit: Option<LimitValue>,
    /// The outputs that could hold the request.
    pub allowed: Vec<&'static str>,
    /// What to change.
    pub change: String,
}

/// A usage error: the message every surface prints, the offending key and the valid choices in the host's spelling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRecord {
    /// The rendered message, starting `error[usage]:`.
    pub message: String,
    /// The offending key, when there is one.
    pub key: Option<&'static str>,
    /// The valid choices.
    pub valid: Vec<&'static str>,
}

impl Outcome {
    /// The outcome of [`Engine::disarm`](crate::Engine::disarm).
    #[must_use]
    pub fn from_disarm(result: Result<Disarmed, Box<Rejected>>) -> Self {
        match result {
            Ok(done) => Self::Disarmed(DisarmedRecord::from(done)),
            Err(rejection) => Self::Rejected(RejectedRecord::from(rejection.as_ref())),
        }
    }

    /// The outcome of a policy that is wrong.
    #[must_use]
    pub fn from_usage(error: &UsageError) -> Self {
        Self::Usage(UsageRecord {
            message: error.to_string(),
            key: error.key(),
            valid: error.valid().to_vec(),
        })
    }

    /// The outcome of a host fault: `internal-error`, which names no input and no runtime text.
    #[must_use]
    pub fn internal() -> Self {
        Self::Rejected(RejectedRecord::from(&Rejected::new(Code::InternalError)))
    }

    /// The record of this outcome as text: a `disarmed` line with the report fields, a `rejected` line and the render, or
    /// a `usage` line and the message. The conformance driver prints it on every surface; the bindings never do.
    #[must_use]
    pub fn summary(&self) -> String {
        match self {
            Self::Disarmed(done) => done.summary(),
            Self::Rejected(rejected) => format!(
                "rejected code={} key={} limit={} allowed={} input_format={}\n{}",
                rejected.code,
                rejected.key.unwrap_or("-"),
                limit_text(rejected.limit),
                or_dash(&rejected.allowed.join(",")),
                rejected.input_format.unwrap_or("-"),
                rejected.render,
            ),
            Self::Usage(usage) => format!("usage\n{}", usage.message),
        }
    }
}

impl DisarmedRecord {
    fn summary(&self) -> String {
        let pages: Vec<String> = self
            .pages
            .iter()
            .map(|page| format!("{}x{}x{}", page.width, page.height, page.frames))
            .collect();
        format!(
            "disarmed bytes={} format={} matched={}:{} pages={} fitted={} background={} color={} source={} assumed={} tone={} gamut={} dropped={} encoder={}@{}",
            self.bytes.len(),
            self.format,
            self.matched_position,
            self.matched_name,
            pages.join(";"),
            flag(self.fitted),
            flag(self.background_applied),
            self.color_space,
            self.source_color_space.unwrap_or("-"),
            flag(self.source_color_assumed),
            self.tone_mapping_applied.unwrap_or("-"),
            self.gamut_mapping_applied.unwrap_or("-"),
            self.metadata_dropped,
            self.encoder_name,
            self.encoder_version,
        )
    }
}

impl From<Disarmed> for DisarmedRecord {
    fn from(done: Disarmed) -> Self {
        Self {
            bytes: done.bytes,
            format: done.format.name(),
            matched_position: done.matched.position(),
            matched_name: done.matched.name().to_owned(),
            pages: done
                .pages
                .iter()
                .map(|page| PageRecord {
                    width: page.width,
                    height: page.height,
                    frames: page.frames,
                })
                .collect(),
            fitted: done.fitted,
            background_applied: done.background_applied,
            metadata_dropped: done.metadata_dropped,
            color_space: colour_name(done.color_space),
            source_color_space: done.source_color_space.and_then(|source| source.name()),
            source_color_assumed: done.source_color_assumed,
            tone_mapping_applied: done.tone_mapping_applied.and_then(|mapping| mapping.name()),
            gamut_mapping_applied: done.gamut_mapping_applied.and_then(|gamut| gamut.name()),
            encoder_name: done.encoder.name.clone(),
            encoder_version: done.encoder.version.clone(),
        }
    }
}

impl From<&Rejected> for RejectedRecord {
    fn from(rejection: &Rejected) -> Self {
        Self {
            code: rejection.code().as_str(),
            key: rejection.key(),
            limit: rejection.limit(),
            allowed: rejection
                .allowed()
                .iter()
                .map(|format| format.name())
                .collect(),
            input_format: rejection.input_format(),
            why: rejection.why(),
            change: rejection.change(),
            render: rejection.render(),
            reasons: rejection.reasons().iter().map(ReasonRecord::from).collect(),
        }
    }
}

impl From<&Reason> for ReasonRecord {
    fn from(reason: &Reason) -> Self {
        Self {
            position: reason.position(),
            name: reason.name().to_owned(),
            code: reason.code().as_str(),
            key: reason.key(),
            limit: reason.limit(),
            allowed: reason
                .allowed()
                .iter()
                .map(|format| format.name())
                .collect(),
            change: reason.change().to_owned(),
        }
    }
}

/// Runs one call, turning a panic anywhere inside it into the `internal-error` outcome (SEC 1). The process lives and
/// the caller gets a rejection, never a partial output.
pub fn guarded(run: impl FnOnce() -> Outcome) -> Outcome {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|_| Outcome::internal())
}

/// The refusal of an input larger than its one alternative's `max_input_bytes`, decided from the length alone, so a
/// binding need not copy the input (SEC 3). For a list the attempts decide the outcome, so this returns `None` and the
/// caller copies the input and disarms.
#[must_use]
pub fn refuse_before_copy(alternatives: &Alternatives, input_len: u64) -> Option<Outcome> {
    let [only] = alternatives.as_slice() else {
        return None;
    };
    input_bytes_refusal(&only.policy().resolved_limits(), input_len)
        .map(|rejection| Outcome::from_disarm(Err(Box::new(rejection))))
}

/// A limit as its text in its key's unit: `-` for none.
fn limit_text(limit: Option<LimitValue>) -> String {
    match limit {
        None => "-".to_owned(),
        Some(LimitValue::Dimensions { width, height }) => format!("{width}x{height}"),
        Some(
            LimitValue::Bytes(scalar)
            | LimitValue::Milliseconds(scalar)
            | LimitValue::Fuel(scalar)
            | LimitValue::Pixels(scalar),
        ) => scalar.to_string(),
    }
}

fn flag(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn or_dash(text: &str) -> &str {
    if text.is_empty() { "-" } else { text }
}
