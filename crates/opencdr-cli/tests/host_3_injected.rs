//! HOST-3, IMG-15 and DX-1 through the command's own rules, over injected streams: every usage class exits `2` before any
//! input is read; a terminal is never written and a pipe is never coloured; a rejection exits `3` with its documented
//! lines and no byte of the input; the help lists every key with its default; notes follow the verbosity.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and may write to a child process"
)]

mod common;

use common::golden::strip_sgr;
use common::{MARKER, PIPES, PLAIN, Probe, drive, drive_with, grey_png, marked_png};
use opencdr::key;
use opencdr_cli::{Env, Terminal};

type TestResult = Result<(), String>;

const PNG_OUT: [&str; 4] = ["disarm", "--kind", "image", "--output-format"];

#[test]
fn host_3_every_usage_class_exits_2_naming_what_is_valid_and_reads_no_input() -> TestResult {
    // Each row: the arguments, and a text the message must say (the valid choices, the key, or the rule).
    let cases: [(&[&str], &str); 12] = [
        (&["disarm", "--frob", "x"], "valid options:"),
        (
            &["disarm", "--max-dimention", "8x8"],
            "did you mean --max-dimensions?",
        ),
        (
            &["disarm", "--kind", "pictures"],
            "valid: image, pages, animation",
        ),
        (
            &["disarm", "--output-format", "png"],
            "kind: required in every alternative",
        ),
        (
            &[
                "disarm", "--kind", "image", "--name", "a", "--or", "--kind", "pages", "--name",
                "a",
            ],
            "both named a",
        ),
        (
            &[
                "disarm",
                "--kind",
                "image",
                "--output-format",
                "png",
                "--quality",
                "85",
            ],
            "quality",
        ),
        (
            &["disarm", "--kind", "image", "--metadata", "keep"],
            "metadata_groups",
        ),
        (
            &[
                "disarm",
                "--policy",
                "policy.toml",
                "--or",
                "--kind",
                "image",
            ],
            "--or cannot be combined with --policy",
        ),
        (&["disarm", "--kind"], "--kind needs a value"),
        (&["disarm", "a.png", "b.png"], "one input at most"),
        (&["frobnicate"], "valid commands"),
        (
            &["budget", "image", "4000x3000", "--kind", "pages"],
            "budget image is for kind image",
        ),
    ];
    for (args, names) in cases {
        let mut probe = Probe::default();
        let outcome = drive_with(args, &mut probe, PLAIN, PIPES);
        if outcome.status != 2 {
            return Err(format!(
                "{args:?} exited {}: {}",
                outcome.status, outcome.stderr
            ));
        }
        if probe.reads != 0 {
            return Err(format!("{args:?} read its input ({} reads)", probe.reads));
        }
        if !outcome.stdout.is_empty() {
            return Err(format!("{args:?} wrote to standard output"));
        }
        if !outcome.stderr.starts_with("error[usage]:") || !outcome.stderr.contains(names) {
            return Err(format!(
                "{args:?} should say {names:?}, said: {}",
                outcome.stderr
            ));
        }
    }
    Ok(())
}

#[test]
fn host_3_a_terminal_stdout_is_refused_before_any_input_is_read() -> TestResult {
    let mut probe = Probe::default();
    let terminal = Terminal {
        stdout: true,
        ..Terminal::default()
    };
    let outcome = drive_with(
        &["disarm", "--kind", "image", "--output-format", "png"],
        &mut probe,
        PLAIN,
        terminal,
    );
    if outcome.status != 2 || probe.reads != 0 || !outcome.stdout.is_empty() {
        return Err(format!("status {} reads {}", outcome.status, probe.reads));
    }
    if !outcome
        .stderr
        .contains("refusing to write image bytes to a terminal")
        || !outcome.stderr.contains("-o FILE")
    {
        return Err(format!("said: {}", outcome.stderr));
    }
    Ok(())
}

