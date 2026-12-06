//! The load check of one module, by role (ADR-0001 decision 10, design §4.2). It mirrors the rules of
//! `scripts/wasm_check.py`, the Python build gate: the imports equal the role's set, the exports are
//! present with their signatures (exactly the set for the identify and verifier modules), one
//! non-shared 32-bit memory within the role's cap, at most one table, no start function, and no global
//! in the verifier.

use wasmtime::{ExternType, FuncType, Module};

use crate::config::Role;
use crate::error::ShapeFault;
use crate::survey::{MemoryShape, Survey};
use crate::vm;

/// One page of linear memory, in bytes.
const PAGE_BYTES: u64 = 65_536;

/// A wasm value type the load check names. Only the two the pipeline's signatures use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Num {
    I32,
    I64,
}

/// The import of a role: its module, its name and its signature.
struct Import {
    module: &'static str,
    name: &'static str,
    params: &'static [Num],
    results: &'static [Num],
}

/// The export of a role: its name and, for a function, its signature (`None` for the memory).
struct Export {
    name: &'static str,
    func: Option<(&'static [Num], &'static [Num])>,
}

const READ: Import = Import {
    module: "opencdr",
    name: "read",
    params: &[Num::I64, Num::I64, Num::I64],
    results: &[Num::I64],
};
const WRITE: Import = Import {
    module: "opencdr",
    name: "write",
    params: &[Num::I64, Num::I64],
    results: &[Num::I64],
};

/// The imports a role must have, exactly.
fn imports_of(role: Role) -> &'static [Import] {
    match role {
        Role::Identify => &[READ],
        Role::Verifier => &[],
        Role::Decoder | Role::Encoder => &[READ, WRITE],
    }
}

/// The exports a role must have, with their signatures.
fn exports_of(role: Role) -> &'static [Export] {
    const MEMORY: Export = Export {
        name: "memory",
        func: None,
    };
    match role {
        Role::Identify => &[
            MEMORY,
            Export {
                name: "opencdr_identify",
                func: Some((&[Num::I64], &[Num::I32])),
            },
        ],
        Role::Verifier => &[
            MEMORY,
            Export {
                name: "opencdr_window",
                func: Some((&[], &[Num::I32])),
            },
            Export {
                name: "opencdr_verify_step",
                func: Some((&[Num::I64], &[Num::I32])),
            },
            Export {
                name: "opencdr_verify_end",
                func: Some((&[], &[Num::I32])),
            },
        ],
        Role::Decoder => &[
            MEMORY,
            Export {
                name: "opencdr_decode",
                func: Some((
                    &[Num::I64, Num::I32, Num::I32, Num::I64, Num::I64, Num::I32],
                    &[Num::I32],
                )),
            },
        ],
        Role::Encoder => &[
            MEMORY,
            Export {
                name: "opencdr_encode",
                func: Some((&[Num::I32, Num::I64], &[Num::I32])),
            },
        ],
    }
}

/// Whether the identify and verifier modules must export exactly their set, not a superset.
const fn exports_are_exact(role: Role) -> bool {
    matches!(role, Role::Identify | Role::Verifier)
}

/// The shape rules that need only the structural scan: start, tables, the one memory, and the globals.
pub(crate) fn check_survey(role: Role, survey: &Survey) -> Result<(), ShapeFault> {
    if survey.start {
        return Err(ShapeFault::Start);
    }
    if survey.tables > 1 {
        return Err(ShapeFault::Tables);
    }
    if survey.memories != 1 {
        return Err(ShapeFault::Memory);
    }
    let memory = survey.memory.ok_or(ShapeFault::Memory)?;
    check_memory(role, memory)?;
    match role {
        Role::Verifier if survey.globals != 0 => Err(ShapeFault::Globals),
        Role::Identify if survey.mutable_i32_globals > 2 => Err(ShapeFault::Globals),
        Role::Identify | Role::Verifier if survey.bulk_instructions != 0 => {
            Err(ShapeFault::Invalid)
        }
        _ => Ok(()),
    }
}

