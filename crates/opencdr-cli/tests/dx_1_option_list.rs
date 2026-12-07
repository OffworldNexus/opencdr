//! DX-1 (one spelling of every option): the options a usage error lists are spelled as the help spells them, so the
//! developer copies the same form in both places.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams"
)]

mod common;

use common::{PIPES, PLAIN, drive};

type TestResult = Result<(), String>;

/// `--lossless` takes an optional value that only `=` attaches: the usage error and the help both write it that way.
#[test]
fn dx_1_the_usage_list_spells_lossless_as_the_help_does() -> TestResult {
    let usage = drive(&["disarm", "--bogus"], b"", PLAIN, PIPES);
    let help = drive(&["disarm", "--help"], b"", PLAIN, PIPES);
    let help_text = String::from_utf8_lossy(&help.stdout).into_owned();
    if !usage.stderr.contains("--lossless[=<true|false>]") {
        return Err(format!(
            "the usage list spells it another way: {}",
            usage.stderr
        ));
    }
    if usage.stderr.contains("--lossless true|false") {
        return Err("the usage list still shows the space form".to_owned());
    }
    if !help_text.contains("--lossless[=<true|false>]") {
        return Err("the help does not show the form the usage list copies".to_owned());
    }
    Ok(())
}
