//! DX-3 (wrapping): a message longer than the terminal wraps to its width, and the styled text wraps exactly where its plain
//! text does, so removing the colour changes no line. A pipe is never wrapped (HOST-3).

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams"
)]

mod common;

use common::golden::strip_sgr;
use common::{PIPES, PLAIN, drive};
use opencdr_cli::{Env, Terminal};

type TestResult = Result<(), String>;

const TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: true,
    stdout_width: None,
    stderr_width: Some(80),
};

const NO_COLOUR: Env = Env {
    no_color: true,
    term_dumb: false,
    clicolor_force: false,
    clicolor_off: false,
};

/// A 40-character value echoed in a policy usage error, a one-line message of about 128 columns: it wraps at 80 on a
/// terminal, as one message, and never on a pipe.
#[test]
fn dx_3_a_long_line_wraps_to_the_terminal_width_the_same_in_colour_and_plain() -> TestResult {
    let value = "A".repeat(40);
    let args = ["disarm", "--kind", value.as_str()];
    let styled = drive(&args, b"", PLAIN, TERMINAL);
    let plain = drive(&args, b"", NO_COLOUR, TERMINAL);
    let piped = drive(&args, b"", PLAIN, PIPES);
    if styled.status != 2 || plain.status != 2 || piped.status != 2 {
        return Err(format!("status {}: {}", styled.status, styled.stderr));
    }
    if !styled.stderr.contains('\u{1b}') {
        return Err("the terminal's error carries no colour".to_owned());
    }
    if strip_sgr(&styled.stderr) != plain.stderr {
        return Err(format!(
            "the styled text without colour wraps differently: {:?} against {:?}",
            strip_sgr(&styled.stderr),
            plain.stderr
        ));
    }
    let wrapped: Vec<&str> = plain.stderr.lines().collect();
    if wrapped.len() < 2 {
        return Err(format!(
            "the terminal did not wrap the line: {}",
            plain.stderr
        ));
    }
    if let Some(line) = wrapped.iter().find(|line| line.chars().count() > 80) {
        return Err(format!(
            "a wrapped line is {} columns: {line}",
            line.chars().count()
        ));
    }
    let unwrapped: Vec<&str> = piped.stderr.lines().collect();
    if unwrapped.len() != 1
        || unwrapped
            .first()
            .is_none_or(|head| head.chars().count() <= 80)
    {
        return Err(format!("a pipe wrapped or lost a line: {:?}", piped.stderr));
    }
    Ok(())
}