/// The memory rules: non-shared, 32-bit, and within the role's cap. The verifier's memory is fixed
/// (minimum equal to maximum, at most 1 MiB); the identify module's fits 1 MiB at its maximum.
fn check_memory(role: Role, memory: MemoryShape) -> Result<(), ShapeFault> {
    if memory.shared || memory.memory64 {
        return Err(ShapeFault::Memory);
    }
    match role {
        Role::Verifier => {
            let max = memory.max.ok_or(ShapeFault::Memory)?;
            if max != memory.min || !fits_small(max) {
                return Err(ShapeFault::Memory);
            }
            Ok(())
        }
        Role::Identify => {
            let max = memory.max.ok_or(ShapeFault::Memory)?;
            if memory.min > max || !fits_small(max) {
                return Err(ShapeFault::Memory);
            }
            Ok(())
        }
        Role::Decoder | Role::Encoder => Ok(()),
    }
}

/// Whether `pages` of memory fit the 1 MiB cap of the small modules.
fn fits_small(pages: u64) -> bool {
    pages.checked_mul(PAGE_BYTES).is_some_and(|bytes| {
        u64::try_from(vm::SMALL_MODULE_MEMORY_BYTES).is_ok_and(|cap| bytes <= cap)
    })
}

/// The import and export rules, read from the compiled module's types.
pub(crate) fn check_signatures(role: Role, module: &Module) -> Result<(), ShapeFault> {
    let imports: Vec<(String, String, ExternType)> = module
        .imports()
        .map(|import| {
            (
                import.module().to_owned(),
                import.name().to_owned(),
                import.ty(),
            )
        })
        .collect();
    check_imports(role, &imports)?;
    let exports: Vec<(String, ExternType)> = module
        .exports()
        .map(|export| (export.name().to_owned(), export.ty()))
        .collect();
    check_exports(role, &exports)
}

/// The role's imports, each present once with its signature, and nothing else.
fn check_imports(role: Role, imports: &[(String, String, ExternType)]) -> Result<(), ShapeFault> {
    let wanted = imports_of(role);
    if imports.len() != wanted.len() {
        return Err(ShapeFault::Imports);
    }
    for want in wanted {
        let mut found = imports
            .iter()
            .filter(|(module, name, _)| module == want.module && name == want.name);
        let (Some((_, _, ty)), None) = (found.next(), found.next()) else {
            return Err(ShapeFault::Imports);
        };
        match ty {
            ExternType::Func(func) if signature_is(func, want.params, want.results) => {}
            _ => return Err(ShapeFault::Imports),
        }
    }
    Ok(())
}

/// The role's exports, each present with its signature; the identify and verifier modules export
/// exactly their set.
fn check_exports(role: Role, exports: &[(String, ExternType)]) -> Result<(), ShapeFault> {
    let wanted = exports_of(role);
    if exports_are_exact(role) && exports.len() != wanted.len() {
        return Err(ShapeFault::Exports);
    }
    for want in wanted {
        let mut found = exports.iter().filter(|(name, _)| name == want.name);
        let (Some((_, ty)), None) = (found.next(), found.next()) else {
            return Err(ShapeFault::Exports);
        };
        match (want.func, ty) {
            (None, ExternType::Memory(_)) => {}
            (Some((params, results)), ExternType::Func(func)) => {
                if !signature_is(func, params, results) {
                    return Err(ShapeFault::Exports);
                }
            }
            _ => return Err(ShapeFault::Exports),
        }
    }
    Ok(())
}

/// Whether a function type has exactly these parameter and result types.
fn signature_is(func: &FuncType, params: &[Num], results: &[Num]) -> bool {
    let got_params: Option<Vec<Num>> = func.params().map(num_of).collect();
    let got_results: Option<Vec<Num>> = func.results().map(num_of).collect();
    got_params.as_deref() == Some(params) && got_results.as_deref() == Some(results)
}

/// The pipeline's `i32` and `i64`; any other value type is not in any signature, so `None`.
fn num_of(value: wasmtime::ValType) -> Option<Num> {
    match value {
        wasmtime::ValType::I32 => Some(Num::I32),
        wasmtime::ValType::I64 => Some(Num::I64),
        _ => None,
    }
}
