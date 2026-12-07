//! DX-3 (output reads well, in colour or not) and HOST-3 (a pipe or a file is never coloured) through the real `run`:
//! the colour rules per stream, the flag's values, the golden usage error in three ways, and a hostile policy file that
//! cannot move the cursor or rewrite a line.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and writes its own policy file"
)]

mod common;

use std::path::Path;

use common::golden::{strip_sgr, three_ways};
use common::{PIPES, PLAIN, Probe, drive, drive_with, grey_png};
use opencdr_cli::{Env, Terminal};

type TestResult = Result<(), String>;

const TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: true,
    stdout_width: None,
    stderr_width: Some(80),
};

const STDOUT_TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: true,
    stderr: false,
    stdout_width: Some(80),
    stderr_width: None,
};

/// A usage error with its own valid choices: a value the policy does not take.
const USAGE: [&str; 3] = ["disarm", "--kind", "pictures"];

/// The usage error in three ways: pipes and an 80-column terminal match their golden files, and no colour reaches a pipe.
#[test]
fn dx_3_a_usage_error_matches_its_golden_text_in_three_ways() -> TestResult {
    three_ways("dx_3_usage_error", &USAGE, b"")
}

/// HOST-3: no pipe and no colour variable writes an escape byte. `--color always` does not colour a pipe either (Q1).
#[test]
fn host_3_a_pipe_or_a_colour_off_switch_writes_no_escape_byte() -> TestResult {
    let no_colour_variables = [
        (PLAIN, PIPES, &["--color", "always"][..]),
        (PLAIN, PIPES, &[][..]),
        (
            Env {
                no_color: true,
                ..Env::default()
            },
            TERMINAL,
            &[][..],
        ),
        (
            Env {
                term_dumb: true,
                ..Env::default()
            },
            TERMINAL,
            &[][..],
        ),
        (
            Env {
                clicolor_off: true,
                ..Env::default()
            },
            TERMINAL,
            &[][..],
        ),
        (PLAIN, TERMINAL, &["--color", "never"][..]),
    ];
    for (env, terminal, extra) in no_colour_variables {
        let mut args: Vec<&str> = USAGE.to_vec();
        args.extend_from_slice(extra);
        let outcome = drive(&args, b"", env, terminal);
        if outcome.stderr.contains('\u{1b}') || outcome.stdout.contains(&0x1b) {
            return Err(format!(
                "{args:?} wrote an escape byte: {:?}",
                outcome.stderr
            ));
        }
    }
    Ok(())
}

/// DX-3: each stream decides its colour alone. A terminal standard error is coloured while a piped standard output is
/// not, and a terminal standard output that is refused never receives the image, coloured or not.
#[test]
fn dx_3_each_stream_decides_its_colour_on_its_own() -> TestResult {
    let coloured = drive(&USAGE, b"", PLAIN, TERMINAL);
    if !coloured.stderr.contains('\u{1b}') || coloured.status != 2 {
        return Err(format!(
            "a terminal error is not coloured: {}",
            coloured.stderr
        ));
    }
    let piped_error = drive(&USAGE, b"", PLAIN, PIPES);
    if piped_error.stderr.contains('\u{1b}') {
        return Err("a piped error is coloured".to_owned());
    }
    let refused = drive(
        &[
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "--color",
            "always",
        ],
        &grey_png(8, 8),
        PLAIN,
        STDOUT_TERMINAL,
    );
    if refused.status != 2 || !refused.stdout.is_empty() {
        return Err(format!(
            "a terminal standard output was written: status {}",
            refused.status
        ));
    }
    if !refused
        .stderr
        .contains("refusing to write image bytes to a terminal")
    {
        return Err(format!("no refusal: {}", refused.stderr));
    }
    Ok(())
}

