//! The `Engine` class and the policy check. One compiled host, reused for every document; the GIL is released while a
//! document is disarmed, so threads share one engine. Every call runs under `opencdr::guarded` (SEC 1), and the shape of
//! the result is the shared [`opencdr::Outcome`] (ARCH 14), mapped field by field in `outcome.rs`.

use opencdr::{Alternatives, Outcome, guarded, refuse_before_copy};
use std::sync::OnceLock;

use pyo3::buffer::PyBuffer;
use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList};

use crate::convert::{self, Failure};
use crate::outcome;

/// The host of this engine: built by the first call that runs, on the thread that runs it (with the GIL released); `Err`
/// when the runtime cannot start.
type Cell = OnceLock<Result<opencdr::Engine, ()>>;

/// One engine, reused for every document. Creating it does no work; the modules compile on the first disarm.
#[pyclass(frozen, module = "opencdr._native")]
pub struct Engine {
    cell: Cell,
}

#[pymethods]
impl Engine {
    /// Creates the engine. It compiles nothing: the first disarm does.
    #[new]
    fn new() -> Self {
        Self {
            cell: OnceLock::new(),
        }
    }

    /// Disarms `data` (bytes, bytearray or memoryview) under the alternatives of `settings` (one dict per alternative,
    /// in order). Returns the result dict: `status` is `disarmed`, `rejected` or `usage`.
    ///
    /// # Errors
    ///
    /// `TypeError` when `data` is not bytes-like or a policy is not a dict. Every other outcome is in the dict.
    fn disarm<'py>(
        &self,
        py: Python<'py>,
        data: &Bound<'py, PyAny>,
        settings: &Bound<'py, PyList>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let outcome = self.run(py, data, settings)?;
        outcome::to_dict(py, &outcome)
    }

    /// The conformance record of one call: `{"summary": str, "bytes": bytes}`, where the summary is the one-line record
    /// the e2e gate compares and the bytes are the output (empty unless disarmed). It is the driver's entry point, not an
    /// API a developer needs.
    ///
    /// # Errors
    ///
    /// As `disarm`.
    fn summarize<'py>(
        &self,
        py: Python<'py>,
        data: &Bound<'py, PyAny>,
        settings: &Bound<'py, PyList>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let outcome = self.run(py, data, settings)?;
        let out = PyDict::new(py);
        out.set_item("summary", outcome.summary())?;
        let bytes: &[u8] = match &outcome {
            Outcome::Disarmed(done) => &done.bytes,
            _ => &[],
        };
        out.set_item("bytes", PyBytes::new(py, bytes))?;
        Ok(out)
    }
}

impl Engine {
    /// The order of a call: the policy (usage errors first), then the input's length (no copy when it is refused),
    /// then the copy, then the disarm with the GIL released under the panic guard.
    fn run(
        &self,
        py: Python<'_>,
        data: &Bound<'_, PyAny>,
        settings: &Bound<'_, PyList>,
    ) -> PyResult<Outcome> {
        let lists = match convert::alternatives(settings) {
            Ok(lists) => lists,
            Err(Failure::Usage(error)) => return Ok(Outcome::from_usage(&error)),
            Err(Failure::Type(error)) => return Err(error),
        };
        let list: Alternatives = match convert::build(&lists) {
            Ok(list) => list,
            Err(error) => return Ok(Outcome::from_usage(&error)),
        };
        let buffer = PyBuffer::<u8>::get(data)
            .map_err(|_| PyTypeError::new_err("input must be bytes, bytearray or memoryview"))?;
        if let Some(refusal) = refuse_before_copy(&list, buffer.item_count() as u64) {
            return Ok(refusal);
        }
        let input = buffer.to_vec(py)?;
        let cell = &self.cell;
        Ok(py.detach(|| {
            guarded(
                || match cell.get_or_init(|| opencdr::Engine::new().map_err(|_| ())) {
                    Ok(host) => Outcome::from_disarm(host.disarm(&input, &list)),
                    Err(()) => Outcome::internal(),
                },
            )
        }))
    }
}

/// Checks one list of alternatives without any input: the result dict is `{"status": "ok"}` or the usage error.
#[pyfunction]
pub fn check_policy<'py>(
    py: Python<'py>,
    settings: &Bound<'py, PyList>,
) -> PyResult<Bound<'py, PyDict>> {
    match convert::alternatives(settings) {
        Err(Failure::Usage(error)) => outcome::to_dict(py, &Outcome::from_usage(&error)),
        Err(Failure::Type(error)) => Err(error),
        Ok(lists) => match convert::build(&lists) {
            Ok(_) => {
                let out = PyDict::new(py);
                out.set_item("status", "ok")?;
                Ok(out)
            }
            Err(error) => outcome::to_dict(py, &Outcome::from_usage(&error)),
        },
    }
}
