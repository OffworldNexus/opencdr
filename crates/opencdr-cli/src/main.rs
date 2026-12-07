//! The composition root of the `opencdr` command: `host` is the one place that reads the environment (`NO_COLOR`,
//! `CLICOLOR`, `CLICOLOR_FORCE`, `TERM`), the arguments, and each standard stream's terminal flag and width. `main` hands
//! them to the library, which takes them as values and does its own writing (`render::Sink`).

#![forbid(unsafe_code)]
#![deny(clippy::disallowed_methods, clippy::disallowed_macros)]

use std::ffi::OsString;
use std::io::{self, IsTerminal, Stderr, Stdin, Stdout};
use std::process::ExitCode;

use opencdr_cli::{Env, Streams, Terminal, run};

/// What the process gives the command: the environment, the arguments, the three standard streams, and which of them are
/// terminals and how wide they are.
struct Host {
    env: Env,
    args: Vec<OsString>,
    terminal: Terminal,
    stdin: Stdin,
    stdout: Stdout,
    stderr: Stderr,
}

fn main() -> ExitCode {
    let host = host();
    let (mut stdin, mut stdout, mut stderr) =
        (host.stdin.lock(), host.stdout.lock(), host.stderr.lock());
    let mut streams = Streams {
        stdin: &mut stdin,
        stdout: &mut stdout,
        stderr: &mut stderr,
        terminal: host.terminal,
    };
    ExitCode::from(run(&host.env, &host.args, &mut streams))
}

/// Reads the process once. On Windows, a console that refuses virtual-terminal processing counts as no terminal, so its
/// text stays plain.
#[expect(
    clippy::disallowed_methods,
    reason = "the composition root: the one place that reads the environment, the arguments and the standard streams"
)]
fn host() -> Host {
    let env = Env {
        no_color: std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()),
        term_dumb: std::env::var_os("TERM").is_some_and(|value| value == "dumb"),
        clicolor_force: std::env::var_os("CLICOLOR_FORCE")
            .is_some_and(|value| !value.is_empty() && value != "0"),
        clicolor_off: std::env::var_os("CLICOLOR").is_some_and(|value| value == "0"),
    };
    let args = std::env::args_os().skip(1).collect();
    let (stdin, stdout, stderr) = (io::stdin(), io::stdout(), io::stderr());
    let (out_tty, err_tty) = (stdout.is_terminal(), stderr.is_terminal());
    let vt = console_accepts_vt(out_tty || err_tty);
    let (out_tty, err_tty) = (out_tty && vt, err_tty && vt);
    let terminal = Terminal {
        stdin: stdin.is_terminal(),
        stdout: out_tty,
        stderr: err_tty,
        stdout_width: columns(&stdout, out_tty),
        stderr_width: columns(&stderr, err_tty),
    };
    Host {
        env,
        args,
        terminal,
        stdin,
        stdout,
        stderr,
    }
}

/// Whether the console accepts virtual-terminal processing, which Windows needs for escape sequences. The call covers
/// standard output and standard error together, so one refusal makes both streams plain (conservative: never an escape
/// into a console that does not read them).
#[cfg(windows)]
fn console_accepts_vt(a_stream_is_a_terminal: bool) -> bool {
    !a_stream_is_a_terminal || anstyle_query::windows::enable_virtual_terminal_processing().is_ok()
}

/// Virtual-terminal processing is not needed off Windows: a terminal reads the escape sequences as they are.
#[cfg(not(windows))]
const fn console_accepts_vt(_a_stream_is_a_terminal: bool) -> bool {
    true
}

/// The columns of a standard stream that is a terminal and reports some: a width of zero is no width. The rows are not
/// read: a terminal with columns and no rows still wraps.
#[cfg(unix)]
fn columns(stream: impl std::os::fd::AsFd, is_terminal: bool) -> Option<u16> {
    if !is_terminal {
        return None;
    }
    rustix::termios::tcgetwinsize(stream)
        .ok()
        .map(|size| size.ws_col)
        .filter(|columns| *columns > 0)
}

/// The columns of a console stream that is a terminal and reports some.
#[cfg(windows)]
#[expect(
    clippy::disallowed_methods,
    reason = "a console's width is read once per stream, here, for the terminal the process has"
)]
fn columns(stream: impl std::os::windows::io::AsHandle, is_terminal: bool) -> Option<u16> {
    if !is_terminal {
        return None;
    }
    terminal_size::terminal_size_of(stream)
        .map(|(width, _)| width.0)
        .filter(|columns| *columns > 0)
}
