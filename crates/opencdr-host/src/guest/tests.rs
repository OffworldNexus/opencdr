//! The store limiter at instantiation (design §6.1; ADR-0003 decision 6): the limiter forwards the table and
//! instance counts, so a module that declares more tables than the store allows is refused before any of its
//! code runs. A one-table module is the control that instantiates.

use std::sync::Arc;

use wasmtime::{Instance, Module, Store};

use super::Guest;
use crate::config::ImportFuel;
use crate::engine::build_engine;
use crate::vm;

/// Instantiates `text` under the production limiter, with no imports and no fuel to spend.
fn instantiate(text: &str) -> Result<(), String> {
    let engine = build_engine().map_err(|err| err.to_string())?;
    let binary = wat::parse_str(text).map_err(|err| err.to_string())?;
    let module = Module::new(&engine, &binary).map_err(|err| err.to_string())?;
    let guest = Guest::new(
        Arc::from(&[][..]),
        0,
        0,
        ImportFuel {
            per_call: 0,
            per_byte: 0,
        },
        vm::limits(vm::SMALL_MODULE_MEMORY_BYTES),
    );
    let mut store = Store::new(&engine, guest);
    store.limiter(|guest| guest);
    Instance::new(&mut store, &module, &[])
        .map(|_| ())
        .map_err(|err| err.to_string())
}

#[test]
fn wall_2_a_module_with_two_tables_is_refused_at_instantiation() -> Result<(), String> {
    if instantiate("(module (table 1 funcref))").is_err() {
        return Err("a one-table module was refused; the control must instantiate".to_owned());
    }
    if instantiate("(module (table 1 funcref) (table 1 funcref))").is_ok() {
        return Err("a two-table module instantiated under a one-table limit".to_owned());
    }
    Ok(())
}
