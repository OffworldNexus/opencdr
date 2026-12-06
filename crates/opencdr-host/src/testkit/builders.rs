//! Host builders of the test fixtures: a host of the real identify and verifier modules (from `opencdr-testkit`)
//! and of WAT decoders and encoders, pinned by their own bytes. A test that wants a pin that does not match
//! builds its `HostConfig` by hand instead.

use crate::config::{
    ABI_VERSION, EncoderInfo, HostConfig, ImportFuel, ModulePin, ModulePins, ModuleSource, Role,
};
use crate::host::Host;
use opencdr_policy::Format;

use super::guests::{decoder_writing, echo_encoder};

/// The result of a test: an error names what to do, so a failure is never a silent skip.
pub type TestResult = Result<(), String>;

/// The identify module's bytes, built for wasm32 through `opencdr-testkit`.
///
/// # Errors
///
/// As `opencdr_testkit::identify_wasm_bytes`.
pub fn identify_bytes() -> Result<Vec<u8>, String> {
    opencdr_testkit::identify_wasm_bytes(&opencdr_testkit::default_wasm_target_dir())
}

/// The verifier module's bytes (`dist/verifier/verifier.wasm`), from `make verifier`.
///
/// # Errors
///
/// As `opencdr_testkit::verifier_module_bytes`.
pub fn verifier_bytes() -> Result<Vec<u8>, String> {
    opencdr_testkit::verifier_module_bytes()
}

/// Compiles WAT text to a binary module (the `wat` crate).
///
/// # Errors
///
/// A message when the text does not parse.
pub fn wat(text: &str) -> Result<Vec<u8>, String> {
    wat::parse_str(text).map_err(|err| format!("the test guest does not parse: {err}"))
}

/// The import budget every test uses: a call costs 1,000 fuel and one unit per byte.
#[must_use]
pub fn import_fuel() -> ImportFuel {
    ImportFuel {
        per_call: 1_000,
        per_byte: 1,
    }
}

/// The name of the test encoder every fixture host pins, as `Disarmed.encoder` reports it.
pub const TEST_ENCODER_NAME: &str = "test-encoder";
/// The pinned version of the test encoder.
pub const TEST_ENCODER_VERSION: &str = "0.1.0";

/// The name and version a fixture pins a module under. Only the encoder's identity is ever asserted.
fn identity_of(module: &ModuleSource) -> EncoderInfo {
    let (name, version) = match module.role() {
        Role::Identify => ("test-identify", "0.0.0"),
        Role::Verifier => ("test-verifier", "0.0.0"),
        Role::Decoder => ("test-decoder", "0.0.0"),
        Role::Encoder => (TEST_ENCODER_NAME, TEST_ENCODER_VERSION),
    };
    EncoderInfo {
        name: name.to_owned(),
        version: version.to_owned(),
    }
}

/// A host of these modules, each pinned by its own bytes.
///
/// # Errors
///
/// The host's construction error, as text.
pub fn host_of(modules: Vec<ModuleSource>) -> Result<Host, String> {
    let pins = modules
        .iter()
        .map(|module| ModulePin::for_module(module, ABI_VERSION, identity_of(module)))
        .collect();
    Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|err| err.to_string())
}

/// The standard host: the real identify module and the real verifier module.
///
/// # Errors
///
/// When an artifact is missing (with the setup command) or the host does not load.
pub fn standard_host() -> Result<Host, String> {
    host_of(vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
    ])
}

/// A host with the real identify and verifier modules, and these WAT decoders and encoders (each given as WAT
/// text, keyed by its format).
///
/// # Errors
///
/// When an artifact is missing, a guest does not parse, or the host does not load.
pub fn host(decoders: &[(Format, String)], encoders: &[(Format, String)]) -> Result<Host, String> {
    let mut modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
    ];
    for (format, text) in decoders {
        modules.push(ModuleSource::Decoder(*format, wat(text)?));
    }
    for (format, text) in encoders {
        modules.push(ModuleSource::Encoder(*format, wat(text)?));
    }
    host_of(modules)
}

/// The usual host: the golden decoder replaying `frames` with `status`, and the echo encoder for PNG.
///
/// # Errors
///
/// As [`host`].
pub fn golden_host(frames: &[Vec<u8>], status: i32) -> Result<Host, String> {
    host(
        &[(Format::Png, decoder_writing(frames, status))],
        &[(Format::Png, echo_encoder())],
    )
}
