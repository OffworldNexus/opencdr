//! The dispatcher: parses the arguments and runs the command over the injected streams. It returns the exit status and
//! reads nothing from the process itself.

use std::ffi::OsString;

use crate::args::{Command, usage};
use crate::cli;
use crate::disarm::say;
use crate::exit::{Failure, USAGE};
use crate::output::write_stdout;
use crate::streams::{Env, Streams};
use crate::{budget, disarm};

/// The version the binary reports: this crate's own.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Runs the command line `args` (after the program name) and returns the exit status (see `exit::TABLE`).
pub fn run(env: &Env, args: &[OsString], streams: &mut Streams<'_>) -> u8 {
    let mut words = Vec::with_capacity(args.len());
    for arg in args {
        match arg.to_str() {
            Some(text) => words.push(text.to_owned()),
            None => {
                let text = usage("arguments must be text (UTF-8)");
                say(
                    streams.stderr,
                    &env.style(streams.terminal.stderr).error(&text),
                );
                return USAGE;
            }
        }
    }
    match cli::parse(&words) {
        Err(text) => {
            say(
                streams.stderr,
                &env.style(streams.terminal.stderr).error(&text),
            );
            USAGE
        }
        Ok(Command::Print(text)) => {
            say(streams.stdout, text.trim_end());
            0
        }
        Ok(Command::Version) => {
            say(streams.stdout, &format!("opencdr {VERSION}"));
            0
        }
        Ok(Command::Completions(shell)) => {
            match write_stdout(streams.stdout, &cli::script(shell)) {
                Ok(()) => 0,
                Err(failure) => fail(streams, *env, failure),
            }
        }
        Ok(Command::Disarm(disarm_args)) => disarm::run(&disarm_args, *env, streams),
        Ok(Command::Budget(budget_args)) => budget::run(&budget_args, *env, streams),
    }
}

/// Prints a failure on standard error (coloured only on a terminal) and returns its status.
fn fail(streams: &mut Streams<'_>, env: Env, failure: Failure) -> u8 {
    say(
        streams.stderr,
        &env.style(streams.terminal.stderr).error(failure.text()),
    );
    failure.status()
}
