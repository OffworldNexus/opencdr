//! The mechanical type mapping from Python values to the policy's typed values (`docs/design/images-ir.md` §1). No key
//! is read here and nothing is defaulted; `opencdr` parses the spelled values, so a wrong value gets the same usage
//! error on every host. The caps of `opencdr::check_list` and `check_text` are applied while converting, so a hostile
//! value is refused before it is copied or recursed into (SEC 2).
//!
//! The mapping: `bool` to a boolean; `int` (64-bit) to an integer; `str` to text; a two-integer `tuple` or `list` to a
//! box (`(2048, 2048)`); any other `tuple`, `list`, `set` or `frozenset` to a list (a set in sorted order); a `None`
//! inside a value to `null`; a `None` as a top-level value means the key is not given; anything else to its `str()`.

use opencdr::{
    Alternatives, PolicyValue, Spelling, UsageError, UsageReason, check_list, check_text,
};
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFrozenSet, PyList, PySet, PyString, PyTuple};

/// The host's spelling: Python reads its keys in snake_case only.
pub(crate) const SPELLING: Spelling = Spelling::Snake;

/// One alternative's settings, in the order the dict gave them.
pub(crate) type Settings = Vec<(String, PolicyValue)>;

/// Why the settings could not be read: a usage error for the policy, or a Python `TypeError` for a wrong type.
pub(crate) enum Failure {
    Usage(UsageError),
    Type(PyErr),
}

impl From<UsageError> for Failure {
    fn from(error: UsageError) -> Self {
        Self::Usage(error)
    }
}

impl From<PyErr> for Failure {
    fn from(error: PyErr) -> Self {
        Self::Type(error)
    }
}

/// The settings of each alternative of a list: a list of dicts, one per alternative.
pub(crate) fn alternatives(list: &Bound<'_, PyList>) -> Result<Vec<Settings>, Failure> {
    if list.len() > opencdr::MAX_ALTERNATIVES {
        return Err(Failure::Usage(UsageError::new(
            UsageReason::TooManyAlternatives,
            None,
            &["1 to 8 alternatives"],
        )));
    }
    list.iter()
        .map(|item| {
            let dict = item
                .cast::<PyDict>()
                .map_err(|_| PyTypeError::new_err("a policy is a dict of keys and values"))?;
            settings(dict)
        })
        .collect()
}

/// One dict of settings as typed pairs. A top-level `None` is an absent key and is not passed.
fn settings(dict: &Bound<'_, PyDict>) -> Result<Settings, Failure> {
    check_list(1, dict.len())?;
    let mut out = Settings::new();
    for (key, value) in dict.iter() {
        let name = key
            .cast::<PyString>()
            .map_err(|_| PyTypeError::new_err("policy keys are strings"))?
            .to_str()?;
        if value.is_none() {
            continue;
        }
        out.push((name.to_owned(), value_of(&value, 0)?));
    }
    Ok(out)
}

/// One Python value as a typed policy value. `enclosing` is the number of lists the value sits in.
fn value_of(item: &Bound<'_, PyAny>, enclosing: usize) -> Result<PolicyValue, Failure> {
    if item.is_none() {
        return Ok(PolicyValue::Null);
    }
    if item.is_instance_of::<PyBool>() {
        return Ok(PolicyValue::Bool(item.is_truthy()?));
    }
    if let Ok(number) = item.extract::<i64>() {
        return Ok(PolicyValue::Int(number));
    }
    if let Ok(text) = item.cast::<PyString>() {
        let text = text.to_str()?;
        check_text(text.len())?;
        return Ok(PolicyValue::Text(text.to_owned()));
    }
    if item.is_instance_of::<PyTuple>()
        || item.is_instance_of::<PyList>()
        || item.is_instance_of::<PySet>()
        || item.is_instance_of::<PyFrozenSet>()
    {
        return sequence(item, enclosing);
    }
    if item.is_instance_of::<PyDict>() {
        // Any mapping is refused by its key's parser; its text is never built (it can be arbitrarily large).
        return Ok(PolicyValue::Text("object".to_owned()));
    }
    let text = item.str()?;
    check_text(text.to_str()?.len())?;
    Ok(PolicyValue::Text(text.to_str()?.to_owned()))
}

/// A sequence: a box when it holds exactly two integers, else a list of its items. The length is checked before any
/// item is converted.
fn sequence(item: &Bound<'_, PyAny>, enclosing: usize) -> Result<PolicyValue, Failure> {
    let depth = enclosing.saturating_add(1);
    check_list(depth, item.len()?)?;
    let mut items = item
        .try_iter()?
        .map(|element| value_of(&element?, depth))
        .collect::<Result<Vec<PolicyValue>, Failure>>()?;
    if item.is_instance_of::<PySet>() || item.is_instance_of::<PyFrozenSet>() {
        items.sort_by_key(PolicyValue::spelling);
    }
    if let [PolicyValue::Int(width), PolicyValue::Int(height)] = items.as_slice() {
        return Ok(PolicyValue::Pair(*width, *height));
    }
    Ok(PolicyValue::List(items))
}

/// The list of alternatives the typed settings name, or the usage error of the first invalid one.
pub(crate) fn build(lists: &[Settings]) -> Result<Alternatives, UsageError> {
    let views: Vec<Vec<(&str, PolicyValue)>> = lists
        .iter()
        .map(|settings| {
            settings
                .iter()
                .map(|(name, value)| (name.as_str(), value.clone()))
                .collect()
        })
        .collect();
    let refs: Vec<&[(&str, PolicyValue)]> = views.iter().map(Vec::as_slice).collect();
    Alternatives::from_values(SPELLING, &refs)
}
