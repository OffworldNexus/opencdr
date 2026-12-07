//! The mechanical type mapping from the JSON of a JavaScript policy to the policy's typed values (`docs/design/images-ir.md`
//! §1). Node reads its keys in camelCase only. The mapping is the Python host's: `true`/`false` to a boolean; an integer
//! to an integer; a string to text; an array of exactly two integers to a box; any other array to a list; `null` nested
//! to `null`; a top-level `null` is an absent key; any object to a text the parser refuses. The caps of `opencdr` are
//! applied while converting (SEC 2), and every refusal here is a usage error.

use opencdr::{
    Alternatives, PolicyValue, Spelling, UsageError, UsageReason, check_list, check_text,
};
use serde_json::Value;

/// The host's spelling: Node reads its keys in camelCase only.
pub(crate) const SPELLING: Spelling = Spelling::Camel;

/// One alternative's settings, in key order.
pub(crate) type Settings = Vec<(String, PolicyValue)>;

/// The settings of each alternative of a list. Anything but an object is a usage error, before any input is read.
pub(crate) fn alternatives(values: &[Value]) -> Result<Vec<Settings>, UsageError> {
    if values.len() > opencdr::MAX_ALTERNATIVES {
        return Err(UsageError::new(
            UsageReason::TooManyAlternatives,
            None,
            &["1 to 8 alternatives"],
        ));
    }
    values.iter().map(settings).collect()
}

/// One policy object as typed pairs. A top-level `null` is an absent key and is not passed.
fn settings(value: &Value) -> Result<Settings, UsageError> {
    let Value::Object(map) = value else {
        return Err(UsageError::new(
            UsageReason::UnknownValue,
            None,
            &["an object of keys and values"],
        ));
    };
    check_list(1, map.len())?;
    let mut out = Settings::new();
    for (key, item) in map {
        if item.is_null() {
            continue;
        }
        out.push((key.clone(), value_of(item, 0)?));
    }
    Ok(out)
}

/// One JSON value as a typed policy value. `enclosing` is the number of lists the value sits in.
fn value_of(value: &Value, enclosing: usize) -> Result<PolicyValue, UsageError> {
    Ok(match value {
        Value::Null => PolicyValue::Null,
        Value::Bool(flag) => PolicyValue::Bool(*flag),
        Value::Number(number) => number
            .as_i64()
            .map_or_else(|| PolicyValue::Text(number.to_string()), PolicyValue::Int),
        Value::String(text) => {
            check_text(text.len())?;
            PolicyValue::Text(text.clone())
        }
        Value::Array(items) => {
            let depth = enclosing.saturating_add(1);
            check_list(depth, items.len())?;
            if let [first, second] = items.as_slice()
                && let (Some(width), Some(height)) = (whole(first), whole(second))
            {
                return Ok(PolicyValue::Pair(width, height));
            }
            PolicyValue::List(
                items
                    .iter()
                    .map(|item| value_of(item, depth))
                    .collect::<Result<Vec<PolicyValue>, UsageError>>()?,
            )
        }
        Value::Object(_) => PolicyValue::Text("object".to_owned()),
    })
}

/// An integer JSON number, else `None`.
fn whole(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number.as_i64(),
        _ => None,
    }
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
