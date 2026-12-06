//! Typed values from a binding: the one value-conversion path of the hosts (`docs/design/images-ir.md` §1, the host
//! standards). A binding maps its native values to [`PolicyValue`] mechanically, with no key-by-key logic and no
//! defaults, checks the caps of this module while it converts (so a hostile value is refused before it is copied or
//! recursed into), then calls [`Policy::from_values`] or [`Alternatives::from_values`] with its [`Spelling`]. Each value
//! is spelled as the text the CLI spells it, and that text goes through [`Policy::from_pairs`], so every surface
//! shares one parser and one set of usage errors.

use crate::alternatives::Alternatives;
use crate::key::{self, Spelling};
use crate::policy::Policy;
use crate::usage::{UsageError, UsageReason, nearest_in};

/// How deeply lists may nest: a list of lists of lists, at most.
pub const MAX_NESTING: usize = 3;
/// The most items one list may hold.
pub const MAX_LIST: usize = 64;
/// The longest text one value may hold, in bytes.
pub const MAX_TEXT: usize = 4096;

/// One value a binding passes for a policy key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyValue {
    /// A boolean, such as `lossless`.
    Bool(bool),
    /// A whole number, such as `quality` or a count of pixels or fuel.
    Int(i64),
    /// Text, spelled as the CLI spells it: `4MiB`, `#ffffff`, `10s`, `png`.
    Text(String),
    /// A box, such as `max_dimensions`: `(width, height)`.
    Pair(i64, i64),
    /// A set of names, such as `input_formats` or `metadata_groups`.
    List(Vec<PolicyValue>),
    /// An explicit null inside a value. It is spelled `null`, which the parser of its key refuses.
    Null,
    /// The key is not given (a top-level `None` or `undefined`): [`Policy::from_values`] skips it.
    Absent,
}

impl PolicyValue {
    /// The text this value is spelled as, which [`Policy::from_pairs`] parses: `true`, `80`, `2048x2048`,
    /// `camera,gps`. A value that is not valid for its key is refused by that parser, with its usual message.
    #[must_use]
    pub fn spelling(&self) -> String {
        match self {
            Self::Bool(value) => value.to_string(),
            Self::Int(value) => value.to_string(),
            Self::Text(text) => text.clone(),
            Self::Pair(width, height) => format!("{width}x{height}"),
            Self::List(items) => items
                .iter()
                .map(Self::spelling)
                .collect::<Vec<String>>()
                .join(","),
            Self::Null => "null".to_owned(),
            Self::Absent => String::new(),
        }
    }
}

/// The error of a value over a cap: nested too deep, a list too long or a text too long. The same on every host.
#[must_use]
pub fn too_large() -> UsageError {
    UsageError::new(
        UsageReason::ValueTooLarge,
        None,
        &[
            "lists nested up to 3 deep",
            "lists of up to 64 items",
            "text of up to 4096 bytes",
        ],
    )
}

/// Whether a list opened at `depth` (1 for a top-level list) may hold `len` items. A binding calls it before it converts
/// the items, so a list of 5,000,000 is refused without being copied.
///
/// # Errors
///
/// [`too_large`] when the list is nested deeper than [`MAX_NESTING`] or longer than [`MAX_LIST`].
pub fn check_list(depth: usize, len: usize) -> Result<(), UsageError> {
    if depth > MAX_NESTING || len > MAX_LIST {
        return Err(too_large());
    }
    Ok(())
}

/// Whether a text of `len` bytes may be converted: at most [`MAX_TEXT`].
///
/// # Errors
///
/// [`too_large`] when the text is longer than [`MAX_TEXT`].
pub fn check_text(len: usize) -> Result<(), UsageError> {
    if len > MAX_TEXT {
        return Err(too_large());
    }
    Ok(())
}

/// The usage error of a key the host's spelling does not have, with a did-you-mean hint when the key is the other
/// spelling of one (`max_dimensions` on Node) or close to one.
fn unknown_key(text: &str, spelling: Spelling) -> UsageError {
    let mut error = UsageError::new(UsageReason::UnknownKey, None, spelling.keys()).with_echo(text);
    if let Some(hint) = key::swapped(text, spelling).or_else(|| nearest_in(text, spelling.keys())) {
        error = error.with_hint(hint);
    }
    error
}

impl Policy {
    /// Builds a policy from typed values: the path of the bindings. A key is read in the host's `spelling` only; the
    /// other spelling is a usage error with a did-you-mean hint, and the valid keys are listed in that spelling.
    /// [`PolicyValue::Absent`] values are skipped. `name` must be text.
    ///
    /// # Errors
    ///
    /// The [`UsageError`] of the first key or value that is wrong, then the rules of [`Policy::from_pairs`].
    ///
    /// # Examples
    ///
    /// ```
    /// use opencdr_policy::{Policy, PolicyValue, Spelling};
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let typed = Policy::from_values(Spelling::Camel, &[
    ///     ("kind", PolicyValue::Text("image".to_owned())),
    ///     ("maxDimensions", PolicyValue::Pair(2048, 2048)),
    /// ])?;
    /// let text = Policy::from_pairs([("kind", "image"), ("max_dimensions", "2048x2048")])?;
    /// assert_eq!(typed, text);
    /// # Ok(())
    /// # }
    /// ```
    pub fn from_values(
        spelling: Spelling,
        pairs: &[(&str, PolicyValue)],
    ) -> Result<Self, UsageError> {
        let mut spelled: Vec<(&'static str, String)> = Vec::with_capacity(pairs.len());
        for (text, value) in pairs {
            if *value == PolicyValue::Absent {
                continue;
            }
            let Some(known) = key::canonical(text, spelling) else {
                return Err(unknown_key(text, spelling));
            };
            if known == key::NAME && !matches!(value, PolicyValue::Text(_)) {
                return Err(UsageError::new(
                    UsageReason::NameNotText,
                    Some(key::NAME),
                    &["text"],
                ));
            }
            spelled.push((known, value.spelling()));
        }
        Self::from_pairs(spelled.iter().map(|(name, value)| (*name, value.as_str())))
    }
}

impl Alternatives {
    /// Builds a list from typed values: each element is one alternative, read as [`Policy::from_values`] reads it.
    ///
    /// # Errors
    ///
    /// The [`UsageError`] of the first alternative that is not valid, then those of [`Alternatives::new`] (no
    /// alternative, more than eight, or a repeated name).
    pub fn from_values(
        spelling: Spelling,
        alternatives: &[&[(&str, PolicyValue)]],
    ) -> Result<Self, UsageError> {
        let policies = alternatives
            .iter()
            .map(|pairs| Policy::from_values(spelling, pairs))
            .collect::<Result<Vec<Policy>, UsageError>>()?;
        Self::new(policies)
    }
}
