//! The command line's grammar through the real `run`: the policy flags read from the key table (`--key value` and
//! `--key=value`), the alternatives an `--or` starts, the optional value of `--lossless`, what a flag typed in the wrong
//! place or given a value it does not take says, the help and version, and the completion scripts. Each test names the
//! story it proves. The unknown-option and typo cases are in `host_3_injected.rs`.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and may write to a child process"
)]

mod common;

use common::{Outcome, PIPES, PLAIN, Probe, drive, drive_with, grey_png};
use opencdr::key;

type TestResult = Result<(), String>;

const VERSION_LINE: &str = concat!("opencdr ", env!("CARGO_PKG_VERSION"), "\n");

/// A hostile word: a terminal escape sequence followed by a run of `Z`s, longer than any text the CLI prints.
fn hostile() -> String {
    format!("\u{1b}[2J{}", "Z".repeat(100))
}

/// A PNG disarm with its output format named, and `extra` flags after it.
fn png_run(extra: &[&'static str]) -> Vec<&'static str> {
    let mut args = vec!["disarm", "--kind", "image", "--output-format", "png"];
    args.extend_from_slice(extra);
    args
}

#[test]
fn host_3_a_value_given_to_a_flag_that_takes_none_or_to_an_unknown_command_echoes_no_word()
-> TestResult {
    let hostile = hostile();
    // Each row: the arguments with the hostile word in them, and the sentence the message must say.
    let cases: Vec<(Vec<String>, &str)> = vec![
        (
            vec!["disarm".into(), format!("--force={hostile}")],
            "--force takes no value",
        ),
        (
            vec!["disarm".into(), format!("--quiet={hostile}")],
            "--quiet takes no value",
        ),
        (
            vec!["disarm".into(), format!("--verbose={hostile}")],
            "--verbose takes no value",
        ),
        (
            vec!["disarm".into(), format!("--help={hostile}")],
            "--help takes no value",
        ),
        (
            vec![format!("--version={hostile}")],
            "--version takes no value",
        ),
        (vec![format!("-V={hostile}")], "-V takes no value"),
        (
            vec!["disarm".into(), format!("-q={hostile}")],
            "-q takes no value",
        ),
        (vec![hostile.clone()], "unknown command"),
    ];
    for (words, expected) in cases {
        let args: Vec<&str> = words.iter().map(String::as_str).collect();
        let mut probe = Probe::default();
        let outcome = drive_with(&args, &mut probe, PLAIN, PIPES);
        if outcome.status != 2 || probe.reads != 0 || !outcome.stdout.is_empty() {
            return Err(format!(
                "{expected:?}: status {} reads {}",
                outcome.status, probe.reads
            ));
        }
        if !outcome.stderr.starts_with("error[usage]:")
            || !outcome.stderr.contains(expected)
            || outcome.stderr.contains('\u{1b}')
            || outcome.stderr.contains("ZZZZZ")
        {
            return Err(format!("{expected:?}: said {}", outcome.stderr));
        }
    }
    Ok(())
}

#[test]
fn host_3_a_key_flag_takes_its_value_spaced_or_after_an_equals_sign_with_the_same_bytes()
-> TestResult {
    let input = grey_png(16, 12);
    let spaced = drive(&png_run(&[]), &input, PLAIN, PIPES);
    let joined = drive(
        &["disarm", "--kind=image", "--output-format=png"],
        &input,
        PLAIN,
        PIPES,
    );
    if spaced.status != 0 || joined.status != 0 {
        return Err(format!(
            "statuses {} and {}: {}",
            spaced.status, joined.status, joined.stderr
        ));
    }
    if spaced.stdout != joined.stdout {
        return Err("the equals form wrote different bytes".to_owned());
    }
    Ok(())
}

#[test]
fn img_10_a_name_belongs_to_the_alternative_it_sits_in() -> TestResult {
    // Alternative 1 is refused (16x12 exceeds 4x4 with `--oversize reject`). `--name wide` sits after the `--or`, so
    // it names alternative 2, which matches.
    let outcome = drive(
        &[
            "disarm",
            "--kind",
            "image",
            "--output-format",
            "png",
            "--max-dimensions",
            "4x4",
            "--oversize",
            "reject",
            "--or",
            "--kind",
            "image",
            "--output-format",
            "png",
            "--name",
            "wide",
        ],
        &grey_png(16, 12),
        PLAIN,
        PIPES,
    );
    if outcome.status != 0
        || !outcome
            .stderr
            .contains("note[matched]: alternative 2 (wide)")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn img_15_lossless_takes_true_or_false_as_its_value_and_never_reads_it_as_the_input() -> TestResult
{
    let input = grey_png(16, 12);
    // In this build `lossless` applies only to WebP, so the policy refuses every spelling below, and it does so after
    // the arguments are read. A word taken as a second input would be refused earlier, as "one input at most": so the
    // refusal naming lossless, and not that one, proves the word after `--lossless` was its value.
    let spellings: [&[&str]; 3] = [
        &["--lossless", "true", "in.png"],
        &["--lossless", "false", "in.png"],
        &["--lossless=true", "in.png"],
    ];
    for spelling in spellings {
        let mut args = png_run(&[]);
        args.extend_from_slice(spelling);
        let outcome = drive(&args, &input, PLAIN, PIPES);
        if outcome.status != 2
            || !outcome.stderr.contains("lossless applies only to WebP")
            || outcome.stderr.contains("one input at most")
        {
            return Err(format!(
                "{spelling:?}: status {}: {}",
                outcome.status, outcome.stderr
            ));
        }
    }

    // A bare `--lossless` is `true`, exactly as `--lossless true` is.
    let bare = drive(&png_run(&["--lossless"]), &input, PLAIN, PIPES);
    let spaced_true = drive(&png_run(&["--lossless", "true"]), &input, PLAIN, PIPES);
    if bare.status != spaced_true.status
        || bare.stdout != spaced_true.stdout
        || bare.stderr != spaced_true.stderr
    {
        return Err(format!(
            "a bare --lossless and --lossless true differ: {} / {}",
            bare.stderr, spaced_true.stderr
        ));
    }

    // A word that is neither true nor false, directly after `--lossless`, is refused by name before any input is read.
    let mut probe = Probe::default();
    let refused: [&[&str]; 2] = [&["--lossless", "in.png"], &["--lossless", "maybe"]];
    for spelling in refused {
        let mut args = png_run(&[]);
        args.extend_from_slice(spelling);
        let outcome = drive_with(&args, &mut probe, PLAIN, PIPES);
        if outcome.status != 2
            || !outcome.stderr.contains(
                "--lossless takes true or false\n  change: write --lossless=true, or omit it",
            )
        {
            return Err(format!("{spelling:?}: said {}", outcome.stderr));
        }
    }
    if probe.reads != 0 {
        return Err("a refused lossless value read the input".to_owned());
    }

    // Any other value written with `=` is a usage error before the input is read.
    let mut probe = Probe::default();
    let other = drive_with(&png_run(&["--lossless=maybe"]), &mut probe, PLAIN, PIPES);
    if other.status != 2 || probe.reads != 0 || !other.stderr.starts_with("error[usage]:") {
        return Err(format!(
            "--lossless=maybe: status {}: {}",
            other.status, other.stderr
        ));
    }
    Ok(())
}

#[test]
fn host_3_a_flag_repeated_is_accepted_as_it_was_and_the_last_verbosity_wins() -> TestResult {
    let input = grey_png(8, 8);
    let repeated = drive(&png_run(&["-q", "-q", "--force"]), &input, PLAIN, PIPES);
    if repeated.status != 0 || !repeated.stderr.is_empty() {
        return Err(format!("status {}: {}", repeated.status, repeated.stderr));
    }
    let quiet_then_verbose = drive(&png_run(&["-q", "-v"]), &input, PLAIN, PIPES);
    if !quiet_then_verbose
        .stderr
        .contains("note[encoder]: png-inhouse")
    {
        return Err(format!(
            "-q -v did not end verbose: {}",
            quiet_then_verbose.stderr
        ));
    }
    Ok(())
}

#[test]
fn host_3_budget_takes_only_the_policy_flags_and_a_policy_file() -> TestResult {
    let mut probe = Probe::default();
    let outcome = drive_with(
        &["budget", "image", "4000x3000", "--or"],
        &mut probe,
        PLAIN,
        PIPES,
    );
    if outcome.status != 2
        || !outcome.stderr.contains("unknown option \"--or\"")
        || !outcome.stderr.contains("--policy FILE")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    let extra = drive_with(
        &["budget", "image", "4000x3000", "extra"],
        &mut probe,
        PLAIN,
        PIPES,
    );
    if extra.status != 2 || !extra.stderr.contains("unexpected argument \"extra\"") {
        return Err(format!("status {}: {}", extra.status, extra.stderr));
    }
    Ok(())
}

#[test]
fn host_3_a_flag_typed_before_its_command_names_the_command_it_belongs_to() -> TestResult {
    let cases: [(&[&str], &str); 2] = [
        (
            &["--kind", "image"],
            "--kind is an option of disarm: write it after the command name",
        ),
        (
            &["--policy", "x", "disarm"],
            "--policy is an option of disarm and budget",
        ),
    ];
    for (args, expected) in cases {
        let mut probe = Probe::default();
        let outcome = drive_with(args, &mut probe, PLAIN, PIPES);
        if outcome.status != 2 || probe.reads != 0 || !outcome.stderr.contains(expected) {
            return Err(format!("{args:?}: said {}", outcome.stderr));
        }
        if outcome.stderr.contains("did you mean") {
            return Err(format!(
                "{args:?} suggests the flag itself: {}",
                outcome.stderr
            ));
        }
    }
    Ok(())
}

#[test]
fn host_3_a_double_dash_ends_the_options_so_the_next_word_is_the_input_file() -> TestResult {
    // `--kind` after `--` is an input, not a flag, and `image` is then a second input: refused before anything is read.
    let mut probe = Probe::default();
    let outcome = drive_with(
        &["disarm", "--", "--kind", "image"],
        &mut probe,
        PLAIN,
        PIPES,
    );
    if outcome.status != 2 || probe.reads != 0 || !outcome.stderr.contains("one input at most") {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn host_3_a_value_flag_takes_the_next_word_even_when_it_looks_like_lossless() -> TestResult {
    // `--policy` takes `--lossless` as its file name; the word after it is then an input, not a lossless value. So the
    // refusal is the policy file's (an I/O error, exit 1), not the one about `--lossless` taking true or false.
    let mut probe = Probe::default();
    let outcome = drive_with(
        &["disarm", "--policy", "--lossless", "maybe"],
        &mut probe,
        PLAIN,
        PIPES,
    );
    if outcome.status != 1
        || probe.reads != 0
        || !outcome.stderr.contains("cannot read the policy file")
        || outcome.stderr.contains("--lossless takes true or false")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_1_help_shows_or_and_lossless_as_the_flags_they_are() -> TestResult {
    let help = drive(&["disarm", "--help"], b"", PLAIN, PIPES);
    let text = String::from_utf8_lossy(&help.stdout).into_owned();
    if help.status != 0 || text.contains("--or[") || text.contains("--lossless[=<LOSSLESS>]") {
        return Err(format!("help draws the optional values: {text}"));
    }
    if !text.contains("--lossless[=<true|false>]") {
        return Err("help does not show --lossless with its values".to_owned());
    }
    Ok(())
}

#[test]
fn dx_1_a_mistyped_command_names_the_command_it_means() -> TestResult {
    let mut probe = Probe::default();
    let outcome = drive_with(&["dsarm", "x"], &mut probe, PLAIN, PIPES);
    if outcome.status != 2
        || probe.reads != 0
        || !outcome.stderr.contains("did you mean disarm?")
        || !outcome.stderr.contains("valid commands:")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_1_budget_help_does_not_offer_kind_which_budget_refuses() -> TestResult {
    let outcome = drive(&["budget", "--help"], b"", PLAIN, PIPES);
    let text = String::from_utf8_lossy(&outcome.stdout).into_owned();
    if outcome.status != 0 || text.contains("--kind") || !text.contains("--max-dimensions") {
        return Err(format!("budget help: {text}"));
    }
    Ok(())
}

#[test]
fn dx_2_a_flag_given_no_value_names_the_values_it_takes() -> TestResult {
    let outcome = drive(&["disarm", "--kind"], b"", PLAIN, PIPES);
    if outcome.status != 2
        || !outcome.stderr.contains("--kind needs a value")
        || !outcome.stderr.contains("valid: image | pages | animation")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_1_help_names_every_command_as_a_topic_and_a_topic_prints_its_help() -> TestResult {
    let unknown = drive(&["help", "nope"], b"", PLAIN, PIPES);
    if unknown.status != 2
        || !unknown
            .stderr
            .contains("valid topics: disarm, budget, completions")
    {
        return Err(format!("status {}: {}", unknown.status, unknown.stderr));
    }
    let topic = drive(&["help", "completions"], b"", PLAIN, PIPES);
    if topic.status != 0 || !String::from_utf8_lossy(&topic.stdout).contains("completion script") {
        return Err(format!("help completions: {}", topic.stderr));
    }
    Ok(())
}

#[test]
fn host_3_budget_needs_a_kind_and_a_size_before_any_input_is_read() -> TestResult {
    let missing: [&[&str]; 2] = [&["budget"], &["budget", "image"]];
    for args in missing {
        let mut probe = Probe::default();
        let outcome = drive_with(args, &mut probe, PLAIN, PIPES);
        if outcome.status != 2
            || probe.reads != 0
            || !outcome
                .stderr
                .contains("budget takes a kind and a size: opencdr budget image 4000x3000")
        {
            return Err(format!("{args:?}: said {}", outcome.stderr));
        }
    }
    Ok(())
}

#[test]
fn dx_1_version_takes_no_arguments_and_says_so() -> TestResult {
    let outcome = drive(&["-V", "extra"], b"", PLAIN, PIPES);
    if outcome.status != 2 || !outcome.stderr.contains("--version takes no arguments") {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_1_a_bare_command_says_no_command_was_given_before_the_overview() -> TestResult {
    let outcome = drive(&[], b"", PLAIN, PIPES);
    if outcome.status != 2
        || !outcome
            .stderr
            .starts_with("error[usage]: no command given\n")
        || !outcome.stderr.contains("examples:")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}

#[test]
fn dx_1_help_on_a_topic_and_the_command_help_flag_print_the_same_text() -> TestResult {
    let topic = drive(&["help", "disarm"], b"", PLAIN, PIPES);
    let flag = drive(&["disarm", "--help"], b"", PLAIN, PIPES);
    if topic.status != 0 || flag.status != 0 || topic.stdout != flag.stdout {
        return Err(format!("statuses {} and {}", topic.status, flag.status));
    }
    if !String::from_utf8_lossy(&topic.stdout).contains("--or") {
        return Err("the disarm help does not name --or".to_owned());
    }
    Ok(())
}

#[test]
fn dx_1_version_prints_the_crate_version_with_either_flag() -> TestResult {
    for flag in ["--version", "-V"] {
        let outcome = drive(&[flag], b"", PLAIN, PIPES);
        if outcome.status != 0 || outcome.stdout != VERSION_LINE.as_bytes() {
            return Err(format!(
                "{flag} printed {:?}",
                String::from_utf8_lossy(&outcome.stdout)
            ));
        }
    }
    Ok(())
}

/// The completion script of each shell: the line it opens with, and how it spells a long flag (fish is `-l NAME`, the
/// other two are `--NAME`).
const SHELLS: [(&str, &str); 3] = [
    ("bash", "_opencdr() {"),
    ("zsh", "#compdef opencdr"),
    ("fish", "# Print an optspec"),
];

#[test]
fn dx_1_completions_offer_every_policy_flag_and_command_in_every_shell() -> TestResult {
    for (shell, marker) in SHELLS {
        let outcome: Outcome = drive(&["completions", shell], b"", PLAIN, PIPES);
        let script = String::from_utf8_lossy(&outcome.stdout).into_owned();
        if outcome.status != 0 || !outcome.stderr.is_empty() {
            return Err(format!(
                "{shell} exited {}: {}",
                outcome.status, outcome.stderr
            ));
        }
        if !script.starts_with(marker) || !script.contains("disarm") {
            return Err(format!("the {shell} script does not open as {marker:?}"));
        }
        for known in key::ALL {
            let spelled = if shell == "fish" {
                format!("-l {}", key::long(known))
            } else {
                format!("--{}", key::long(known))
            };
            if !script.contains(&spelled) {
                return Err(format!("the {shell} script does not offer {spelled}"));
            }
        }
    }
    Ok(())
}

#[test]
fn dx_1_an_unknown_shell_is_a_usage_error_that_names_the_shells() -> TestResult {
    let mut probe = Probe::default();
    let outcome = drive_with(&["completions", "powershell"], &mut probe, PLAIN, PIPES);
    if outcome.status != 2
        || !outcome.stdout.is_empty()
        || !outcome.stderr.contains("valid shells: bash, zsh, fish")
    {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(())
}
