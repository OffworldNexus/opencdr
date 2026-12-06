//! Field-by-field mapping of the shared [`opencdr::Outcome`] into the camelCase JSON the JavaScript layer parses. The output
//! bytes travel beside the JSON, in a `Buffer`, never inside it. No value is computed here.

use opencdr::{
    DisarmedRecord, LimitValue, Outcome, PageRecord, ReasonRecord, RejectedRecord, UsageRecord,
};
use serde_json::{Value, json};

/// The JSON of an outcome, and the output bytes (empty unless the document was disarmed).
pub(crate) fn split(outcome: Outcome) -> (Value, Vec<u8>) {
    match outcome {
        Outcome::Disarmed(mut done) => {
            let bytes = std::mem::take(&mut done.bytes);
            (disarmed(&done), bytes)
        }
        Outcome::Rejected(rejected) => (rejected_json(&rejected), Vec::new()),
        Outcome::Usage(usage) => (usage_json(&usage), Vec::new()),
    }
}

fn disarmed(done: &DisarmedRecord) -> Value {
    json!({
        "status": "disarmed",
        "format": done.format,
        "matched": { "position": done.matched_position, "name": done.matched_name },
        "fitted": done.fitted,
        "backgroundApplied": done.background_applied,
        "metadataDropped": done.metadata_dropped,
        "pages": done.pages.iter().map(page).collect::<Vec<Value>>(),
        "colorSpace": done.color_space,
        "sourceColorSpace": done.source_color_space,
        "sourceColorAssumed": done.source_color_assumed,
        "toneMappingApplied": done.tone_mapping_applied,
        "gamutMappingApplied": done.gamut_mapping_applied,
        "encoder": { "name": done.encoder_name, "version": done.encoder_version },
    })
}

fn page(page: &PageRecord) -> Value {
    json!({ "width": page.width, "height": page.height, "frames": page.frames })
}

/// A policy key as Node spells it (`maxDimensions`); `null` for none.
fn node_key(key: Option<&str>) -> Value {
    key.and_then(|key| opencdr::key::spelled(key, opencdr::Spelling::Camel))
        .map_or(Value::Null, Value::from)
}

fn rejected_json(rejected: &RejectedRecord) -> Value {
    json!({
        "status": "rejected",
        "code": rejected.code,
        "key": node_key(rejected.key),
        "limit": limit(rejected.limit),
        "allowed": rejected.allowed,
        "inputFormat": rejected.input_format,
        "why": rejected.why,
        "change": rejected.change,
        "render": rejected.render,
        "reasons": rejected.reasons.iter().map(reason).collect::<Vec<Value>>(),
    })
}

fn reason(entry: &ReasonRecord) -> Value {
    json!({
        "position": entry.position,
        "name": entry.name,
        "code": entry.code,
        "key": node_key(entry.key),
        "limit": limit(entry.limit),
        "allowed": entry.allowed,
        "change": entry.change,
    })
}

fn usage_json(usage: &UsageRecord) -> Value {
    json!({ "status": "usage", "message": usage.message, "key": node_key(usage.key), "valid": usage.valid })
}

/// A limit as its scalar in its key's unit, or `[width, height]` for a box; `null` when there is none.
fn limit(value: Option<LimitValue>) -> Value {
    match value {
        None => Value::Null,
        Some(LimitValue::Dimensions { width, height }) => json!([width, height]),
        Some(
            LimitValue::Bytes(scalar)
            | LimitValue::Milliseconds(scalar)
            | LimitValue::Fuel(scalar)
            | LimitValue::Pixels(scalar),
        ) => json!(scalar),
    }
}
