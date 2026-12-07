//! The native module `opencdr._native`: the one `Engine` class and the policy check. Nothing is created at import; the
//! engine is built by the constructor of the Python `Engine`, which is the only place this module reads no state of
//! its own. Every result is a plain dict that `opencdr/__init__.py` turns into its dataclasses and exceptions.
//!
//! `unsafe` is confined to what pyo3's macros expand to: this crate carries no `unsafe` of its own, and the lint is
//! `deny` rather than `forbid` only because the macro expansion of `#[pymodule]` needs the exported `PyInit` symbol.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod convert;
mod engine;
mod outcome;

use pyo3::prelude::*;

/// The module's entry point: the `Engine` class, `check_policy` and the version.
#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<engine::Engine>()?;
    module.add_function(wrap_pyfunction!(engine::check_policy, module)?)?;
    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
