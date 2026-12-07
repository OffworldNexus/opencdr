//! DX-3 (a narrow terminal wraps the message to its width) through the real `run`: the width the terminal reports reaches
//! the wrapping of every message, the top-level one and the rows nested under it, in colour and in plain text alike.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams"
)]

mod common;

use common::golden::strip_sgr;
use common::{PLAIN, drive, grey_png};
use opencdr_cli::{Env, Terminal};

type TestResult = Result<(), String>;

/// A 30-column standard error, as a terminal with 30 columns and no rows reports it (`stty cols 30`).
const NARROW: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: true,
    stdout_width: None,
    stderr_width: Some(30),
};

const NO_COLOUR: Env = Env {
    no_color: true,
    term_dumb: false,
    clicolor_force: false,
    clicolor_off: false,
};

/// The top-level message of `budget` is wrapped to 30 columns, and the same text without colour wraps the same way.
#[test]
fn dx_3_a_narrow_terminal_wraps_a_usage_message_in_colour_and_plain() -> TestResult {
    check_wrapped(&["budget", "image", "banana"], b"", "a usage message")
}

/// The rows nested under a refusal (one line per alternative, each with its change) are wrapped too, at their own width.
#[test]
fn dx_3_a_narrow_terminal_wraps_the_nested_rows_of_a_refusal() -> TestResult {
    let refusal = [
        "disarm",
        "--kind",
        "image",
        "--output-format",
        "png",
        "--max-dimensions",
        "8x8",
        "--oversize",
        "reject",
        "--or",
        "--kind",
        "image",
        "--output-format",
        "png",
        "--max-dimensions",
        "4x4",
        "--oversize",
        "reject",
    ];
    check_wrapped(&refusal, &grey_png(16, 16), "a nested refusal")
}

/// Runs `args` on the narrow terminal and in colour, then without colour, and checks: the message wraps (more than one
/// line), no line is wider than the terminal, and the styled text without its colour is the plain text.
fn check_wrapped(args: &[&str], input: &[u8], what: &str) -> TestResult {
    let styled = drive(args, input, PLAIN, NARROW);
    let plain = drive(args, input, NO_COLOUR, NARROW);
    if styled.status != plain.status || styled.status == 0 {
        return Err(format!(
            "{what}: status {} against {}",
            styled.status, plain.status
        ));
    }
    if !styled.stderr.contains('\u{1b}') {
        return Err(format!(
            "{what}: the narrow terminal's text carries no colour"
        ));
    }
    if strip_sgr(&styled.stderr) != plain.stderr {
        return Err(format!(
            "{what}: the styled text without colour wraps differently: {:?} against {:?}",
            strip_sgr(&styled.stderr),
            plain.stderr
        ));
    }
    if plain.stderr.lines().count() < 2 {
        return Err(format!(
            "{what}: did not wrap at 30 columns: {:?}",
            plain.stderr
        ));
    }
    if let Some(line) = plain.stderr.lines().find(|line| line.chars().count() > 30) {
        return Err(format!(
            "{what}: a line is {} columns, wider than the terminal: {line:?}",
            line.chars().count()
        ));
    }
    Ok(())
}
