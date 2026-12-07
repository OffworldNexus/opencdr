//! DX-2 (a rejection names what, why and the change, and repeats no input) through the real `run`. The plain text of a
//! rejection is the library's `render()` line for line (design R6), and its golden file pins the three ways of design §8.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and may write to a child process"
)]

mod common;

use common::golden::three_ways;
use common::{PIPES, PLAIN, drive, grey_png};
use opencdr::{Alternatives, Engine, Policy};

type TestResult = Result<(), String>;

/// The arguments of the dimension refusal the goldens pin: a 16 by 16 image into an 8 by 8 limit, rejected.
const REFUSAL: [&str; 9] = [
    "disarm",
    "--kind",
    "image",
    "--output-format",
    "png",
    "--max-dimensions",
    "8x8",
    "--oversize",
    "reject",
];

/// The plain text of a rejection on a pipe is the library's own `render()`, plus the newline the line ends with.
#[test]
fn dx_2_a_rejection_on_a_pipe_is_the_library_render_line_for_line() -> TestResult {
    let input = grey_png(16, 16);
    let outcome = drive(&REFUSAL, &input, PLAIN, PIPES);
    if outcome.status != 3 || !outcome.stdout.is_empty() {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    let policy = Policy::from_pairs([
        ("kind", "image"),
        ("output_format", "png"),
        ("max_dimensions", "8x8"),
        ("oversize", "reject"),
    ])
    .map_err(|error| error.to_string())?;
    let alternatives = Alternatives::new(vec![policy]).map_err(|error| error.to_string())?;
    let engine = Engine::new().map_err(|_| "the engine cannot start".to_owned())?;
    let rejected = match engine.disarm(&input, &alternatives) {
        Err(rejected) => rejected,
        Ok(_) => return Err("the library accepted the refused input".to_owned()),
    };
    let expected = format!("{}\n", rejected.render());
    if outcome.stderr != expected {
        return Err(format!(
            "the CLI printed {:?}, the library renders {expected:?}",
            outcome.stderr
        ));
    }
    Ok(())
}

/// Two alternatives that both refuse: `no-alternative-accepted` lists each reason with its own change, and the plain text
/// is the library's `render()` line for line.
#[test]
fn dx_2_no_alternative_accepted_lists_every_reason_as_the_library_renders_it() -> TestResult {
    let input = grey_png(16, 16);
    let outcome = drive(
        &[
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
        ],
        &input,
        PLAIN,
        PIPES,
    );
    if outcome.status != 3
        || !outcome
            .stderr
            .starts_with("error[no-alternative-accepted]:")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    let first = Policy::from_pairs([
        ("kind", "image"),
        ("output_format", "png"),
        ("max_dimensions", "8x8"),
        ("oversize", "reject"),
    ])
    .map_err(|error| error.to_string())?;
    let second = Policy::from_pairs([
        ("kind", "image"),
        ("output_format", "png"),
        ("max_dimensions", "4x4"),
        ("oversize", "reject"),
    ])
    .map_err(|error| error.to_string())?;
    let alternatives = Alternatives::new(vec![first, second]).map_err(|error| error.to_string())?;
    let engine = Engine::new().map_err(|_| "the engine cannot start".to_owned())?;
    let rejected = match engine.disarm(&input, &alternatives) {
        Err(rejected) => rejected,
        Ok(_) => return Err("the library accepted the refused input".to_owned()),
    };
    let expected = format!("{}\n", rejected.render());
    if outcome.stderr != expected {
        return Err(format!(
            "the CLI printed {:?}, the library renders {expected:?}",
            outcome.stderr
        ));
    }
    Ok(())
}

/// The rejection in the three ways: pipes and an 80-column terminal match their golden files, and no colour reaches a pipe under `auto`.
#[test]
fn dx_2_a_rejection_matches_its_golden_text_in_three_ways() -> TestResult {
    three_ways("dx_2_rejection", &REFUSAL, &grey_png(16, 16))
}
