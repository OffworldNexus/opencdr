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

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { line: 0 } => {
                f.write_str("error[usage]: the policy file is not valid TOML\n  change: fix its syntax")
            }
            Self::Syntax { line } => write!(
                f,
                "error[usage]: the policy file is not valid TOML (line {line})\n  change: fix the syntax on that line"
            ),
            Self::ValueType { key } => write!(
                f,
                "error[usage]: {key}: a value must be text, a whole number, true or false, or a list of text\n  key: {key}"
            ),
            Self::MixedForms => f.write_str(
                "error[usage]: the policy file mixes top-level keys with [[alternative]] tables\n  change: keep one form: top-level keys for one policy, or [[alternative]] tables for a list",
            ),
            Self::AlternativeNotATable => f.write_str(
                "error[usage]: alternative must be a list of [[alternative]] tables\n  change: write each alternative as its own [[alternative]] table",
            ),
            Self::SeveralAlternatives => f.write_str(
                "error[usage]: the policy file holds several alternatives, and one policy was asked for\n  change: read it as a list of alternatives",
            ),
            Self::Usage(error) => fmt::Display::fmt(error, f),
            Self::TooLarge { cap } => write!(
                f,
                "error[usage]: the policy file is larger than {} bytes\n  change: keep the policy under that size",
                cap
            ),
            Self::NotText => f.write_str("error[usage]: the policy file is not UTF-8 text"),
            Self::Unreadable => f.write_str("error[usage]: the policy file cannot be read\n  change: check its path"),
        }
    }
}

impl std::error::Error for FileError {}

impl From<UsageError> for FileError {
    fn from(error: UsageError) -> Self {
        Self::Usage(error)
    }
}