#[test]
fn host_3_a_terminal_stdin_with_no_file_is_a_usage_error_before_any_read() -> TestResult {
    let mut probe = Probe::default();
    let terminal = Terminal {
        stdin: true,
        ..Terminal::default()
    };
    let outcome = drive_with(
        &[
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "-o",
            "out.png",
        ],
        &mut probe,
        PLAIN,
        terminal,
    );
    if outcome.status != 2 || probe.reads != 0 || !outcome.stderr.contains("no input") {
        return Err(format!("status {} said {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn host_3_a_truncated_png_is_exit_3_with_the_malformed_line_and_no_input_bytes() -> TestResult {
    let mut truncated = grey_png(16, 16);
    truncated.truncate(48);
    let outcome = drive(
        &[PNG_OUT[0], PNG_OUT[1], PNG_OUT[2], PNG_OUT[3], "png"],
        &truncated,
        PLAIN,
        PIPES,
    );
    if outcome.status != 3 || !outcome.stdout.is_empty() {
        return Err(format!(
            "status {} with {} bytes out",
            outcome.status,
            outcome.stdout.len()
        ));
    }
    if !outcome.stderr.starts_with("error[malformed-input]:") || !outcome.stderr.contains("change:")
    {
        return Err(format!("said: {}", outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_2_a_dimension_refusal_names_the_limit_the_change_and_repeats_no_input() -> TestResult {
    let input = marked_png(16, 16);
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
        ],
        &input,
        PLAIN,
        PIPES,
    );
    if outcome.status != 3 {
        return Err(format!("status {}", outcome.status));
    }
    if !outcome.stderr.contains("error[dimensions-exceeded]") {
        return Err(format!("said: {}", outcome.stderr));
    }
    if !outcome.stderr.contains("why: max_dimensions is 8x8") {
        return Err(format!("no why line with the limit: {}", outcome.stderr));
    }
    if !outcome.stderr.contains("change: --oversize fit") {
        return Err(format!("no change line: {}", outcome.stderr));
    }
    if outcome.stderr.contains(MARKER) || outcome.stderr.contains("PNG") {
        return Err("the rejection repeats input content".to_owned());
    }
    Ok(())
}

#[test]
fn dx_2_a_heic_is_exit_3_named_by_format_with_the_sender_change() -> TestResult {
    let heic = b"\x00\x00\x00\x18ftypheic\x00\x00\x00\x00mif1heic".to_vec();
    let outcome = drive(
        &[PNG_OUT[0], PNG_OUT[1], PNG_OUT[2], PNG_OUT[3], "png"],
        &heic,
        PLAIN,
        PIPES,
    );
    if outcome.status != 3 || !outcome.stderr.contains("error[unsupported-format]") {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    if !outcome.stderr.contains("heic") || !outcome.stderr.contains("JPEG or PNG") {
        return Err(format!("said: {}", outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_2_an_explicit_webp_request_is_refused_with_png_as_the_allowed_output_and_the_change()
-> TestResult {
    let outcome = drive(
        &[
            "disarm",
            "--kind",
            "image",
            "--max-dimensions",
            "2048x2048",
            "--output-format",
            "webp",
        ],
        &grey_png(8, 8),
        PLAIN,
        PIPES,
    );
    if outcome.status != 3 || !outcome.stdout.is_empty() {
        return Err(format!("status {}", outcome.status));
    }
    if !outcome.stderr.contains("error[output-not-available]")
        || !outcome.stderr.contains("change: --output-format png")
    {
        return Err(format!("said: {}", outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_2_an_empty_input_is_unknown_format_not_an_internal_error() -> TestResult {
    let outcome = drive(
        &[PNG_OUT[0], PNG_OUT[1], PNG_OUT[2], PNG_OUT[3], "png"],
        b"",
        PLAIN,
        PIPES,
    );
    if outcome.status != 3 || !outcome.stderr.starts_with("error[unknown-format]:") {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn host_3_an_error_on_a_terminal_is_coloured_until_no_color_or_term_dumb_turn_it_off() -> TestResult
{
    let mut truncated = grey_png(16, 16);
    truncated.truncate(48);
    let args = [PNG_OUT[0], PNG_OUT[1], PNG_OUT[2], PNG_OUT[3], "png"];
    let terminal = Terminal {
        stderr: true,
        ..Terminal::default()
    };
    let coloured = drive(&args, &truncated, PLAIN, terminal);
    if !coloured.stderr.contains("\u{1b}[") {
        return Err("a terminal error carries no colour".to_owned());
    }
    let no_colour = drive(
        &args,
        &truncated,
        Env {
            no_color: true,
            ..Env::default()
        },
        terminal,
    );
    let dumb = drive(
        &args,
        &truncated,
        Env {
            term_dumb: true,
            ..Env::default()
        },
        terminal,
    );
    if no_colour.stderr.contains('\u{1b}') || dumb.stderr.contains('\u{1b}') {
        return Err("NO_COLOR or TERM=dumb left colour in".to_owned());
    }
    let piped = drive(&args, &truncated, PLAIN, PIPES);
    if piped.stderr.contains('\u{1b}') {
        return Err("colour went into a pipe".to_owned());
    }
    Ok(())
}

/// HOST-3: help and version go to standard output. The version is plain text on a terminal. The help's headings carry
/// the palette's styles on a terminal (design §7), and `NO_COLOR` takes them away while the words stay the same.
#[test]
fn host_3_help_and_version_go_to_standard_output_and_colour_follows_the_palette() -> TestResult {
    let terminal = Terminal {
        stdin: true,
        stdout: true,
        stderr: true,
        ..Terminal::default()
    };
    let version = drive(&["--version"], b"", PLAIN, terminal);
    if version.status != 0
        || version.stdout != format!("opencdr {}\n", env!("CARGO_PKG_VERSION")).into_bytes()
    {
        return Err(format!(
            "version said {:?}",
            String::from_utf8_lossy(&version.stdout)
        ));
    }
    let styled = drive(&["help", "disarm"], b"", PLAIN, terminal);
    let plain = drive(
        &["help", "disarm"],
        b"",
        Env {
            no_color: true,
            ..Env::default()
        },
        terminal,
    );
    let text = String::from_utf8_lossy(&styled.stdout).into_owned();
    if styled.status != 0 || !text.contains("--or") || !text.contains('\u{1b}') {
        return Err(format!("help on a terminal is not styled: {text}"));
    }
    if plain.stdout.contains(&0x1b) || strip_sgr(&text) != String::from_utf8_lossy(&plain.stdout) {
        return Err("NO_COLOR does not give the styled help's words without colour".to_owned());
    }
    Ok(())
}

#[test]
fn dx_1_every_policy_key_has_a_description_and_a_default_and_the_help_lists_it() -> TestResult {
    let help = String::from_utf8_lossy(&drive(&["help"], b"", PLAIN, PIPES).stdout).into_owned();
    for known in key::ALL {
        let row = key::HELP
            .iter()
            .find(|(name, _, _)| name == known)
            .ok_or_else(|| format!("{known} has no description"))?;
        if row.1.is_empty() || row.2.is_empty() {
            return Err(format!("{known} has an empty description or default"));
        }
        let flag = key::flag(known);
        if !help.contains(&flag) || !help.contains(&format!("default: {}", row.2)) {
            return Err(format!("the help does not show {flag} with its default"));
        }
    }
    if help.contains("interim") || help.contains("#33") || help.contains("make budgets") {
        return Err("the help carries internal jargon".to_owned());
    }
    Ok(())
}

#[test]
fn dx_1_a_bare_command_prints_the_overview_and_exits_2() -> TestResult {
    let outcome = drive(&[], b"", PLAIN, PIPES);
    if outcome.status != 2
        || !outcome.stderr.contains("usage:")
        || !outcome.stderr.contains("examples:")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_1_an_unknown_help_topic_is_a_usage_error() -> TestResult {
    let outcome = drive(&["help", "nope"], b"", PLAIN, PIPES);
    if outcome.status != 2 || !outcome.stderr.contains("valid topics: disarm, budget") {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn host_3_quiet_silences_the_notes_and_verbose_adds_the_encoder() -> TestResult {
    let input = grey_png(8, 8);
    let normal = drive(
        &[PNG_OUT[0], PNG_OUT[1], PNG_OUT[2], PNG_OUT[3], "png"],
        &input,
        PLAIN,
        PIPES,
    );
    let quiet = drive(
        &[PNG_OUT[0], PNG_OUT[1], PNG_OUT[2], PNG_OUT[3], "png", "-q"],
        &input,
        PLAIN,
        PIPES,
    );
    let verbose = drive(
        &[PNG_OUT[0], PNG_OUT[1], PNG_OUT[2], PNG_OUT[3], "png", "-v"],
        &input,
        PLAIN,
        PIPES,
    );
    if normal.status != 0 || quiet.status != 0 || verbose.status != 0 {
        return Err("a disarm with notes failed".to_owned());
    }
    if normal.stderr.contains("note[encoder]") {
        return Err("the default run printed the encoder note".to_owned());
    }
    if !quiet.stderr.is_empty() {
        return Err(format!("-q printed: {}", quiet.stderr));
    }
    if !verbose.stderr.contains("note[encoder]: png-inhouse") {
        return Err(format!("-v printed no encoder: {}", verbose.stderr));
    }
    if normal.stdout != quiet.stdout {
        return Err("the notes changed the bytes".to_owned());
    }
    Ok(())
}

#[test]
fn host_3_external_metadata_is_refused_with_metadata_none_as_the_change() -> TestResult {
    let outcome = drive(
        &[
            PNG_OUT[0],
            PNG_OUT[1],
            PNG_OUT[2],
            PNG_OUT[3],
            "png",
            "--metadata",
            "external",
            "--metadata-groups",
            "camera",
        ],
        &grey_png(8, 8),
        PLAIN,
        PIPES,
    );
    if outcome.status != 3 || !outcome.stdout.is_empty() {
        return Err(format!("status {}", outcome.status));
    }
    if !outcome.stderr.contains("error[output-not-available]")
        || !outcome.stderr.contains("change: --metadata none")
    {
        return Err(format!("said: {}", outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_2_each_output_spelling_is_accepted_and_an_unreleased_one_names_png_as_allowed() -> TestResult
{
    for spelling in ["webp", "png", "jpeg", "tiff"] {
        let outcome = drive(
            &["disarm", "--kind", "image", "--output-format", spelling],
            &grey_png(8, 8),
            PLAIN,
            PIPES,
        );
        if spelling == "png" {
            if outcome.status != 0 {
                return Err(format!("png exited {}: {}", outcome.status, outcome.stderr));
            }
        } else if outcome.status != 3
            || !outcome.stderr.contains("error[output-not-available]")
            || !outcome.stderr.contains("change: --output-format png")
        {
            return Err(format!(
                "{spelling} exited {}: {}",
                outcome.status, outcome.stderr
            ));
        }
    }
    Ok(())
}
