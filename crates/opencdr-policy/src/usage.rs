//! The usage error: a policy that is wrong before any input is read (IMG-15, DX-2).
//!
//! A usage error is never a rejection. It names the key and the valid choices. It echoes the text
//! the developer typed only when that text is short printable ASCII, because a control or bidi
//! character in a flag or a file would otherwise reach the terminal.

use core::fmt;

use crate::key;

/// The longest text a usage error echoes back.
const ECHO_LIMIT: usize = 40;

/// Why a policy is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum UsageReason {
    /// A key this build does not have.
    UnknownKey,
    /// A key given twice in one list of pairs.
    DuplicateKey,
    /// An alternative with no `kind`.
    MissingKind,
    /// A value outside the closed set of its key, or out of its range.
    UnknownValue,
    /// An `input_formats` list with no format.
    EmptyInputFormats,
    /// A format this build does not decode for the alternative's kind.
    UnsupportedInputFormat,
    /// A colour space reserved until an ADR enables it.
    ReservedValue,
    /// A tone mapping reserved in 0.1.x (owner decision #258): only `none` is enabled.
    ToneMappingReserved,
    /// A list with no alternative.
    NoAlternatives,
    /// A list of more than eight alternatives.
    TooManyAlternatives,
    /// Two alternatives with the same effective name.
    DuplicateName,
    /// A name outside the allowed characters or length.
    InvalidName,
    /// `quality` set together with `lossless = true`.
    QualityWithLossless,
    /// `quality` set with an output that does not take it.
    QualityWithOutput,
    /// `lossless` set with an output that does not take it.
    LosslessWithOutput,
    /// `metadata_groups` given with no group in it.
    EmptyMetadataGroups,
    /// A group listed twice in `metadata_groups`.
    RepeatedGroup,
    /// `metadata_groups` set with a metadata mode that keeps nothing.
    GroupsWithoutKeep,
    /// `metadata` set to `keep` or `external` with no `metadata_groups`.
    GroupsRequired,
    /// A value nested deeper, a list longer or a text longer than the caps of a host (SEC 2).
    ValueTooLarge,
    /// `name` given as something other than text.
    NameNotText,
}

impl UsageReason {
    /// A short description that names no value.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::UnknownKey => "unknown policy key",
            Self::DuplicateKey => "a policy key is given twice",
            Self::MissingKind => "required in every alternative",
            Self::UnknownValue => "not one of the valid choices",
            Self::EmptyInputFormats => "input_formats names no format",
            Self::UnsupportedInputFormat => "this build does not decode that format",
            Self::ReservedValue => "reserved until an ADR enables it",
            Self::ToneMappingReserved => "reserved in 0.1.x",
            Self::NoAlternatives => "a policy list needs at least one alternative",
            Self::TooManyAlternatives => "a policy list holds at most eight alternatives",
            Self::DuplicateName => "alternative names must be unique in the list",
            Self::InvalidName => "an alternative name uses characters outside its rule",
            Self::QualityWithLossless => "quality cannot be set together with lossless",
            Self::QualityWithOutput => "quality applies to lossy WebP and JPEG, not this output",
            Self::LosslessWithOutput => "lossless applies only to WebP",
            Self::EmptyMetadataGroups => "metadata_groups names no group",
            Self::RepeatedGroup => "a group is named more than once",
            Self::GroupsWithoutKeep => "the groups keep fields only with metadata keep or external",
            Self::GroupsRequired => "metadata keep and external need metadata_groups",
            Self::ValueTooLarge => "a value is nested, long or large beyond its cap",
            Self::NameNotText => "name must be text",
        }
    }
}

/// A policy error, raised before any input is read. Its code is always `usage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageError {
    reason: UsageReason,
    key: Option<&'static str>,
    echoed: Option<String>,
    hint: Option<&'static str>,
    detail: Option<String>,
    valid: &'static [&'static str],
}

