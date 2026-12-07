//! WALL-2 (guests have no powers): the C recipe's probe, built by `make c-guest` into `dist/c-guest/probe.wasm`, is a
//! C-backed decoder whose imports and exports are the decoder ABI's (ADR-0001 decisions 2, 3 and 9). The real host's load
//! check accepts it next to the real identify and verifier. The test reads the module and never builds it; a missing file
//! names the command that builds it.
//!
//! The C-specific refusals (a WASI import, two memories, a start function) are covered by the checker's self-test
//! (`scripts/wasm_check_cdecoder.py`), not here. The host's own refusals of a module by role are covered by
//! `wall_2_load_check.rs`.

mod common;

use common::{TestResult, identify_bytes, verifier_bytes};
use opencdr_host::{
    ABI_VERSION, EncoderInfo, Host, HostConfig, ImportFuel, ModulePin, ModulePins, ModuleSource,
    Role,
};
use opencdr_policy::Format;

/// The probe module `make c-guest` writes, under the workspace's `dist/` (the path is relative to this crate).
fn probe_bytes() -> Result<Vec<u8>, String> {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/c-guest/probe.wasm");
    std::fs::read(&path).map_err(|err| {
        format!(
            "cannot read {}: {err}; build it with `make c-guest`; `make rs-test` builds it when it is missing or stale",
            path.display()
        )
    })
}

#[test]
fn wall_2_the_c_probe_decoder_passes_the_load_check() -> TestResult {
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        // The probe stands in for the first C-backed decoder (JPEG, #28): the load check reads only its shape.
        ModuleSource::Decoder(Format::Jpeg, probe_bytes()?),
    ];
    let identity = EncoderInfo {
        name: "c-probe".to_owned(),
        version: "0.0.0".to_owned(),
    };
    let pins = modules
        .iter()
        .map(|module| ModulePin::for_module(module, ABI_VERSION, identity.clone()))
        .collect();
    let host = Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: ImportFuel {
            per_call: 1_000,
            per_byte: 1,
        },
    })
    .map_err(|err| err.to_string())?;
    if host.decoder_formats() != [Format::Jpeg] {
        return Err("the C probe decoder was not loaded".to_owned());
    }
    if !host
        .load_report()
        .iter()
        .any(|entry| entry.role == Role::Decoder)
    {
        return Err("the load report has no decoder entry".to_owned());
    }
    Ok(())
}
