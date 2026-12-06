//! The composition root of the `opencdr` command: the one place that reads the environment (`NO_COLOR`, `TERM`) and asks
//! each standard stream whether it is a terminal. Everything else is in the library, which takes them as values.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{self, IsTerminal};
use std::process::ExitCode;

use opencdr_cli::{Env, Streams, Terminal, run};

fn main() -> ExitCode {
    let env = Env {
        no_color: std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()),
        term_dumb: std::env::var_os("TERM").is_some_and(|value| value == "dumb"),
    };
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let (stdin, stdout, stderr) = (io::stdin(), io::stdout(), io::stderr());
    let terminal = Terminal {
        stdin: stdin.is_terminal(),
        stdout: stdout.is_terminal(),
        stderr: stderr.is_terminal(),
    };
    let (mut stdin, mut stdout, mut stderr) = (stdin.lock(), stdout.lock(), stderr.lock());
    let mut streams = Streams {
        stdin: &mut stdin,
        stdout: &mut stdout,
        stderr: &mut stderr,
        terminal,
    };
    ExitCode::from(run(&env, &args, &mut streams))
}
