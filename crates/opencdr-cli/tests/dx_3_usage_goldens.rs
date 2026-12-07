//! DX-3 (output reads well, in colour or not) and HOST-3 (a pipe is coloured only when forced, and an image never reaches a terminal)
//! through the real `run`: the usage errors that the golden files pin, in the three ways of design §8, and a forced colour
//! on a terminal that still refuses the image with exit 2.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams"
)]

mod common;

use common::golden::{strip_sgr, three_ways};
use common::{PLAIN, drive, grey_png};
use opencdr_cli::Terminal;

type TestResult = Result<(), String>;

/// Both standard streams are terminals, 80 columns wide: standard output is the one the image would go to.
const BOTH: Terminal = Terminal {
    stdin: false,
    stdout: true,
    stderr: true,
    stdout_width: Some(80),
    stderr_width: Some(80),
};

/// An option the command does not take, one letter from a policy flag: the help that lists the options follows.
#[test]
fn dx_3_an_unknown_option_matches_its_golden_text_in_three_ways() -> TestResult {
    three_ways("dx_3_unknown_option", &["disarm", "--kidn", "image"], b"")
}

/// A command that is not one: the nearest command is suggested, and the valid commands are listed.
#[test]
fn dx_3_an_unknown_command_matches_its_golden_text_in_three_ways() -> TestResult {
    three_ways("dx_3_unknown_command", &["disrm"], b"")
}

/// A `--color` value that is not one of the three: the usage error names them, and reads no input.
#[test]
fn dx_3_a_bad_colour_value_matches_its_golden_text_in_three_ways() -> TestResult {
    three_ways(
        "dx_3_bad_colour",
        &["disarm", "--color", "sometimes", "--kind", "image"],
        b"",
    )
}

/// HOST-3: `--color always` forces colour on a terminal, and the refusal of image bytes to a terminal is still exit 2
/// with nothing on standard output. The refusal is printed in colour, because standard error is a terminal too.
#[test]
fn host_3_forced_colour_on_a_terminal_stdout_still_refuses_with_status_2() -> TestResult {
    let args = [
        "disarm",
        "--kind",
        "image",
        "--output-format",
        "png",
        "--color",
        "always",
    ];
    let outcome = drive(&args, &grey_png(8, 8), PLAIN, BOTH);
    if outcome.status != 2 || !outcome.stdout.is_empty() {
        return Err(format!(
            "status {} with {} bytes on standard output",
            outcome.status,
            outcome.stdout.len()
        ));
    }
    if !outcome.stderr.contains('\u{1b}') {
        return Err(format!(
            "the forced colour was not applied: {:?}",
            outcome.stderr
        ));
    }
    if !strip_sgr(&outcome.stderr)
        .starts_with("error[usage]: refusing to write image bytes to a terminal\n")
    {
        return Err(format!("the refusal is not named: {}", outcome.stderr));
    }
    Ok(())
}