/// DX-3: `--color always` on a terminal colours the text; `--color never` on one does not.
#[test]
fn dx_3_the_colour_flag_forces_colour_on_a_terminal_and_removes_it_on_request() -> TestResult {
    let forced = drive(
        &["--color", "always", "disarm", "--kind", "pictures"],
        b"",
        PLAIN,
        TERMINAL,
    );
    if !forced.stderr.contains('\u{1b}') {
        return Err(format!(
            "--color always left the text plain: {}",
            forced.stderr
        ));
    }
    let removed = drive(
        &["disarm", "--kind", "pictures", "--color", "never"],
        b"",
        PLAIN,
        TERMINAL,
    );
    if removed.stderr.contains('\u{1b}') {
        return Err(format!("--color never left colour in: {}", removed.stderr));
    }
    Ok(())
}

/// DX-3: an invalid `--color` value is a usage error that names the three values, and reads no input.
#[test]
fn dx_3_an_unknown_colour_value_names_the_three_values_and_reads_no_input() -> TestResult {
    let mut probe = Probe::default();
    let outcome = drive_with(
        &["--color", "sometimes", "budget", "image", "4000x3000"],
        &mut probe,
        PLAIN,
        PIPES,
    );
    if outcome.status != 2 || !outcome.stderr.contains("valid: auto, always, never") {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    if !outcome.stdout.is_empty() {
        return Err("a bad colour value printed a budget".to_owned());
    }
    Ok(())
}

/// DX-3: nothing from a policy file can move the cursor, set a title or link, or rewrite a line. A value with a bidi
/// override, an OSC 8 hyperlink and a C1 control is refused as a usage error, and none of those bytes reach standard error.
#[test]
fn dx_3_a_hostile_policy_file_value_never_reaches_standard_error_raw() -> TestResult {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dx_3_hostile_policy.toml");
    let hostile = "kind = \"image\\u001b]8;;http://x\\u0007\u{202e}\\u009d\\u001b[2J\"\n";
    std::fs::write(&path, hostile).map_err(|error| format!("cannot write the policy: {error}"))?;
    let path_text = path.to_string_lossy().into_owned();
    for terminal in [PIPES, TERMINAL] {
        let outcome = drive(
            &["disarm", "--policy", &path_text],
            &grey_png(8, 8),
            PLAIN,
            terminal,
        );
        let said = &outcome.stderr;
        if outcome.status != 2 || !strip_sgr(said).starts_with("error[usage]:") {
            return Err(format!("status {}: {said}", outcome.status));
        }
        // Every escape the text carries is the palette's own CSI: an ESC is always followed by `[`.
        if said.matches('\u{1b}').count() != said.matches("\u{1b}[").count() {
            return Err(format!("a foreign escape reached standard error: {said:?}"));
        }
        let visible = strip_sgr(said);
        for raw in ['\u{7}', '\u{202e}', '\u{9d}'] {
            if visible.contains(raw) {
                return Err(format!("a raw {raw:?} reached standard error: {said:?}"));
            }
        }
    }
    Ok(())
}

/// DX-3, for standard output: the budget and the help write no escape byte to a pipe, with `--color always` or with no
/// colour asked for. A standard output that is a terminal is coloured only while no colour variable says otherwise.
#[test]
fn dx_3_the_budget_and_the_help_write_no_escape_byte_to_a_pipe_or_without_colour() -> TestResult {
    let stdout_terminal = Terminal {
        stdout: true,
        stdout_width: Some(80),
        ..Terminal::default()
    };
    let rows: [(Env, Terminal, &[&str]); 5] = [
        (PLAIN, PIPES, &["--color", "always"][..]),
        (PLAIN, PIPES, &[][..]),
        (
            Env {
                no_color: true,
                ..Env::default()
            },
            stdout_terminal,
            &[][..],
        ),
        (
            Env {
                term_dumb: true,
                ..Env::default()
            },
            stdout_terminal,
            &[][..],
        ),
        (PLAIN, stdout_terminal, &["--color", "never"][..]),
    ];
    for command in [
        &["budget", "image", "4000x3000"][..],
        &["help", "disarm"][..],
    ] {
        for (env, terminal, extra) in rows {
            let mut args: Vec<&str> = extra.to_vec();
            args.extend_from_slice(command);
            let outcome = drive(&args, b"", env, terminal);
            if outcome.stdout.contains(&0x1b) || outcome.stderr.contains('\u{1b}') {
                return Err(format!("{args:?} wrote an escape byte"));
            }
        }
    }
    Ok(())
}
