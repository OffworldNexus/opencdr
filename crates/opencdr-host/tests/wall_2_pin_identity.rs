//! WALL-2 on the pin's identity (ADR-0002 decision 7): the name and version of a pin are what `Disarmed.encoder`
//! reports, so `Host::new` refuses an identity that is empty, longer than 64 characters, or not printable ASCII.
//! The refusal is a typed `HostError` that names the role and carries none of the pin's text.

mod common;

use common::{TestResult, identify_bytes, verifier_bytes};
use opencdr_host::{
    ABI_VERSION, EncoderInfo, Host, HostConfig, HostError, ImportFuel, ModulePin, ModulePins,
    ModuleSource, Role,
};

/// An identity every row of these tests may carry when the test does not vary it.
fn sound() -> EncoderInfo {
    identity("test-module", "0.0.0")
}

fn identity(name: &str, version: &str) -> EncoderInfo {
    EncoderInfo {
        name: name.to_owned(),
        version: version.to_owned(),
    }
}

/// Loads the real identify and verifier modules with the verifier's pin under `verifier_identity`, and returns the
/// load's result.
fn load_with(verifier_identity: EncoderInfo) -> Result<Host, String> {
    let identify = identify_bytes()?;
    let verifier = verifier_bytes()?;
    let pins = vec![
        ModulePin::for_module(
            &ModuleSource::Identify(identify.clone()),
            ABI_VERSION,
            sound(),
        ),
        ModulePin::for_module(
            &ModuleSource::Verifier(verifier.clone()),
            ABI_VERSION,
            verifier_identity,
        ),
    ];
    Host::new(HostConfig {
        modules: vec![
            ModuleSource::Identify(identify),
            ModuleSource::Verifier(verifier),
        ],
        pins: ModulePins::new(pins),
        import_fuel: ImportFuel {
            per_call: 1_000,
            per_byte: 1,
        },
    })
    .map_err(|error| format!("the load failed: {error}"))
}

/// The verifier's pin refused with this identity, as the load's error.
fn refused(verifier_identity: EncoderInfo) -> TestResult {
    match load_with(verifier_identity) {
        Err(error) if error.contains("the load failed: the pin of") => Ok(()),
        Err(error) => Err(format!(
            "a bad identity was refused with another error: {error}"
        )),
        Ok(_) => Err("a pin with a bad identity was loaded".to_owned()),
    }
}

#[test]
fn wall_2_an_empty_pin_name_is_refused_as_bad_identity() -> TestResult {
    refused(identity("", "0.0.0"))
}

#[test]
fn wall_2_a_control_character_in_a_pin_version_is_refused_as_bad_identity() -> TestResult {
    refused(identity("test-verifier", "1.0\n"))
}

#[test]
fn wall_2_a_name_longer_than_64_characters_is_refused_as_bad_identity() -> TestResult {
    refused(identity(&"a".repeat(65), "0.0.0"))
}

#[test]
fn wall_2_a_non_ascii_pin_name_is_refused_as_bad_identity() -> TestResult {
    refused(identity("vérifier", "0.0.0"))
}

#[test]
fn wall_2_a_printable_ascii_identity_of_64_characters_is_loaded() -> TestResult {
    load_with(identity(&"a".repeat(64), "1.2.3 (test)")).map(|_| ())
}

#[test]
fn wall_2_the_refusal_names_the_role_and_no_pin_text() -> TestResult {
    let identify = identify_bytes()?;
    let verifier = verifier_bytes()?;
    let pins = vec![
        ModulePin::for_module(
            &ModuleSource::Identify(identify.clone()),
            ABI_VERSION,
            sound(),
        ),
        ModulePin::for_module(
            &ModuleSource::Verifier(verifier.clone()),
            ABI_VERSION,
            identity("bad\tname", "0.0.0"),
        ),
    ];
    let error = match Host::new(HostConfig {
        modules: vec![
            ModuleSource::Identify(identify),
            ModuleSource::Verifier(verifier),
        ],
        pins: ModulePins::new(pins),
        import_fuel: ImportFuel {
            per_call: 1_000,
            per_byte: 1,
        },
    }) {
        Err(error) => error,
        Ok(_) => return Err("a tab in the pin name was loaded".to_owned()),
    };
    if error
        != (HostError::BadIdentity {
            role: Role::Verifier,
            format: None,
        })
    {
        return Err(format!(
            "the refusal was {error:?}, not a bad identity of the verifier"
        ));
    }
    if error.to_string().contains("bad\tname") {
        return Err("the refusal carries the pin's own text".to_owned());
    }
    Ok(())
}
