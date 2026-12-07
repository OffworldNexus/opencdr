//! DX-4 (colour is for people, never for pipes unless forced) through the real `run`: the colour rules per stream, the
//! flag's values, `--color always` forcing colour into a pipe or a file and beating `NO_COLOR`, the golden usage error in
//! three ways and in a forced pipe, and a hostile policy file that cannot move the cursor or rewrite a line.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and writes its own policy file"
)]

mod common;

use std::path::Path;

use common::golden::{matches, strip_sgr, three_ways};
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

/// The usage error in three ways: pipes and an 80-column terminal match their golden files, and no colour reaches a pipe under `auto`.
#[test]
fn dx_4_a_usage_error_matches_its_golden_text_in_three_ways() -> TestResult {
    three_ways("dx_3_usage_error", &USAGE, b"")
}

/// DX-4: `--color always` colours a pipe or a file: the text is the plain text with its codes added, and it matches its
/// golden file. A pipe is never wrapped, whatever the colour: its lines are the plain pipe's, not the terminal's.
#[test]
fn dx_4_a_forced_colour_pipe_matches_its_golden_and_is_the_plain_text_with_codes() -> TestResult {
    let mut forced_args = USAGE.to_vec();
    forced_args.extend(["--color", "always"]);
    let forced = drive(&forced_args, b"", PLAIN, PIPES);
    let plain = drive(&USAGE, b"", PLAIN, PIPES);
    if forced.status != 2 || forced.status != plain.status || !forced.stdout.is_empty() {
        return Err(format!("status {}: {}", forced.status, forced.stderr));
    }
    if !forced.stderr.contains('\u{1b}') {
        return Err(format!(
            "--color always left a pipe plain: {}",
            forced.stderr
        ));
    }
    if strip_sgr(&forced.stderr) != plain.stderr {
        return Err("the forced text without its codes is not the plain text".to_owned());
    }
    let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join("dx_4_forced_pipe.stderr.ansi");
    matches(&golden, &forced.stderr)
}

/// DX-4: an explicit `--color always` beats `NO_COLOR` and `TERM=dumb`, on a pipe and on a terminal; `--color never`
/// beats `CLICOLOR_FORCE`; under `auto`, `CLICOLOR_FORCE` forces a terminal but never a pipe.
#[test]
fn dx_4_an_explicit_colour_flag_beats_the_environment_and_clicolor_force_is_terminal_only()
-> TestResult {
    let no_color = Env {
        no_color: true,
        term_dumb: true,
        ..Env::default()
    };
    let force = Env {
        clicolor_force: true,
        ..Env::default()
    };
    let rows: [(Env, Terminal, &str, bool); 6] = [
        (no_color, PIPES, "always", true),
        (no_color, TERMINAL, "always", true),
        (force, TERMINAL, "never", false),
        (force, PIPES, "never", false),
        (force, TERMINAL, "auto", true),
        (force, PIPES, "auto", false),
    ];
    for (env, terminal, choice, coloured) in rows {
        let mut args = USAGE.to_vec();
        args.extend(["--color", choice]);
        let outcome = drive(&args, b"", env, terminal);
        if outcome.stderr.contains('\u{1b}') != coloured {
            return Err(format!(
                "--color {choice} gave colour {}, expected {coloured}: {:?}",
                !coloured, outcome.stderr
            ));
        }
    }
    Ok(())
}

/// DX-4, for standard output: `--color always` colours the budget and the help in a pipe, `NO_COLOR` or not, and the text
/// without its codes is the plain text. The image bytes are never styled: they are not text.
#[test]
fn dx_4_a_forced_colour_pipe_colours_the_budget_and_the_help_but_never_the_image() -> TestResult {
    let no_color = Env {
        no_color: true,
        ..Env::default()
    };
    for command in [
        &["budget", "image", "4000x3000"][..],
        &["help", "disarm"][..],
    ] {
        let mut forced_args = vec!["--color", "always"];
        forced_args.extend_from_slice(command);
        let plain = drive(command, b"", PLAIN, PIPES);
        for env in [PLAIN, no_color] {
            let forced = drive(&forced_args, b"", env, PIPES);
            let (forced_text, plain_text) = (
                String::from_utf8_lossy(&forced.stdout).into_owned(),
                String::from_utf8_lossy(&plain.stdout).into_owned(),
            );
            if !forced_text.contains('\u{1b}') || strip_sgr(&forced_text) != plain_text {
                return Err(format!("{forced_args:?} gave {forced_text:?}"));
            }
        }
    }
    let image = drive(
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
        PIPES,
    );
    let unforced = drive(
        &["disarm", "--kind", "image", "--output-format", "png"],
        &grey_png(8, 8),
        PLAIN,
        PIPES,
    );
    if image.status != 0 || !image.stdout.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(format!("status {}: {}", image.status, image.stderr));
    }
    if image.stdout != unforced.stdout {
        return Err("--color always changed the image bytes".to_owned());
    }
    if !image.stderr.contains('\u{1b}') {
        return Err(format!("the result line is plain: {}", image.stderr));
    }
    Ok(())
}

/// DX-4: no pipe and no colour variable writes an escape byte under the default `auto`, and `CLICOLOR_FORCE` does not
/// reach a pipe.
#[test]
fn dx_4_a_pipe_or_a_colour_off_switch_writes_no_escape_byte() -> TestResult {
    let no_colour_variables = [
        (
            Env {
                clicolor_force: true,
                ..Env::default()
            },
            PIPES,
            &[][..],
        ),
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

/// DX-4: each stream decides its colour alone. A terminal standard error is coloured while a piped standard output is
/// not, and a terminal standard output that is refused never receives the image, coloured or not.
#[test]
fn dx_4_each_stream_decides_its_colour_on_its_own() -> TestResult {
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

/// DX-4: `--color always` on a terminal colours the text; `--color never` on one does not.
#[test]
fn dx_4_the_colour_flag_forces_colour_on_a_terminal_and_removes_it_on_request() -> TestResult {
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

/// DX-4: an invalid `--color` value is a usage error that names the three values, and reads no input.
#[test]
fn dx_4_an_unknown_colour_value_names_the_three_values_and_reads_no_input() -> TestResult {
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

/// DX-4: nothing from a policy file can move the cursor, set a title or link, or rewrite a line. A value with a bidi
/// override, an OSC 8 hyperlink and a C1 control is refused as a usage error, and none of those bytes reach standard error.
#[test]
fn dx_4_a_hostile_policy_file_value_never_reaches_standard_error_raw() -> TestResult {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dx_4_hostile_policy.toml");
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

/// DX-4, for standard output: the budget and the help write no escape byte to a pipe under `auto`, nor without colour. A
/// standard output that is a terminal is coloured only while no colour variable says otherwise.
#[test]
fn dx_4_the_budget_and_the_help_write_no_escape_byte_to_a_pipe_or_without_colour() -> TestResult {
    let stdout_terminal = Terminal {
        stdout: true,
        stdout_width: Some(80),
        ..Terminal::default()
    };
    let rows: [(Env, Terminal, &[&str]); 4] = [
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
