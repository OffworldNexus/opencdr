//! DX-4 (quiet, default, verbose) through the real `run`: `-q` prints nothing on success and every error in full, the
//! default adds the notes of what changed, and `-v` adds the encoder that wrote the output.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams"
)]

mod common;

use common::{PIPES, PLAIN, drive, grey_png};

type TestResult = Result<(), String>;

/// A 16 by 12 image fitted into an 8 by 8 box: the run changes its size, so the default prints a note.
const FIT: [&str; 9] = [
    "disarm",
    "--kind",
    "image",
    "--output-format",
    "png",
    "--max-dimensions",
    "8x8",
    "--oversize",
    "fit",
];

/// `-q` prints no note and no other text on a success, and the output is written as it is at every level.
#[test]
fn dx_4_quiet_prints_nothing_on_success_and_writes_the_same_bytes() -> TestResult {
    let input = grey_png(16, 12);
    let quiet = drive(&[&FIT[..], &["-q"][..]].concat(), &input, PLAIN, PIPES);
    let normal = drive(&FIT, &input, PLAIN, PIPES);
    if quiet.status != 0 || !quiet.stderr.is_empty() {
        return Err(format!("-q said: {}", quiet.stderr));
    }
    if quiet.stdout != normal.stdout {
        return Err("the level changed the bytes".to_owned());
    }
    Ok(())
}

/// The default prints the notes of what changed, and not the encoder, which only `-v` shows.
#[test]
fn dx_4_the_default_prints_what_changed_and_no_encoder() -> TestResult {
    let outcome = drive(&FIT, &grey_png(16, 12), PLAIN, PIPES);
    if outcome.status != 0 {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    if !outcome
        .stderr
        .contains("note[fitted]: a page was fitted to its box; written at 8x6")
    {
        return Err(format!(
            "the default omitted the fitted note: {}",
            outcome.stderr
        ));
    }
    if outcome.stderr.contains("note[encoder]") {
        return Err(format!(
            "the default printed the encoder: {}",
            outcome.stderr
        ));
    }
    Ok(())
}

/// `-v` adds the encoder to the notes, after what changed.
#[test]
fn dx_4_verbose_adds_the_encoder_to_the_notes() -> TestResult {
    let outcome = drive(
        &[&FIT[..], &["-v"][..]].concat(),
        &grey_png(16, 12),
        PLAIN,
        PIPES,
    );
    if outcome.status != 0 || !outcome.stderr.contains("note[encoder]: png-inhouse") {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    if !outcome.stderr.contains("note[fitted]") {
        return Err(format!("-v dropped the fitted note: {}", outcome.stderr));
    }
    Ok(())
}

/// `-q` never shortens an error: its what, why and change are printed whole.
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
