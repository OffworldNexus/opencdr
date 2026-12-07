//! The dispatcher: reads the colour choice, parses the arguments and runs the command over the injected streams. It returns
//! the exit status and reads nothing from the process itself.

use std::ffi::OsString;

use crate::args::{Command, Verbosity, usage};
use crate::exit::{DISARMED, Failure, io_message};
use crate::render::{Block, Doc, Role, Sink, Stream, Text};
use crate::streams::{Env, Streams};
use crate::{budget, cli, disarm};

/// The version the binary reports: this crate's own.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Runs the command line `args` (after the program name) and returns the exit status (see `exit::TABLE`).
pub fn run(env: &Env, args: &[OsString], streams: &mut Streams<'_>) -> u8 {
    let words: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let mut sink = Sink::new(streams, *env, cli::color_choice(&words));
    if args.iter().any(|arg| arg.to_str().is_none()) {
        return sink.fail(Failure::usage(usage("arguments must be text (UTF-8)")));
    }
    let command = match cli::parse(&words) {
        Ok(command) => command,
        Err(failure) => return sink.fail(failure),
    };
    match command {
        Command::Print(doc) => print_doc(&mut sink, &doc),
        Command::Version => print_doc(
            &mut sink,
            &Doc::default().with(
                Verbosity::Quiet,
                Block::Line(Text::plain("opencdr ").then(Role::Text, VERSION)),
            ),
        ),
        Command::Completions(shell) => {
            let script = String::from_utf8_lossy(&cli::script(shell)).into_owned();
            match sink.script(&script) {
                Ok(()) => DISARMED,
                Err(_) => sink.fail(Failure::io(io_message(
                    "standard output could not be written",
                ))),
            }
        }
        Command::Disarm(disarm_args) => disarm::run(&disarm_args, &mut sink),
        Command::Budget(budget_args) => budget::run(&budget_args, &mut sink),
    }
}

/// Prints a document the command produces on standard output. Such a document is printed at every verbosity.
fn print_doc(sink: &mut Sink<'_, '_>, doc: &Doc) -> u8 {
    sink.doc(Stream::Stdout, doc);
    DISARMED
}
