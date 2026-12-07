//! DX-2 (a rejection names what, why and the change, and repeats no input) through the real `run`, for the rejections
//! the golden files pin besides `dimensions-exceeded`: an unsupported format, an output the build does not offer, and a
//! list whose every alternative refuses. Each is in the three ways of design §8, and its plain text is the library's own
//! `render()` line for line (design R6).

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and renders the library's own rejection"
)]

mod common;

use common::golden::three_ways;
use common::{PIPES, PLAIN, drive, grey_png};
use opencdr::{Alternatives, Engine, Policy};

type TestResult = Result<(), String>;

/// A HEIC file's head: recognised by its `ftyp` box, refused by name (no decoder in this build).
const HEIC: &[u8] = b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00mif1heic";

/// The text the library renders for a list of alternatives that refuses `input`, with the newline the CLI ends a line with.
fn rendered(policies: Vec<Policy>, input: &[u8]) -> Result<String, String> {
    let alternatives = Alternatives::new(policies).map_err(|error| error.to_string())?;
    let engine = Engine::new().map_err(|_| "the engine cannot start".to_owned())?;
    match engine.disarm(input, &alternatives) {
        Err(rejected) => Ok(format!("{}\n", rejected.render())),
        Ok(_) => Err("the library accepted the refused input".to_owned()),
    }
}

/// Checks one refusal: status 3, nothing on standard output, and standard error equal to the library's rendering.
fn refused_as_rendered(
    args: &[&str],
    input: &[u8],
    policies: Vec<Policy>,
    status: u8,
) -> TestResult {
    let outcome = drive(args, input, PLAIN, PIPES);
    if outcome.status != status || !outcome.stdout.is_empty() {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    let expected = rendered(policies, input)?;
    if outcome.stderr != expected {
        return Err(format!(
            "the CLI printed {:?}, the library renders {expected:?}",
            outcome.stderr
        ));
    }
    Ok(())
}

/// A recognised format with no decoder: `unsupported-format` names the format and the sender's change.
#[test]
fn dx_2_an_unsupported_format_matches_its_golden_text_in_three_ways() -> TestResult {
    let args = ["disarm", "--kind", "image", "--output-format", "png"];
    three_ways("dx_2_unsupported_format", &args, HEIC)?;
    let policy = Policy::from_pairs([("kind", "image"), ("output_format", "png")])
        .map_err(|error| error.to_string())?;
    refused_as_rendered(&args, HEIC, vec![policy], 3)
}

/// An output this build does not offer: `output-not-available`, with the change that names the one it offers.
#[test]
fn dx_2_an_output_not_available_matches_its_golden_text_in_three_ways() -> TestResult {
    let args = ["disarm", "--kind", "image", "--output-format", "webp"];
    let input = grey_png(8, 8);
    three_ways("dx_2_output_not_available", &args, &input)?;
    let policy = Policy::from_pairs([("kind", "image"), ("output_format", "webp")])
        .map_err(|error| error.to_string())?;
    refused_as_rendered(&args, &input, vec![policy], 3)
}

/// Two alternatives that both refuse: `no-alternative-accepted` lists each reason with its own change.
#[test]
fn dx_2_no_alternative_accepted_matches_its_golden_text_in_three_ways() -> TestResult {
    // pinned as recommended; pending #308
    let args = [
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
    let input = grey_png(16, 16);
    three_ways("dx_2_no_alternative_accepted", &args, &input)?;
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
    refused_as_rendered(&args, &input, vec![first, second], 3)
}
