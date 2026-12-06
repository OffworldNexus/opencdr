//! The guards of one attempt: a frame offered after End is refused before the verifier, a stack overflow is a
//! contained trap, a VM that ends without finishing is a host fault (never a hang), and an encoder that starts late
//! cannot outlive the attempt's deadline (ADR-0001 decision 5, the close rule; ADR-0003 decisions 7 and 11).

use std::sync::Arc;
use std::time::{Duration, Instant};

use opencdr_policy::{Code, Format};

use super::{attempt, disarmed, expect_code, limits, png_route, rejected, run};
use crate::link::{Event, Exit, Link, Turn, Yield};
use crate::outcome::{Budgets, trap_rejection};
use crate::testkit::{TestResult, echo_encoder, golden_frames, host};
use crate::vm::TrapKind;

#[test]
fn wall_2_a_frame_after_end_is_invalid_ir() -> TestResult {
    // The complete stream, then a second Begin: nothing may follow End.
    let mut frames = golden_frames()?;
    let begin = frames.first().cloned().ok_or("the stream has no frames")?;
    frames.push(begin);
    let host = host(
        &[(Format::Png, crate::testkit::decoder_writing(&frames, 0))],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::InvalidIr,
    )
}

#[test]
fn wall_2_a_stack_overflow_is_a_contained_malformed_input() -> TestResult {
    // A decoder that recurses without end: the guest's stack bound traps it, and the host stays up.
    let text = r#"(module
  (import "opencdr" "read" (func $read (param i64 i64 i64) (result i64)))
  (import "opencdr" "write" (func $write (param i64 i64) (result i64)))
  (memory (export "memory") 16 64)
  (func $deep (param i32) (result i32) (call $deep (local.get 0)))
  (func (export "opencdr_decode") (param i64 i32 i32 i64 i64 i32) (result i32)
    (call $deep (i32.const 0))))"#;
    let host = host(
        &[(Format::Png, text.to_owned())],
        &[(Format::Png, echo_encoder())],
    )?;
    expect_code(
        run(&host, png_route(), &attempt(&[])?, &limits()).0,
        Code::MalformedInput,
    )?;
    // The same host then serves the next document.
    let frames = golden_frames()?;
    let host = host_serving(&frames)?;
    disarmed(run(&host, png_route(), &attempt(&[])?, &limits()).0).map(|_| ())
}

/// A host whose decoder writes `frames`, for the "next document" check.
fn host_serving(frames: &[Vec<u8>]) -> Result<crate::host::Host, String> {
    host(
        &[(Format::Png, crate::testkit::decoder_writing(frames, 0))],
        &[(Format::Png, echo_encoder())],
    )
}

#[test]
fn wall_2_a_vm_that_ends_without_finishing_is_a_host_fault_not_a_hang() -> TestResult {
    let link = Arc::new(Link::new());
    let worker = {
        let link = Arc::clone(&link);
        std::thread::spawn(move || {
            if link.await_turn(Turn::Decoder) {
                return;
            }
            // The run is abandoned by a panic: the exit guard reports the VM as a host fault while unwinding.
            let _exit = Exit::new(&link, Turn::Decoder);
            std::panic::resume_unwind(Box::new("the decoder thread fails"));
        })
    };
    let event = link.run(Turn::Decoder, Instant::now() + Duration::from_secs(10));
    if event != Event::Yielded(Yield::DecoderEnd) {
        return Err(format!("a panicking VM gave {event:?}, not its end"));
    }
    let Some(end) = link.take_decoder_end() else {
        return Err("a panicking VM left no end".to_owned());
    };
    if end.status != Err(TrapKind::Host) {
        return Err(format!("a panicking VM ended as {:?}", end.status));
    }
    if worker.join().is_ok() {
        return Err("the worker thread did not panic".to_owned());
    }
    let budgets = Budgets::resolve(&limits()).ok_or("the limits do not resolve")?;
    let got = trap_rejection(TrapKind::Host, crate::config::Role::Decoder, &budgets).code();
    if got != Code::InternalError {
        return Err(format!("a host fault was {got:?}, not internal-error"));
    }
    Ok(())
}

#[test]
fn wall_2_an_encoder_that_starts_late_cannot_outlive_the_attempt() -> TestResult {
    // The decoder finishes at once, so the encoder is the VM that runs on: it reads the first frame, which proves it
    // started, then spins with no import. Only the attempt's deadline can stop it.
    let frames = golden_frames()?;
    let spinning = crate::testkit::encoder_module(
        "(local.set $n (call $read (i64.const 0) (i64.const 4096) (i64.const 16)))
         (loop $spin (br $spin))
         (i32.const 0)",
    );
    let host = host(
        &[(Format::Png, crate::testkit::decoder_writing(&frames, 0))],
        &[(Format::Png, spinning)],
    )?;
    let mut budget = limits();
    budget.max_fuel = Some(1 << 50);
    budget.max_time = Some(Duration::from_secs(2));
    let started = Instant::now();
    let (outcome, link) = run(&host, png_route(), &attempt(&[])?, &budget);
    let elapsed = started.elapsed();
    if link.encoder_high_water() == 0 {
        return Err("the encoder read no frame, so it never started".to_owned());
    }
    let got = rejected(outcome)?;
    if got.code() != Code::TimeExceeded {
        return Err(format!(
            "the attempt ended as {:?}, not time-exceeded",
            got.code()
        ));
    }
    // The deadline is 2 s and the encoder starts at once, so the attempt ends near 2 s. A late encoder that were
    // given a fresh 2 s would not be stopped by the attempt's clock; 750 ms of slack covers a loaded machine.
    if elapsed > Duration::from_millis(2_750) {
        return Err(format!("the attempt outlived its deadline: {elapsed:?}"));
    }
    Ok(())
}
