//! The file's own usage errors: the shape of the file, never a policy key's meaning (those are
//! [`UsageError`]s from `opencdr-policy`). Every message is a fixed text and names no content of the file.

use core::fmt;

use opencdr_policy::UsageError;

/// Why a policy file cannot be read. Every variant is a usage error: exit `2`, before any input is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    /// The file is not TOML. `line` is the 1-based line the parser stopped on (`0` when unknown). The parser's own
    /// message is dropped: it can quote the file.
    Syntax {
        /// The line of the syntax error.
        line: usize,
    },
    /// A known key whose value is not text, a whole number, a boolean or a list of text.
    ValueType {
        /// The key, from the policy's key table.
        key: &'static str,
    },
    /// Top-level keys and `[[alternative]]` tables in one file.
    MixedForms,
    /// `alternative` is present but is not a list of tables.
    AlternativeNotATable,
    /// A file of several alternatives read as one policy (`Policy::from_toml`).
    SeveralAlternatives,
    /// A policy the file names is wrong: the key, value or list rule that `Policy::from_pairs` or
    /// `Alternatives::new` reports.
    Usage(UsageError),
    /// The file is longer than `cap` bytes. Never read past the cap: a policy is a few hundred bytes.
    TooLarge {
        /// The cap, in bytes.
        cap: u64,
    },
    /// The file is not UTF-8 text.
    NotText,
    /// The file cannot be read.
    Unreadable,
}

impl FileError {
    /// What is wrong with the file, in one sentence, without the `error[usage]: ` prefix. For [`FileError::Usage`]
    /// this is the wrapped error's [`UsageError::what`]; its valid choices and notes stay on that error.
    #[must_use]
    pub fn what(&self) -> String {
        match self {
            Self::Syntax { line: 0 } => "the policy file is not valid TOML".to_owned(),
            Self::Syntax { line } => format!("the policy file is not valid TOML (line {line})"),
            Self::ValueType { key } => format!(
                "{key}: a value must be text, a whole number, true or false, or a list of text"
            ),
            Self::MixedForms => {
                "the policy file mixes top-level keys with [[alternative]] tables".to_owned()
            }
            Self::AlternativeNotATable => {
                "alternative must be a list of [[alternative]] tables".to_owned()
            }
            Self::SeveralAlternatives => {
                "the policy file holds several alternatives, and one policy was asked for"
                    .to_owned()
            }
            Self::Usage(error) => error.what(),
            Self::TooLarge { cap } => format!("the policy file is larger than {cap} bytes"),
            Self::NotText => "the policy file is not UTF-8 text".to_owned(),
            Self::Unreadable => "the policy file cannot be read".to_owned(),
        }
    }

    /// The key a [`FileError::ValueType`] names, which the text repeats on its `key:` row. A
    /// [`FileError::Usage`] keeps its key on the wrapped [`UsageError`].
    #[must_use]
    pub const fn key(&self) -> Option<&'static str> {
        match self {
            Self::ValueType { key } => Some(*key),
            _ => None,
        }
    }

    /// The fixed change that fixes the file, when the error has one. A [`FileError::Usage`] has its change on
    /// the wrapped [`UsageError`], which has none of its own: `None` here.
    #[must_use]
    pub const fn change(&self) -> Option<&'static str> {
        match self {
            Self::Syntax { line: 0 } => Some("fix its syntax"),
            Self::Syntax { .. } => Some("fix the syntax on that line"),
            Self::MixedForms => Some(
                "keep one form: top-level keys for one policy, or [[alternative]] tables for a list",
            ),
            Self::AlternativeNotATable => {
                Some("write each alternative as its own [[alternative]] table")
            }
            Self::SeveralAlternatives => Some("read it as a list of alternatives"),
            Self::TooLarge { .. } => Some("keep the policy under that size"),
            Self::Unreadable => Some("check its path"),
            Self::ValueType { .. } | Self::Usage(_) | Self::NotText => None,
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Usage(error) = self {
            // The wrapped error's text is rebuilt from its own accessors.
            return fmt::Display::fmt(error, f);
        }
        write!(f, "error[usage]: {}", self.what())?;
        if let Some(key) = self.key() {
            write!(f, "\n  key: {key}")?;
        }
        if let Some(change) = self.change() {
            write!(f, "\n  change: {change}")?;
        }
        Ok(())
    }
}

impl std::error::Error for FileError {}

impl From<UsageError> for FileError {
    fn from(error: UsageError) -> Self {
        Self::Usage(error)
    }
}
