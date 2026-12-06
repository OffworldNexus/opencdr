//! `opencdr disarm`: the one command that writes an image. Every usage check runs before the first byte of input is
//! read: the policy, the terminals, the output target. A rejection is printed as the policy renders it, and its exit
//! status is its code's; an internal error is the same, from `Code::InternalError`.

use std::path::Path;

use opencdr::{Alternatives, Code, Disarmed, Engine, Note, Rejected, notes};

use crate::args::{Disarm, Verbosity, usage};
use crate::exit::{DISARMED, Failure, INTERNAL};
use crate::input::read_input;
use crate::output::{check_target, write_file, write_stdout};
use crate::policies;
use crate::streams::{Env, Streams};

/// Runs `disarm` over the injected streams and returns the exit status.
pub fn run(disarm: &Disarm, env: Env, streams: &mut Streams<'_>) -> u8 {
    let style = env.style(streams.terminal.stderr);
    let alternatives = match policies::alternatives(disarm) {
        Ok(list) => list,
        Err(text) => return fail(streams, env, Failure::Usage(text)),
    };
    let target = named(disarm.output.as_deref()).map(Path::new);
    let input = named(disarm.input.as_deref()).map(Path::new);
    if target.is_none() && streams.terminal.stdout {
        return fail(
            streams,
            env,
            Failure::Usage(usage(
                "refusing to write image bytes to a terminal\n  change: name an output with -o FILE, or pipe the output",
            )),
        );
    }
    if input.is_none() && streams.terminal.stdin {
        return fail(
            streams,
            env,
            Failure::Usage(usage(
                "no input: name a file, or pipe one to standard input",
            )),
        );
    }
    if let Some(Err(failure)) = target.map(|target| check_target(target, input, disarm.force)) {
        return fail(streams, env, failure);
    }
    let cap = input_cap(&alternatives);
    let bytes = match read_input(disarm.input.as_deref(), streams.stdin, cap) {
        Ok(bytes) => bytes,
        Err(failure) => return fail(streams, env, failure),
    };
    let engine = match Engine::new() {
        Ok(engine) => engine,
        Err(_) => {
            let rejected = Rejected::new(Code::InternalError);
            crate::disarm::say(streams.stderr, &style.error(&rejected.render()));
            return INTERNAL;
        }
    };
    match engine.disarm(&bytes, &alternatives) {
        Ok(done) => finish(&done, &alternatives, target, disarm.verbosity, env, streams),
        Err(rejected) => {
            say(streams.stderr, &style.error(&rejected.render()));
            rejected.code().exit_status()
        }
    }
}

/// The path a flag names, when it names one: `None` for standard input or output (absent or `-`).
fn named(path: Option<&str>) -> Option<&str> {
    path.filter(|path| *path != "-")
}

/// The largest input cap of the run's alternatives: the most the input is read to.
fn input_cap(alternatives: &Alternatives) -> u64 {
    alternatives
        .iter()
        .map(|alternative| {
            alternative
                .policy()
                .resolved_limits()
                .max_input_bytes
                .unwrap_or_default()
        })
        .max()
        .unwrap_or_default()
}

/// Writes the bytes to the target, then the notes the verbosity asks for.
fn finish(
    done: &Disarmed,
    alternatives: &Alternatives,
    target: Option<&Path>,
    verbosity: Verbosity,
    env: Env,
    streams: &mut Streams<'_>,
) -> u8 {
    let written = match target {
        Some(path) => write_file(path, &done.bytes),
        None => write_stdout(streams.stdout, &done.bytes),
    };
    if let Err(failure) = written {
        return fail(streams, env, failure);
    }
    if verbosity != Verbosity::Quiet {
        for note in notes(done, alternatives.as_slice().len()) {
            if matches!(note, Note::Encoder { .. }) && verbosity != Verbosity::Verbose {
                continue;
            }
            say(streams.stderr, &note.to_string());
        }
    }
    DISARMED
}

/// Prints a failure on standard error (coloured only on a terminal) and returns its status.
fn fail(streams: &mut Streams<'_>, env: Env, failure: Failure) -> u8 {
    say(
        streams.stderr,
        &env.style(streams.terminal.stderr).error(failure.text()),
    );
    failure.status()
}

/// One line on a stream. A stream that cannot be written has nowhere to report the failure, so it is dropped.
pub fn say(stream: &mut dyn std::io::Write, text: &str) {
    let _ = writeln!(stream, "{text}");
}
