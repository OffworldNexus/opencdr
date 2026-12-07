//! `opencdr disarm`: the one command that writes an image. Every usage check runs before the first byte of input is
//! read: the policy, the terminals, the output target. A rejection is printed as the policy renders it, and its exit
//! status is its code's; an internal error is the same, from `Code::InternalError`.

use std::path::Path;

use opencdr::{Alternatives, Code, Disarmed, Engine, Note, Rejected, notes};

use crate::args::{Disarm, Verbosity, usage};
use crate::exit::{DISARMED, Failure};
use crate::input::read_input;
use crate::output::{check_target, write_file};
use crate::policies;
use crate::render::{Block, Doc, Sink, Stream, Text};

/// Runs `disarm` over the injected streams and returns the exit status.
pub fn run(disarm: &Disarm, sink: &mut Sink<'_, '_>) -> u8 {
    sink.set_verbosity(disarm.verbosity);
    let alternatives = match policies::alternatives(disarm) {
        Ok(list) => list,
        Err(message) => return sink.fail(Failure::usage(message)),
    };
    let target = named(disarm.output.as_deref()).map(Path::new);
    let input = named(disarm.input.as_deref()).map(Path::new);
    if target.is_none()
        && let Err(failure) = sink.check_image()
    {
        return sink.fail(failure);
    }
    if input.is_none() && sink.streams.terminal.stdin {
        return sink.fail(Failure::usage(usage(
            "no input: name a file, or pipe one to standard input",
        )));
    }
    if let Some(Err(failure)) = target.map(|target| check_target(target, input, disarm.force)) {
        return sink.fail(failure);
    }
    let cap = input_cap(&alternatives);
    let bytes = match read_input(disarm.input.as_deref(), sink.streams.stdin, cap) {
        Ok(bytes) => bytes,
        Err(failure) => return sink.fail(failure),
    };
    let engine = match Engine::new() {
        Ok(engine) => engine,
        Err(_) => return sink.fail(Failure::rejected(&Rejected::new(Code::InternalError))),
    };
    match engine.disarm(&bytes, &alternatives) {
        Ok(done) => finish(&done, &alternatives, target, sink),
        Err(rejected) => sink.fail(Failure::rejected(&rejected)),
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

/// Writes the bytes to the target, then the notes of what changed, the encoder's only at `-v`.
fn finish(
    done: &Disarmed,
    alternatives: &Alternatives,
    target: Option<&Path>,
    sink: &mut Sink<'_, '_>,
) -> u8 {
    let written = match target {
        Some(path) => write_file(path, &done.bytes),
        None => sink.image(&done.bytes),
    };
    if let Err(failure) = written {
        return sink.fail(failure);
    }
    sink.doc(Stream::Stderr, &notes_doc(done, alternatives));
    DISARMED
}

/// The notes of a run as a document: each at the verbosity that shows it (the encoder's is `-v` only).
fn notes_doc(done: &Disarmed, alternatives: &Alternatives) -> Doc {
    let mut doc = Doc::default();
    for note in notes(done, alternatives) {
        let at = if matches!(note, Note::Encoder { .. }) {
            Verbosity::Verbose
        } else {
            Verbosity::Normal
        };
        doc = doc.with(at, Block::Code(vec![Text::plain(note.to_string())]));
    }
    doc
}
