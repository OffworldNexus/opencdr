//! Field-by-field mapping of the shared [`opencdr::Outcome`] into the dicts the Python package reads. No value is
//! computed here: every field is one the shared record already holds.

use opencdr::{
    DisarmedRecord, LimitValue, Outcome, PageRecord, ReasonRecord, RejectedRecord, UsageRecord,
};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};

/// The dict of any outcome, with `status` set to `disarmed`, `rejected` or `usage`.
pub(crate) fn to_dict<'py>(py: Python<'py>, outcome: &Outcome) -> PyResult<Bound<'py, PyDict>> {
    match outcome {
        Outcome::Disarmed(done) => disarmed(py, done),
        Outcome::Rejected(rejected) => rejected_dict(py, rejected),
        Outcome::Usage(usage) => usage_dict(py, usage),
    }
}

fn disarmed<'py>(py: Python<'py>, done: &DisarmedRecord) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    out.set_item("status", "disarmed")?;
    out.set_item("bytes", PyBytes::new(py, &done.bytes))?;
    out.set_item("format", done.format)?;
    let matched = PyDict::new(py);
    matched.set_item("position", done.matched_position)?;
    matched.set_item("name", done.matched_name.as_str())?;
    out.set_item("matched", matched)?;
    out.set_item("fitted", done.fitted)?;
    out.set_item("background_applied", done.background_applied)?;
    out.set_item("metadata_dropped", done.metadata_dropped)?;
    let pages = PyList::empty(py);
    for page in &done.pages {
        pages.append(page_dict(py, page)?)?;
    }
    out.set_item("pages", pages)?;
    out.set_item("color_space", done.color_space)?;
    out.set_item("source_color_space", done.source_color_space)?;
    out.set_item("source_color_assumed", done.source_color_assumed)?;
    out.set_item("tone_mapping_applied", done.tone_mapping_applied)?;
    out.set_item("gamut_mapping_applied", done.gamut_mapping_applied)?;
    let encoder = PyDict::new(py);
    encoder.set_item("name", done.encoder_name.as_str())?;
    encoder.set_item("version", done.encoder_version.as_str())?;
    out.set_item("encoder", encoder)?;
    Ok(out)
}

fn page_dict<'py>(py: Python<'py>, page: &PageRecord) -> PyResult<Bound<'py, PyDict>> {
    let entry = PyDict::new(py);
    entry.set_item("width", page.width)?;
    entry.set_item("height", page.height)?;
    entry.set_item("frames", page.frames)?;
    Ok(entry)
}

fn rejected_dict<'py>(py: Python<'py>, rejected: &RejectedRecord) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    out.set_item("status", "rejected")?;
    out.set_item("code", rejected.code)?;
    out.set_item("key", rejected.key)?;
    out.set_item("limit", limit(py, rejected.limit)?)?;
    out.set_item("allowed", rejected.allowed.as_slice())?;
    out.set_item("input_format", rejected.input_format)?;
    out.set_item("why", rejected.why.as_deref())?;
    out.set_item("change", rejected.change.as_str())?;
    out.set_item("render", rejected.render.as_str())?;
    let reasons = PyList::empty(py);
    for reason in &rejected.reasons {
        reasons.append(reason_dict(py, reason)?)?;
    }
    out.set_item("reasons", reasons)?;
    Ok(out)
}

fn reason_dict<'py>(py: Python<'py>, reason: &ReasonRecord) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    out.set_item("position", reason.position)?;
    out.set_item("name", reason.name.as_str())?;
    out.set_item("code", reason.code)?;
    out.set_item("key", reason.key)?;
    out.set_item("limit", limit(py, reason.limit)?)?;
    out.set_item("allowed", reason.allowed.as_slice())?;
    out.set_item("change", reason.change.as_str())?;
    Ok(out)
}

fn usage_dict<'py>(py: Python<'py>, usage: &UsageRecord) -> PyResult<Bound<'py, PyDict>> {
    let out = PyDict::new(py);
    out.set_item("status", "usage")?;
    out.set_item("message", usage.message.as_str())?;
    out.set_item("key", usage.key)?;
    out.set_item("valid", usage.valid.as_slice())?;
    Ok(out)
}

/// A limit as its scalar in its key's unit, or a `(width, height)` pair for a box; `None` when there is none.
fn limit(py: Python<'_>, value: Option<LimitValue>) -> PyResult<Py<PyAny>> {
    Ok(match value {
        None => py.None(),
        Some(LimitValue::Dimensions { width, height }) => {
            (width, height).into_pyobject(py)?.into_any().unbind()
        }
        Some(
            LimitValue::Bytes(scalar)
            | LimitValue::Milliseconds(scalar)
            | LimitValue::Fuel(scalar)
            | LimitValue::Pixels(scalar),
        ) => scalar.into_pyobject(py)?.into_any().unbind(),
    })
}
