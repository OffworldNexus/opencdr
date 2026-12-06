//! The structural half of the load check, read with `wasmparser` before anything is compiled
//! (ADR-0001 decision 10, design §4.2): the role's feature set (the identify and verifier modules admit
//! no bulk-memory, table-bulk, SIMD or atomic instruction), the memory, table, start and global shape,
//! and the bulk-instruction inventory of every module for the resource page.

use wasmparser::{Operator, Parser, Payload, ValType, Validator, WasmFeatures};

use crate::config::Role;
use crate::error::ShapeFault;

/// The shape of a module's one defined memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MemoryShape {
    /// The minimum size in pages.
    pub(crate) min: u64,
    /// The maximum size in pages, if declared.
    pub(crate) max: Option<u64>,
    /// Whether the memory is shared.
    pub(crate) shared: bool,
    /// Whether the memory is 64-bit.
    pub(crate) memory64: bool,
}

/// What the structural scan found in one module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Survey {
    /// The number of memories the module defines.
    pub(crate) memories: u32,
    /// The first defined memory's shape.
    pub(crate) memory: Option<MemoryShape>,
    /// The number of tables the module defines.
    pub(crate) tables: u32,
    /// Whether the module has a start function.
    pub(crate) start: bool,
    /// The number of globals the module defines.
    pub(crate) globals: u32,
    /// The number of mutable `i32` globals the module defines.
    pub(crate) mutable_i32_globals: u32,
    /// The bulk-memory and table-bulk instructions in its code (`memory.copy`, `table.init` and the
    /// rest), counted for the resource page.
    pub(crate) bulk_instructions: u32,
}

/// The wasm features a role's module may use. Reference types are on for every role: the verifier's one
/// `funcref` table needs them (`scripts/wasm_check.py` admits that table). Bulk memory is off for the
/// identify and verifier modules, so a `memory.copy`, a `memory.fill` or a `datacount` section is refused
/// as invalid; the decoder and encoder modules keep bulk memory for Rust `std` guests (design §6.1).
/// No role admits SIMD, threads, multi-memory, 64-bit memory, exceptions or the component model.
pub(crate) fn features_of(role: Role) -> WasmFeatures {
    let base = WasmFeatures::MVP
        | WasmFeatures::MUTABLE_GLOBAL
        | WasmFeatures::SIGN_EXTENSION
        | WasmFeatures::SATURATING_FLOAT_TO_INT
        | WasmFeatures::MULTI_VALUE
        | WasmFeatures::REFERENCE_TYPES;
    match role {
        Role::Identify | Role::Verifier => base,
        Role::Decoder | Role::Encoder => base | WasmFeatures::BULK_MEMORY,
    }
}

/// Validates the module under its role's feature set. Any failure is `Invalid`: the message is not
/// kept, since it could describe the input.
pub(crate) fn validate(role: Role, bytes: &[u8]) -> Result<(), ShapeFault> {
    Validator::new_with_features(features_of(role))
        .validate_all(bytes)
        .map(|_| ())
        .map_err(|_| ShapeFault::Invalid)
}

/// Scans the module's sections and code. A structural error is `Invalid`.
pub(crate) fn scan(bytes: &[u8]) -> Result<Survey, ShapeFault> {
    let mut survey = Survey {
        memories: 0,
        memory: None,
        tables: 0,
        start: false,
        globals: 0,
        mutable_i32_globals: 0,
        bulk_instructions: 0,
    };
    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(|_| ShapeFault::Invalid)? {
            Payload::MemorySection(reader) => {
                for memory in reader {
                    let memory = memory.map_err(|_| ShapeFault::Invalid)?;
                    survey.memories = survey.memories.saturating_add(1);
                    if survey.memory.is_none() {
                        survey.memory = Some(MemoryShape {
                            min: memory.initial,
                            max: memory.maximum,
                            shared: memory.shared,
                            memory64: memory.memory64,
                        });
                    }
                }
            }
            Payload::TableSection(reader) => {
                for table in reader {
                    table.map_err(|_| ShapeFault::Invalid)?;
                    survey.tables = survey.tables.saturating_add(1);
                }
            }
            Payload::StartSection { .. } => survey.start = true,
            Payload::GlobalSection(reader) => {
                for global in reader {
                    let global = global.map_err(|_| ShapeFault::Invalid)?;
                    survey.globals = survey.globals.saturating_add(1);
                    if global.ty.mutable && global.ty.content_type == ValType::I32 {
                        survey.mutable_i32_globals = survey.mutable_i32_globals.saturating_add(1);
                    }
                }
            }
            Payload::CodeSectionEntry(body) => {
                let operators = body
                    .get_operators_reader()
                    .map_err(|_| ShapeFault::Invalid)?;
                for operator in operators {
                    if is_bulk(&operator.map_err(|_| ShapeFault::Invalid)?) {
                        survey.bulk_instructions = survey.bulk_instructions.saturating_add(1);
                    }
                }
            }
            _ => {}
        }
    }
    Ok(survey)
}

/// Whether an instruction is a bulk-memory or table-bulk instruction (`memory.init`, `data.drop`,
/// `memory.copy`, `memory.fill`, `table.init`, `elem.drop`, `table.copy`, `table.fill`).
fn is_bulk(operator: &Operator<'_>) -> bool {
    matches!(
        operator,
        Operator::MemoryInit { .. }
            | Operator::DataDrop { .. }
            | Operator::MemoryCopy { .. }
            | Operator::MemoryFill { .. }
            | Operator::TableInit { .. }
            | Operator::ElemDrop { .. }
            | Operator::TableCopy { .. }
            | Operator::TableFill { .. }
    )
}
