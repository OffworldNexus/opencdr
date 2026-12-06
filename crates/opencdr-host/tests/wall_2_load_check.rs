//! WALL-2: a guest has no powers beyond its role's imports, exports and shape. The load check refuses
//! every module that imports beyond its role, exports the wrong shape, uses a proposal the engine does not
//! enable, or is not pinned, before any instance exists. Each refusal is a typed `HostError` (ADR-0001
//! decision 10; design §4.2 "Load check"). The guests are hand-written WAT, and one real identify module
//! passes the same check.

mod common;

use common::{TestResult, identify_bytes, verifier_bytes, wat};
use opencdr_host::{
    ABI_VERSION, EncoderInfo, Host, HostConfig, HostError, ImportFuel, ModulePin, ModulePins,
    ModuleSource, Role, ShapeFault,
};
use opencdr_policy::Format;

/// A verifier-shaped module (the four exports, a fixed 1 MiB memory) with `extra` added to its body.
fn verifier_with(extra: &str) -> String {
    format!(
        r#"(module
          {extra}
          (memory (export "memory") 16 16)
          (func (export "opencdr_window") (result i32) i32.const 0)
          (func (export "opencdr_verify_step") (param i64) (result i32) i32.const 1)
          (func (export "opencdr_verify_end") (result i32) i32.const 1)
        )"#
    )
}

/// A decoder-shaped module: reads and writes through the ABI, and exports the decode entry point.
fn decoder_with(extra: &str) -> String {
    format!(
        r#"(module
          (import "opencdr" "read" (func (param i64 i64 i64) (result i64)))
          (import "opencdr" "write" (func (param i64 i64) (result i64)))
          (memory (export "memory") 1 4)
          (func (export "opencdr_decode") (param i64 i32 i32 i64 i64 i32) (result i32) i32.const 0)
          {extra}
        )"#
    )
}

/// The identity every pin of these tests carries. It is one value, so no test row repeats a name.
fn test_identity() -> EncoderInfo {
    EncoderInfo {
        name: "test-module".to_owned(),
        version: "0.0.0".to_owned(),
    }
}

/// Builds a host from explicit sources, with pins computed from their bytes unless `pins` says otherwise.
fn build(modules: Vec<ModuleSource>) -> Result<Host, HostError> {
    let pins = modules
        .iter()
        .map(|source| ModulePin::for_module(source, ABI_VERSION, test_identity()))
        .collect();
    Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: ImportFuel {
            per_call: 1_000,
            per_byte: 1,
        },
    })
}

/// The standard identify module and a verifier module of the given WAT, both pinned.
fn with_verifier(verifier_wat: &str) -> Result<Result<Host, HostError>, String> {
    Ok(build(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(wat(verifier_wat)?),
    ]))
}

fn expect_shape(result: Result<Host, HostError>, role: Role, fault: ShapeFault) -> TestResult {
    match result {
        Err(HostError::Shape {
            role: got_role,
            fault: got_fault,
            ..
        }) if got_role == role && got_fault == fault => Ok(()),
        Err(other) => Err(format!("expected {fault:?} for {role:?}, got {other}")),
        Ok(_) => Err(format!(
            "expected {fault:?} for {role:?}, but the host loaded"
        )),
    }
}

#[test]
fn wall_2_the_real_identify_and_verifier_modules_pass_the_load_check() -> TestResult {
    let host = build(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
    ])
    .map_err(|err| err.to_string())?;
    if host.load_report().len() != 2 {
        return Err("the standard host did not record both modules".to_owned());
    }
    Ok(())
}

#[test]
fn wall_2_a_verifier_importing_wasi_is_refused_at_load() -> TestResult {
    let module = verifier_with(
        r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#,
    );
    expect_shape(with_verifier(&module)?, Role::Verifier, ShapeFault::Imports)
}

#[test]
fn wall_2_a_verifier_with_a_bulk_instruction_is_refused_at_load() -> TestResult {
    let module = verifier_with("(func (memory.fill (i32.const 0) (i32.const 0) (i32.const 0)))");
    expect_shape(with_verifier(&module)?, Role::Verifier, ShapeFault::Invalid)
}

#[test]
fn wall_2_a_verifier_with_a_start_function_is_refused_at_load() -> TestResult {
    let module = verifier_with("(func $start) (start $start)");
    expect_shape(with_verifier(&module)?, Role::Verifier, ShapeFault::Start)
}

#[test]
fn wall_2_a_verifier_with_an_extra_export_is_refused_at_load() -> TestResult {
    let module = verifier_with(r#"(func (export "extra") (result i32) i32.const 0)"#);
    expect_shape(with_verifier(&module)?, Role::Verifier, ShapeFault::Exports)
}

#[test]
fn wall_2_a_verifier_with_a_growable_memory_is_refused_at_load() -> TestResult {
    let module = r#"(module
          (memory (export "memory") 1 16)
          (func (export "opencdr_window") (result i32) i32.const 0)
          (func (export "opencdr_verify_step") (param i64) (result i32) i32.const 1)
          (func (export "opencdr_verify_end") (result i32) i32.const 1))"#;
    expect_shape(with_verifier(module)?, Role::Verifier, ShapeFault::Memory)
}

