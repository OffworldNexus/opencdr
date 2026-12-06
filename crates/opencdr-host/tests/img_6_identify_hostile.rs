//! IMG-6 on the identify run: a hostile identify guest, loaded through the same load check as the real one,
//! ends as a typed refusal and never as a crash or a hang. A trap, a refused read and an endless loop each
//! have their own classification (ADR-0001 decision 8; design §4.2).

mod common;

use common::{TestResult, host_of, verifier_bytes, wat};
use opencdr_host::{IdentifyOutcome, ModuleSource};
use opencdr_policy::Code;

/// An identify module with the given body: it imports `read` and exports the memory and `opencdr_identify`.
fn identify_with(body: &str) -> Result<Vec<u8>, String> {
    wat(&format!(
        r#"(module
          (import "opencdr" "read" (func $read (param i64 i64 i64) (result i64)))
          (memory (export "memory") 4 4)
          (func (export "opencdr_identify") (param i64) (result i32)
            {body}))"#
    ))
}

/// The refusal of an outcome, or an error if the guest was named.
fn refusal_of(outcome: IdentifyOutcome) -> Result<(Code, Option<&'static str>), String> {
    match outcome {
        IdentifyOutcome::Refused(rejected) => Ok((rejected.code(), rejected.key())),
        IdentifyOutcome::Identified(id) => Err(format!("a hostile guest was named as {id:?}")),
    }
}

fn host_with_identify(body: &str) -> Result<opencdr_host::Host, String> {
    host_of(vec![
        ModuleSource::Identify(identify_with(body)?),
        ModuleSource::Verifier(verifier_bytes()?),
    ])
}

#[test]
fn img_6_an_identify_guest_that_traps_is_malformed_input() -> TestResult {
    let host = host_with_identify("unreachable")?;
    let (code, _) = refusal_of(host.identify(b"anything"))?;
    if code != Code::MalformedInput {
        return Err(format!(
            "a trapping identify guest was {code:?}, not malformed-input"
        ));
    }
    Ok(())
}

#[test]
fn img_6_an_identify_guest_that_reads_past_its_prefix_is_malformed_input() -> TestResult {
    // The read asks for 300 bytes: past the 256-byte prefix, so the host refuses it and records why. The
    // guest then returns a valid id, but the record decides the outcome.
    let host = host_with_identify(
        "(drop (call $read (i64.const 0) (i64.const 0) (i64.const 300))) i32.const 1",
    )?;
    let (code, _) = refusal_of(host.identify(&[0_u8; 512]))?;
    if code != Code::MalformedInput {
        return Err(format!(
            "an out-of-window read was {code:?}, not malformed-input"
        ));
    }
    Ok(())
}

#[test]
fn img_6_an_identify_guest_that_never_returns_is_malformed_input_without_a_key() -> TestResult {
    // The identify VM's budget is constant and fixed-work: exhausting it names no policy key.
    let host = host_with_identify("(loop $spin (br $spin)) i32.const 0")?;
    let (code, key) = refusal_of(host.identify(b"anything"))?;
    if code != Code::MalformedInput || key.is_some() {
        return Err(format!(
            "an endless identify guest was {code:?} with key {key:?}"
        ));
    }
    Ok(())
}
