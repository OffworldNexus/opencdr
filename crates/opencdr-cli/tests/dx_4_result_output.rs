//! DX-4 (quiet, default, verbose) on a disarmed run through the real `run`: the result line names what was written and
//! where, the notes of what changed follow it, `-v` adds the encoder and the limits the run used, and `-q` prints nothing
//! on success while standard output carries only the bytes. The three ways of design §8 pin the text of each level.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and names files in its own temporary directory"
)]

mod common;

use std::path::Path;

use common::golden::three_ways;
use common::{PIPES, PLAIN, drive, grey_png};
use opencdr_cli::Terminal;

type TestResult = Result<(), String>;

/// A standard error that is a terminal, 80 columns wide; standard output is a pipe.
const TERMINAL: Terminal = Terminal {
    stdin: false,
    stdout: false,
    stderr: true,
    stdout_width: None,
    stderr_width: Some(80),
};

/// A 16 by 12 image fitted into an 8 by 8 box: the run changes its size and, with no `--output-format`, takes the
/// default output, so the default prints two notes.
const BASE: [&str; 7] = [
    "disarm",
    "--kind",
    "image",
    "--max-dimensions",
    "8x8",
    "--oversize",
    "fit",
];

/// `BASE` followed by `extra`.
fn with<'a>(extra: &[&'a str]) -> Vec<&'a str> {
    BASE.iter().copied().chain(extra.iter().copied()).collect()
}

/// A file in the test's own temporary directory, as the text a flag names.
fn target(name: &str) -> String {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// The default level in three ways: the result line, then the notes of what changed, with no encoder.
#[test]
fn dx_4_the_default_result_and_notes_match_their_golden_text_in_three_ways() -> TestResult {
    let out = target("dx_4_default.png");
    let args = with(&["--force", "-o", out.as_str()]);
    three_ways("dx_4_default", &args, &grey_png(16, 12))
}

/// `-v` in three ways: the same lines, then the encoder, then the limits of the matched alternative.
#[test]
fn dx_4_verbose_adds_the_encoder_and_the_limits_in_three_ways() -> TestResult {
    let out = target("dx_4_verbose.png");
    let args = with(&["--force", "-o", out.as_str(), "-v"]);
    three_ways("dx_4_verbose", &args, &grey_png(16, 12))
}

/// `-q` prints nothing on standard error on a success, on a pipe and on a terminal, and standard output carries the
/// same bytes the default run writes.
#[test]
fn dx_4_quiet_prints_nothing_on_success_and_standard_output_carries_only_the_bytes() -> TestResult {
    let input = grey_png(16, 12);
    let quiet = drive(&with(&["-q"]), &input, PLAIN, PIPES);
    let quiet_terminal = drive(&with(&["-q"]), &input, PLAIN, TERMINAL);
    let normal = drive(&with(&[]), &input, PLAIN, PIPES);
    if quiet.status != 0 || !quiet.stderr.is_empty() || !quiet_terminal.stderr.is_empty() {
        return Err(format!("-q said: {:?}", quiet.stderr));
    }
    if !quiet.stdout.starts_with(b"\x89PNG\r\n\x1a\n") || quiet.stdout != normal.stdout {
        return Err("standard output is not the bytes of the run".to_owned());
    }
    if !normal.stderr.starts_with("ok[disarmed]: wrote 8x6 png, ")
        || !normal.stderr.contains(", to standard output\n")
    {
        return Err(format!("the default result line: {}", normal.stderr));
    }
    Ok(())
}

/// `-q` never shortens an error: a refusal prints its what, why and change whole, at exit 3.
#[test]
fn dx_4_quiet_still_prints_every_error_in_full() -> TestResult {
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
        "-q",
    ];
    let outcome = drive(&refusal, &grey_png(16, 16), PLAIN, PIPES);
    if outcome.status != 3 {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    for part in [
        "error[dimensions-exceeded]: ",
        "\n  why: max_dimensions is 8x8",
        "\n  change: --oversize fit",
    ] {
        if !outcome.stderr.contains(part) {
            return Err(format!("-q dropped `{part}`: {}", outcome.stderr));
        }
    }
    Ok(())
}

/// The result line names the place the bytes went, never the path: `the output file` for `-o FILE`, and standard output
/// for `-o -`.
#[test]
fn dx_4_the_result_line_names_the_destination_and_never_the_path() -> TestResult {
    let input = grey_png(16, 12);
    let out = target("dx_4_marker_destination.png");
    let to_file = drive(
        &with(&["--force", "-o", out.as_str()]),
        &input,
        PLAIN,
        PIPES,
    );
    if to_file.status != 0 || !to_file.stderr.contains(", to the output file\n") {
        return Err(format!("to a file: {}", to_file.stderr));
    }
    if to_file.stderr.contains("dx_4_marker_destination") {
        return Err(format!(
            "the path reached standard error: {}",
            to_file.stderr
        ));
    }
    let to_dash = drive(&with(&["-o", "-"]), &input, PLAIN, PIPES);
    if to_dash.status != 0 || !to_dash.stderr.contains(", to standard output\n") {
        return Err(format!("-o -: {}", to_dash.stderr));
    }
    Ok(())
}