#[test]
fn wall_2_an_identify_module_with_a_second_import_is_refused_at_load() -> TestResult {
    let identify = r#"(module
          (import "opencdr" "read" (func (param i64 i64 i64) (result i64)))
          (import "opencdr" "write" (func (param i64 i64) (result i64)))
          (memory (export "memory") 4 4)
          (func (export "opencdr_identify") (param i64) (result i32) i32.const 0))"#;
    let result = build(vec![
        ModuleSource::Identify(wat(identify)?),
        ModuleSource::Verifier(verifier_bytes()?),
    ]);
    expect_shape(result, Role::Identify, ShapeFault::Imports)
}

#[test]
fn wall_2_a_decoder_missing_its_write_import_is_refused_at_load() -> TestResult {
    let decoder = r#"(module
          (import "opencdr" "read" (func (param i64 i64 i64) (result i64)))
          (memory (export "memory") 1 4)
          (func (export "opencdr_decode") (param i64 i32 i32 i64 i64 i32) (result i32) i32.const 0))"#;
    let result = build(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(Format::Png, wat(decoder)?),
    ]);
    expect_shape(result, Role::Decoder, ShapeFault::Imports)
}

#[test]
fn wall_2_a_decoder_with_a_simd_instruction_is_refused_at_load() -> TestResult {
    let decoder = decoder_with("(func (drop (v128.const i64x2 0 0)))");
    let result = build(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(Format::Png, wat(&decoder)?),
    ]);
    expect_shape(result, Role::Decoder, ShapeFault::Invalid)
}

#[test]
fn wall_2_a_decoder_may_use_bulk_memory_and_the_inventory_records_it() -> TestResult {
    let decoder = decoder_with("(func (memory.fill (i32.const 0) (i32.const 0) (i32.const 0)))");
    let host = build(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(Format::Png, wat(&decoder)?),
    ])
    .map_err(|err| err.to_string())?;
    if host.decoder_formats() != [Format::Png] {
        return Err("the PNG decoder was not loaded".to_owned());
    }
    let bulk = host
        .load_report()
        .iter()
        .find(|entry| entry.role == Role::Decoder)
        .map(|entry| entry.bulk_instructions);
    if bulk != Some(1) {
        return Err(format!("the decoder's bulk inventory is {bulk:?}, not 1"));
    }
    Ok(())
}

#[test]
fn wall_2_a_module_that_is_not_pinned_is_refused() -> TestResult {
    let identify = identify_bytes()?;
    let result = Host::new(HostConfig {
        modules: vec![
            ModuleSource::Identify(identify.clone()),
            ModuleSource::Verifier(verifier_bytes()?),
        ],
        pins: ModulePins::new(vec![ModulePin::for_module(
            &ModuleSource::Identify(identify.clone()),
            ABI_VERSION,
            test_identity(),
        )]),
        import_fuel: ImportFuel {
            per_call: 1,
            per_byte: 1,
        },
    });
    match result {
        Err(HostError::Unpinned {
            role: Role::Verifier,
            ..
        }) => Ok(()),
        Err(other) => Err(format!("expected Unpinned for the verifier, got {other}")),
        Ok(_) => Err("an unpinned verifier was loaded".to_owned()),
    }
}

#[test]
fn wall_2_a_module_that_does_not_match_its_hash_is_refused() -> TestResult {
    let result = Host::new(HostConfig {
        modules: vec![
            ModuleSource::Identify(identify_bytes()?),
            ModuleSource::Verifier(verifier_bytes()?),
        ],
        pins: ModulePins::new(vec![
            ModulePin::for_module(
                &ModuleSource::Identify(identify_bytes()?),
                ABI_VERSION,
                test_identity(),
            ),
            // The verifier's pin is the right row with a wrong digest, the one deviation this test makes.
            ModulePin {
                sha256: [0; 32],
                ..ModulePin::for_module(
                    &ModuleSource::Verifier(verifier_bytes()?),
                    ABI_VERSION,
                    test_identity(),
                )
            },
        ]),
        import_fuel: ImportFuel {
            per_call: 1,
            per_byte: 1,
        },
    });
    match result {
        Err(HostError::HashMismatch {
            role: Role::Verifier,
            ..
        }) => Ok(()),
        Err(other) => Err(format!("expected HashMismatch, got {other}")),
        Ok(_) => Err("a verifier with the wrong hash was loaded".to_owned()),
    }
}

#[test]
fn wall_2_the_verifier_is_mandatory_and_the_import_budget_must_be_positive() -> TestResult {
    let identify = identify_bytes()?;
    let missing = build(vec![ModuleSource::Identify(identify)]);
    if !matches!(
        missing,
        Err(HostError::Missing {
            role: Role::Verifier
        })
    ) {
        return Err("a host without a verifier was built".to_owned());
    }
    let zero = Host::new(HostConfig {
        modules: vec![],
        pins: ModulePins::shipped(),
        import_fuel: ImportFuel {
            per_call: 0,
            per_byte: 1,
        },
    });
    if !matches!(zero, Err(HostError::ZeroCallFuel)) {
        return Err("a zero per-call fuel was accepted".to_owned());
    }
    Ok(())
}