impl UsageError {
    /// A usage error for `reason`, naming `key` and the `valid` choices.
    #[must_use]
    pub const fn new(
        reason: UsageReason,
        key: Option<&'static str>,
        valid: &'static [&'static str],
    ) -> Self {
        Self {
            reason,
            key,
            echoed: None,
            hint: None,
            detail: None,
            valid,
        }
    }

    /// Echoes the developer's text, when it is short printable ASCII. Anything else is omitted.
    #[must_use]
    pub fn with_echo(mut self, text: &str) -> Self {
        let printable =
            text.len() <= ECHO_LIMIT && text.bytes().all(|byte| (0x20..=0x7E).contains(&byte));
        self.echoed = printable.then(|| text.to_owned());
        self
    }

    /// Adds a nearest-key hint, printed as `did you mean ...?`.
    #[must_use]
    pub const fn with_hint(mut self, hint: &'static str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Adds a detail that names the offending items, such as two alternatives' positions.
    #[must_use]
    pub fn with_detail(mut self, detail: String) -> Self {
        self.detail = Some(detail);
        self
    }

    /// The stable code of every usage error.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        "usage"
    }

    /// Why the policy is wrong.
    #[must_use]
    pub const fn reason(&self) -> UsageReason {
        self.reason
    }

    /// The key at fault, when one is.
    #[must_use]
    pub const fn key(&self) -> Option<&'static str> {
        self.key
    }

    /// What is wrong, in one sentence: the key at fault (when there is one) and [`UsageReason::describe`].
    /// The `error[usage]: ` prefix, the notes and the valid choices are the other parts of the text.
    #[must_use]
    pub fn what(&self) -> String {
        match self.key {
            Some(key) => format!("{key}: {}", self.reason.describe()),
            None => self.reason.describe().to_owned(),
        }
    }

    /// The detail that names the offending items, such as two alternatives' positions, when one was given.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    /// The developer's text, echoed when it was short printable ASCII.
    #[must_use]
    pub fn echoed(&self) -> Option<&str> {
        self.echoed.as_deref()
    }

    /// The nearest valid key, when the developer's key was close to one.
    #[must_use]
    pub const fn hint(&self) -> Option<&'static str> {
        self.hint
    }

    /// The valid choices, in the order the surface should list them.
    #[must_use]
    pub const fn valid(&self) -> &'static [&'static str] {
        self.valid
    }
}

impl UsageError {
    /// The parts in parentheses after [`UsageError::what`]: the developer's echoed value (`got "…"`) and the detail,
    /// joined by `; `. `None` when neither is present. Without the parentheses, this is the text of the notes.
    #[must_use]
    pub fn notes_clause(&self) -> Option<String> {
        let mut notes = Vec::new();
        if let Some(echo) = self.echoed() {
            notes.push(format!("got \"{echo}\""));
        }
        if let Some(detail) = self.detail() {
            notes.push(detail.to_owned());
        }
        if notes.is_empty() {
            None
        } else {
            Some(notes.join("; "))
        }
    }

    /// The hint sentence, `did you mean <key>?`, when the developer's key was close to a valid one.
    #[must_use]
    pub fn hint_clause(&self) -> Option<String> {
        self.hint().map(|hint| format!("did you mean {hint}?"))
    }

    /// The valid choices joined by `, `, when there are some. The `valid: ` label is the surface's own.
    #[must_use]
    pub fn valid_list(&self) -> Option<String> {
        if self.valid().is_empty() {
            None
        } else {
            Some(self.valid().join(", "))
        }
    }
}

impl UsageError {
    /// The one-line body of the error: what is wrong, the notes in parentheses, the hint and the valid choices, as
    /// `Display` prints them after `error[usage]: `. A surface that prints this text on one line matches every binding.
    #[must_use]
    pub fn body(&self) -> String {
        let mut text = self.what();
        if let Some(notes) = self.notes_clause() {
            text.push_str(&format!(" ({notes})"));
        }
        if let Some(hint) = self.hint_clause() {
            text.push_str(&format!("; {hint}"));
        }
        if let Some(valid) = self.valid_list() {
            text.push_str(&format!("; valid: {valid}"));
        }
        text
    }
}

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error[usage]: {}", self.body())
    }
}

impl std::error::Error for UsageError {}

/// The known key nearest to `text`, when it is within two edits: the hint for a mistyped key.
#[must_use]
pub fn nearest_key(text: &str) -> Option<&'static str> {
    nearest_in(text, key::ALL)
}

/// The entry of `list` nearest to `text`, when it is within two edits: the hint for a mistyped key of that spelling.
#[must_use]
pub fn nearest_in(text: &str, list: &'static [&'static str]) -> Option<&'static str> {
    list.iter()
        .map(|known| (edit_distance(text, known), *known))
        .min_by_key(|(distance, _)| *distance)
        .filter(|(distance, _)| *distance <= 2)
        .map(|(_, known)| known)
}

/// The Levenshtein distance between two strings, over characters.
fn edit_distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut row: Vec<usize> = (0..=right.len()).collect();
    for (index, left_char) in left.chars().enumerate() {
        let mut next = vec![index.saturating_add(1)];
        for (column, right_char) in right.iter().enumerate() {
            let cost = usize::from(left_char != *right_char);
            let diagonal = row.get(column).copied().unwrap_or(0).saturating_add(cost);
            let above = row
                .get(column.saturating_add(1))
                .copied()
                .unwrap_or(usize::MAX)
                .saturating_add(1);
            let before = next.last().copied().unwrap_or(0).saturating_add(1);
            next.push(diagonal.min(above).min(before));
        }
        row = next;
    }
    row.last().copied().unwrap_or(usize::MAX)
}
