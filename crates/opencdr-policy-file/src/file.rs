//! Reading the file's tables into text pairs, and the two typed entry points built on
//! `Policy::from_pairs` (the one parser of every key).

use opencdr_policy::{Alternatives, Policy, UsageError, key};
use toml::{Table, Value};

use std::io::Read;

use crate::error::FileError;

/// One alternative's `(key, value)` text, in the file's order (sorted by key, as TOML tables are).
pub type Pairs = Vec<(String, String)>;

/// The table that holds the `[[alternative]]` list.
const ALTERNATIVE: &str = "alternative";

/// Typed reads of a policy file. A `Policy` is read from a file of one alternative, an `Alternatives` from any file.
///
/// # Examples
///
/// ```
/// use opencdr_policy::{Alternatives, Kind, Policy};
/// use opencdr_policy_file::FromToml;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let policy = Policy::from_toml("kind = \"image\"\nmax_dimensions = \"2048x2048\"\n")?;
/// assert_eq!(policy.kind(), Kind::Image);
/// let list = Alternatives::from_toml(
///     "[[alternative]]\nname = \"photo\"\nkind = \"image\"\n\n[[alternative]]\nname = \"scan\"\nkind = \"pages\"\n",
/// )?;
/// assert_eq!(list.as_slice().len(), 2);
/// # Ok(())
/// # }
/// ```
pub trait FromToml: Sized {
    /// Parses `text` into this type.
    ///
    /// # Errors
    ///
    /// A [`FileError`] for a file that is not TOML, a value of the wrong type, a mixed shape, or any rule
    /// `Policy::from_pairs` and `Alternatives::new` check. Nothing from the file's text is in the error.
    fn from_toml(text: &str) -> Result<Self, FileError>;
}

impl FromToml for Policy {
    fn from_toml(text: &str) -> Result<Self, FileError> {
        let mut lists = read_pairs(text)?;
        if lists.len() > 1 {
            return Err(FileError::SeveralAlternatives);
        }
        let pairs = lists.pop().unwrap_or_default();
        Ok(from_pairs(&pairs)?)
    }
}

impl FromToml for Alternatives {
    fn from_toml(text: &str) -> Result<Self, FileError> {
        let policies = read_pairs(text)?
            .iter()
            .map(|pairs| from_pairs(pairs))
            .collect::<Result<Vec<Policy>, UsageError>>()?;
        Ok(Alternatives::new(policies)?)
    }
}

/// Reads the file's alternatives as text pairs: one entry for top-level keys (a list of one), one per `[[alternative]]`
/// table. An empty `[[alternative]]` list is no entries here and `Alternatives::new` names it.
///
/// # Errors
///
/// A [`FileError`] for a file that is not TOML, a value of the wrong type, top-level keys mixed with `[[alternative]]`,
/// or an `alternative` that is not a list of tables.
pub fn read_pairs(text: &str) -> Result<Vec<Pairs>, FileError> {
    let table: Table = text
        .parse()
        .map_err(|error: toml::de::Error| FileError::Syntax {
            line: error.span().map_or(0, |span| line_of(text, span.start)),
        })?;
    match table.get(ALTERNATIVE) {
        None => Ok(vec![pairs_of(&table)?]),
        Some(Value::Array(items)) => {
            if table.len() != 1 {
                return Err(FileError::MixedForms);
            }
            items
                .iter()
                .map(|item| match item {
                    Value::Table(alternative) => pairs_of(alternative),
                    _ => Err(FileError::AlternativeNotATable),
                })
                .collect()
        }
        Some(_) => Err(FileError::AlternativeNotATable),
    }
}

/// The 1-based line of byte `offset` in `text`.
fn line_of(text: &str, offset: usize) -> usize {
    text.get(..offset)
        .map_or(0, |head| head.matches('\n').count().saturating_add(1))
}

/// Builds `Policy::from_pairs`' input from one alternative's table. An unknown key is passed on with an empty value
/// when its value has no text form: `from_pairs` names the unknown key first, as it does for the flags.
fn pairs_of(table: &Table) -> Result<Pairs, FileError> {
    table
        .iter()
        .map(|(name, value)| {
            let text = match text_of(value) {
                Some(text) => text,
                None => match known_key(name) {
                    Some(known) => return Err(FileError::ValueType { key: known }),
                    None => String::new(),
                },
            };
            Ok((name.clone(), text))
        })
        .collect()
}

/// The text form of a value: text as it is, a whole number or a boolean spelled as the flags spell them, a list of
/// text joined by commas. Anything else has no text form (`None`).
fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Integer(number) => Some(number.to_string()),
        Value::Boolean(flag) => Some(flag.to_string()),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::String(text) => Some(text.as_str()),
                _ => None,
            })
            .collect::<Option<Vec<&str>>>()
            .map(|parts| parts.join(",")),
        _ => None,
    }
}

/// The policy's own spelling of a key, when `name` is one.
fn known_key(name: &str) -> Option<&'static str> {
    key::ALL.iter().copied().find(|known| *known == name)
}

/// `Policy::from_pairs` over one alternative's owned pairs.
fn from_pairs(pairs: &[(String, String)]) -> Result<Policy, UsageError> {
    Policy::from_pairs(
        pairs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    )
}

/// The most a policy file may hold: 64 KiB. A policy is a few hundred bytes; a longer file is refused, never read in full.
pub const MAX_FILE_BYTES: u64 = 64 * 1024;

/// Reads a policy file's text from `source`, never more than [`MAX_FILE_BYTES`] plus one byte, so a file of any size
/// (a device, a pipe) costs bounded memory.
///
/// # Errors
///
/// [`FileError::TooLarge`] past the cap, [`FileError::NotText`] for bytes that are not UTF-8, and
/// [`FileError::Unreadable`] when the source fails.
pub fn read_policy_text(source: &mut dyn std::io::Read) -> Result<String, FileError> {
    let limit = MAX_FILE_BYTES.saturating_add(1);
    let mut bytes = Vec::new();
    source
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(|_| FileError::Unreadable)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_FILE_BYTES {
        return Err(FileError::TooLarge {
            cap: MAX_FILE_BYTES,
        });
    }
    String::from_utf8(bytes).map_err(|_| FileError::NotText)
}

/// The file's pairs with the flags laid over them: a flag replaces its key's value, a key the file lacks is added, and
/// a key given twice on the flags stays twice, so the parser reports the duplicate as it does for the flags alone.
#[must_use]
pub fn overlay(file: &[(String, String)], flags: &[(String, String)]) -> Pairs {
    let mut merged = file.to_vec();
    let mut seen: Vec<&str> = Vec::new();
    for (name, value) in flags {
        let repeated = seen.contains(&name.as_str());
        seen.push(name);
        match merged.iter_mut().find(|(key, _)| key == name) {
            Some(slot) if !repeated => slot.1 = value.clone(),
            _ => merged.push((name.clone(), value.clone())),
        }
    }
    merged
}
