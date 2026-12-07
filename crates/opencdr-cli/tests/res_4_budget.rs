//! RES-4 through the command: `budget image WxH` prints the resource model's rows for the size and the budgets the policy
//! runs under. The rows the documentation page states (`docs/reference/resources.md`) print their documented figure; the
//! rest print as unmeasured or as depending on the input, never as an invented number.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and may write to a child process"
)]

mod common;

use common::{PIPES, PLAIN, drive};

type TestResult = Result<(), String>;

fn budget_text(args: &[&str]) -> Result<String, String> {
    let outcome = drive(args, b"", PLAIN, PIPES);
    if outcome.status != 0 {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(String::from_utf8_lossy(&outcome.stdout).into_owned())
}

/// The printed row whose label starts `label`.
fn row<'a>(text: &'a str, label: &str) -> Result<&'a str, String> {
    text.lines()
        .find(|line| line.trim_start().starts_with(label))
        .ok_or_else(|| format!("no row for {label}"))
}

#[test]
fn res_4_the_documented_figures_print_as_documented() -> TestResult {
    let text = budget_text(&["budget", "image", "4000x3000"])?;
    // resources.md: the verifier is "at most 1 MiB"; the host buffer is `8 + 524,288`; the host result `12 × N` for N pages.
    if !row(&text, "verifier memory")?.contains("ceiling 1 MiB (not measured)") {
        return Err(format!("verifier row: {}", row(&text, "verifier memory")?));
    }
    if !row(&text, "host frame buffer")?.ends_with("524296 bytes") {
        return Err(format!(
            "host buffer row: {}",
            row(&text, "host frame buffer")?
        ));
    }
    if !row(&text, "host results")?.ends_with("12 bytes") {
        return Err(format!("host result row: {}", row(&text, "host results")?));
    }
    Ok(())
}

#[test]
fn res_4_a_figure_the_documentation_leaves_unmeasured_prints_as_unmeasured() -> TestResult {
    let text = budget_text(&["budget", "image", "4000x3000"])?;
    for label in [
        "decoder memory",
        "encoder memory",
        "fuel: decoder",
        "fuel: verifier",
        "fuel: encoder",
    ] {
        if !row(&text, label)?.ends_with("unmeasured") {
            return Err(format!("{label} is not unmeasured: {}", row(&text, label)?));
        }
    }
    if !row(&text, "IR bytes")?.ends_with("depends on the input size") {
        return Err(format!("IR bytes: {}", row(&text, "IR bytes")?));
    }
    Ok(())
}

#[test]
fn res_4_the_budgets_print_in_their_units_and_the_fuel_default_is_2_to_the_36() -> TestResult {
    let text = budget_text(&["budget", "image", "4000x3000"])?;
    for expected in [
        "max_input_bytes   256 MiB",
        "max_ir_bytes      1 GiB",
        "max_output_bytes  256 MiB",
        "max_memory        256 MiB per VM",
        "max_fuel          2^36 units (68,719,476,736) per VM",
        "max_time          30 s per attempt",
    ] {
        if !text.contains(expected) {
            return Err(format!("the budget line {expected:?} is missing: {text}"));
        }
    }
    Ok(())
}

#[test]
fn res_4_a_policy_budget_replaces_the_default_it_names() -> TestResult {
    let text = budget_text(&["budget", "image", "100x100", "--max-memory", "32MiB"])?;
    if !text.contains("max_memory        32 MiB per VM") {
        return Err(format!("the policy's memory is not printed: {text}"));
    }
    Ok(())
}

#[test]
fn res_4_a_size_outside_the_range_is_a_usage_error() -> TestResult {
    for size in ["0x3", "4000", "70000x3", "abcxdef"] {
        let outcome = drive(&["budget", "image", size], b"", PLAIN, PIPES);
        if outcome.status != 2 || !outcome.stderr.starts_with("error[usage]:") {
            return Err(format!(
                "{size} exited {}: {}",
                outcome.status, outcome.stderr
            ));
        }
    }
    Ok(())
}
