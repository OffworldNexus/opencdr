//! WALL-1 on the window (ADR-0001 decision 6, design §4.2): the host writes each frame at the offset the
//! IR constants name, and the real verifier module reads it there. A frame placed at a skewed offset is
//! refused, so a host that writes the window wrongly cannot pass a frame off as valid.

use opencdr_ir::{Frame, WINDOW_FRAME_AT};
use opencdr_policy::{AttemptParams, Channels, Format, Kind, Policy};
use wasmtime::{Engine, Module};

use std::time::{Duration, Instant};

use super::{Verdict, VerifierVm};
use crate::engine::build_engine;
use crate::error::HostError;

/// The attempt deadline the window tests run under: far longer than any step takes.
const DEADLINE: Duration = Duration::from_secs(10);

/// The verifier module the build produces. Missing, the test fails and says how to build it.
fn verifier_module() -> Result<(Engine, Module), String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../dist/verifier/verifier.wasm"
    );
    let bytes = std::fs::read(path).map_err(|err| {
        format!("cannot read the verifier module ({err}); build it with `make verifier`")
    })?;
    let engine = build_engine().map_err(|err| err.to_string())?;
    let module = Module::new(&engine, &bytes).map_err(|err| err.to_string())?;
    Ok((engine, module))
}

/// The attempt parameters of a gray 8-bit PNG, with no metadata.
fn gray_params() -> Result<AttemptParams, String> {
    Policy::builder()
        .kind(Kind::Image)
        .channels(Channels::Gray)
        .output_format(Format::Png)
        .build()
        .map_err(|err| format!("the policy does not build: {err:?}"))?
        .attempt_params()
        .map_err(|rejected| format!("the attempt is refused: {:?}", rejected.code()))
}

/// The canonical `Begin` frame: sixteen bytes, its tag, its length and its magic and version.
fn begin_frame() -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    Frame::Begin
        .encode(&mut bytes)
        .map_err(|err| format!("the Begin frame does not encode: {err:?}"))?;
    Ok(bytes)
}

#[test]
fn wall_1_a_frame_written_where_the_window_says_is_accepted() -> Result<(), String> {
    let (engine, module) = verifier_module()?;
    let begin = begin_frame()?;
    let mut vm =
        VerifierVm::instantiate(&engine, &module, &gray_params()?, Instant::now() + DEADLINE)
            .map_err(|err| err.to_string())?;
    if vm.step(&begin) != Verdict::Accepted {
        return Err("the canonical Begin was refused at its window offset".to_owned());
    }
    Ok(())
}

/// A deadline that is already behind the clock is the deadline's own error, never a setup fault (#313).
#[test]
fn res_3_a_verifier_started_past_its_deadline_reports_the_deadline() -> Result<(), String> {
    let (engine, module) = verifier_module()?;
    match VerifierVm::instantiate(&engine, &module, &gray_params()?, Instant::now()) {
        Err(HostError::DeadlinePassed) => Ok(()),
        Err(other) => Err(format!("a past deadline was reported as: {other}")),
        Ok(_) => Err("a verifier started past its deadline".to_owned()),
    }
}

#[test]
fn wall_1_a_frame_skewed_past_its_window_slot_is_refused() -> Result<(), String> {
    let (engine, module) = verifier_module()?;
    let begin = begin_frame()?;
    let mut vm =
        VerifierVm::instantiate(&engine, &module, &gray_params()?, Instant::now() + DEADLINE)
            .map_err(|err| err.to_string())?;
    // The parameters and the state go where the window says; the frame lands eight bytes late, so the
    // verifier reads the wrong tag and length and must refuse it.
    vm.load_window(&[])
        .map_err(|()| "the window could not be loaded".to_owned())?;
    vm.write_at(WINDOW_FRAME_AT + 8, &begin)
        .map_err(|()| "the skewed frame could not be written".to_owned())?;
    let frame_len = i64::try_from(begin.len()).map_err(|err| err.to_string())?;
    if vm.call_step(frame_len) != Verdict::Refused {
        return Err("a frame skewed past its window slot was accepted".to_owned());
    }
    Ok(())
}
