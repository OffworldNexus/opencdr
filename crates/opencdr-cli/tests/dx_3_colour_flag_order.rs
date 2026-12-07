//! DX-3 (colour follows `--color` wherever it is typed) through the real `run`: a refused word anywhere on the line does not
//! hide the `--color` after it, and an error on a terminal is styled or plain as that flag and the environment decide.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams"
)]

mod common;

use common::drive;
use opencdr_cli::{Env, Terminal};

type TestResult = Result<(), String>;

const TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: true,
    stdout_width: None,
    stderr_width: Some(80),
};

const PLAIN: Env = Env {
    no_color: false,
    term_dumb: false,
    clicolor_force: false,
    clicolor_off: false,
};

const NO_COLOUR: Env = Env {
    no_color: true,
    term_dumb: false,
    clicolor_force: false,
    clicolor_off: false,
};

/// SEC-1: `--color never` after a refused word on a terminal prints no escape byte.
#[test]
fn dx_3_a_colour_flag_after_a_refused_word_is_still_read_on_a_terminal() -> TestResult {
    let plain = drive(
        &["disarm", "--bogus", "--color", "never"],
        b"",
        PLAIN,
        TERMINAL,
    );
    if plain.status != 2 || plain.stderr.contains('\u{1b}') {
        return Err(format!("--color never after --bogus: {:?}", plain.stderr));
    }
    let styled = drive(
        &["disarm", "--bogus", "--color", "always"],
        b"",
        PLAIN,
        TERMINAL,
    );
    if !styled.stderr.contains('\u{1b}') {
        return Err(format!("--color always after --bogus: {:?}", styled.stderr));
    }
    Ok(())
}

/// SEC-1: `--color always` after a refused word still colours a terminal under `NO_COLOR`, and the same line without
/// the flag stays plain.
#[test]
fn dx_3_a_colour_always_after_a_refused_word_overrides_no_color() -> TestResult {
    let forced = drive(&["--bogus", "--color", "always"], b"", NO_COLOUR, TERMINAL);
    if !forced.stderr.contains('\u{1b}') {
        return Err(format!(
            "--color always under NO_COLOR: {:?}",
            forced.stderr
        ));
    }
    let auto = drive(&["disarm", "--bogus"], b"", NO_COLOUR, TERMINAL);
    if auto.stderr.contains('\u{1b}') {
        return Err(format!("NO_COLOR left colour in: {:?}", auto.stderr));
    }
    Ok(())
}
