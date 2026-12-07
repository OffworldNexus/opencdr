//! RES-4 through the command: `budget image WxH` prints the resource model's figures for the size, each with its source and
//! its fit, the budgets the policy runs under with their origin, and the figures over a budget with the size each key must
//! reach. The figures are checked against each other, against the resource page, and against their own wording; the text
//! of two sizes is pinned by golden files in the three ways of design §8.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and reads the documentation page"
)]

mod common;

use std::path::Path;

use common::golden::three_ways_stdout;
use common::{PIPES, PLAIN, drive};

type TestResult = Result<(), String>;

/// The plain text of a budget run that must succeed.
fn budget_text(args: &[&str]) -> Result<String, String> {
    let outcome = drive(args, b"", PLAIN, PIPES);
    if outcome.status != 0 {
        return Err(format!("status {}: {}", outcome.status, outcome.stderr));
    }
    Ok(String::from_utf8_lossy(&outcome.stdout).into_owned())
}

/// The printed row whose label starts `label`, the first such row.
fn row<'a>(text: &'a str, label: &str) -> Result<&'a str, String> {
    text.lines()
        .find(|line| line.trim_start().starts_with(label))
        .ok_or_else(|| format!("no row for {label}"))
}

/// The value cell of a figure or budget row: the cell after the label, up to the gap that ends it.
fn value_cell(line: &str, label: &str) -> Result<String, String> {
    let rest = line
        .trim_start()
        .strip_prefix(label)
        .ok_or_else(|| format!("{line} is not the row of {label}"))?;
    rest.split("  ")
        .map(str::trim)
        .find(|cell| !cell.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("{label} has no value"))
}

/// The count a printed value states: the grouped number in its parentheses when it has them (`2^36 units (68,719,476,736)`),
/// else its first number (`134,036,715 bytes`).
fn count_of(value: &str) -> Result<u64, String> {
    let inside = match value.split_once('(') {
        Some((_, inside)) => inside.split(')').next().unwrap_or_default(),
        None => value,
    };
    inside
        .replace(',', "")
        .split_whitespace()
        .next()
        .and_then(|word| word.parse::<u64>().ok())
        .ok_or_else(|| format!("no count in {value}"))
}

/// The count a figure row prints, by its label.
fn count(text: &str, label: &str) -> Result<u64, String> {
    count_of(&value_cell(row(text, label)?, label)?)
}

/// The resource page, read from the repository's documentation.
fn committed_page() -> Result<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/resources.md");
    std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The cells of a markdown table row, trimmed.
fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_owned())
        .collect()
}

#[test]
fn res_4_the_figures_are_numbers_and_follow_the_size() -> TestResult {
    let small = budget_text(&["budget", "image", "200x200"])?;
    let big = budget_text(&["budget", "image", "4000x4000"])?;
    for text in [&small, &big] {
        if text.contains("unmeasured") {
            return Err(format!("a PNG figure prints unmeasured: {text}"));
        }
    }
    for label in [
        "decoder memory",
        "encoder memory",
        "IR bytes",
        "input bytes",
        "fuel: decoder",
        "fuel: verifier",
        "fuel: encoder",
    ] {
        if count(&big, label)? <= count(&small, label)? {
            return Err(format!(
                "{label} does not grow with the size: {}",
                row(&big, label)?
            ));
        }
    }
    // The verifier's memory is its module's constant, and the host's buffer is a formula of nothing: the same at every size.
    for label in ["verifier memory", "host frame buffer"] {
        if count(&big, label)? != count(&small, label)? {
            return Err(format!("{label} moves with the size"));
        }
    }
    Ok(())
}

#[test]
fn res_4_the_page_row_for_4000x3000_is_the_cli_numbers() -> TestResult {
    // The page and the command answer from one model: compare their numbers, not their formatting.
    let cli = budget_text(&["budget", "image", "4000x3000"])?;
    let page = committed_page()?;
    let header = cells(
        page.lines()
            .find(|line| line.starts_with("| Size |"))
            .ok_or("the page has no budget table")?,
    );
    let figures = cells(
        page.lines()
            .find(|line| line.starts_with("| 4000x3000 |"))
            .ok_or("the page has no 4000x3000 row")?,
    );
    let on_page = |name: &str| -> Result<u64, String> {
        let column = header
            .iter()
            .position(|head| head == name)
            .ok_or_else(|| format!("the page has no {name} column"))?;
        let cell = figures
            .get(column)
            .ok_or_else(|| format!("the page's 4000x3000 row has no {name} cell"))?;
        cell.replace(',', "")
            .parse::<u64>()
            .map_err(|error| format!("{name} = {cell}: {error}"))
    };
    for (label, column) in [
        ("decoder memory", "Decoder memory"),
        ("encoder memory", "Encoder memory"),
        ("IR bytes", "IR bytes"),
        ("fuel: decoder", "Fuel decoder"),
        ("fuel: verifier", "Fuel verifier"),
        ("fuel: encoder", "Fuel encoder"),
    ] {
        let printed = count(&cli, label)?;
        let expected = on_page(column)?;
        if printed != expected {
            return Err(format!(
                "{label}: the CLI prints {printed}, the page {expected}"
            ));
        }
    }
    Ok(())
}

#[test]
fn res_4_each_figure_says_its_source_and_its_fit() -> TestResult {
    let text = budget_text(&["budget", "image", "4000x3000"])?;
    for (label, word) in [
        ("decoder memory", "measured model"),
        ("fuel: decoder", "measured model"),
        ("host frame buffer", "fixed"),
        ("IR bytes", "fixed"),
        ("input bytes", "assumed"),
    ] {
        if !row(&text, label)?.contains(word) {
            return Err(format!(
                "{label} does not say {word}: {}",
                row(&text, label)?
            ));
        }
    }
    for label in ["decoder memory", "encoder memory", "fuel: decoder"] {
        let line = row(&text, label)?;
        if !line.contains("fits") && !line.contains("does not fit") {
            return Err(format!("{label} has no fit verdict: {line}"));
        }
    }
    Ok(())
}

#[test]
fn res_4_the_budgets_say_whether_the_policy_or_the_default_sets_them() -> TestResult {
    let text = budget_text(&["budget", "image", "100x100", "--max-memory", "32MiB"])?;
    if !row(&text, "max_memory")?.contains("32 MiB per VM") {
        return Err(format!("the policy's memory is not printed: {text}"));
    }
    if !row(&text, "max_memory")?.contains("policy") {
        return Err(format!("the policy's memory does not say policy: {text}"));
    }
    if !row(&text, "max_fuel")?.contains("default") {
        return Err(format!("an unnamed budget does not say default: {text}"));
    }
    Ok(())
}

#[test]
fn res_4_a_figure_over_its_budget_is_named_with_the_size_it_needs() -> TestResult {
    let text = budget_text(&["budget", "image", "4000x3000", "--max-memory", "8MiB"])?;
    let decoder = count(&text, "decoder memory")?;
    let needed = text
        .lines()
        .find(|line| line.trim_start().starts_with("needs max_memory >= "))
        .ok_or_else(|| format!("no needs line for max_memory: {text}"))?;
    let size = needed
        .split(">=")
        .nth(1)
        .ok_or("the needs line has no size")?;
    if count_of(size)? != decoder {
        return Err(format!(
            "the decoder needs {decoder} bytes but the line says {needed}"
        ));
    }
    if !row(&text, "decoder memory")?.contains("does not fit") {
        return Err(format!(
            "the decoder over the budget does not say so: {text}"
        ));
    }
    Ok(())
}

#[test]
fn res_4_a_resized_page_says_the_figures_are_for_its_fitted_size() -> TestResult {
    let text = budget_text(&[
        "budget",
        "image",
        "4000x3000",
        "--max-dimensions",
        "2048x2048",
    ])?;
    let headline = text.lines().next().ok_or("no headline")?;
    if !headline.contains("4000x3000 -> 2048x1536") {
        return Err(format!(
            "the headline does not name the fitted size: {headline}"
        ));
    }
    Ok(())
}

#[test]
fn res_4_a_size_the_policy_refuses_is_a_rejection_not_a_budget() -> TestResult {
    let outcome = drive(
        &[
            "budget",
            "image",
            "4000x3000",
            "--max-dimensions",
            "2048x2048",
            "--oversize",
            "reject",
        ],
        b"",
        PLAIN,
        PIPES,
    );
    if outcome.status != 3 || !outcome.stderr.starts_with("error[dimensions-exceeded]:") {
        return Err(format!("exited {}: {}", outcome.status, outcome.stderr));
    }
    if !outcome.stdout.is_empty() {
        return Err("a refused size printed a budget".to_owned());
    }
    Ok(())
}

/// RES-4: the budget of 4000x3000 is the same text in pipes, on an 80-column terminal and under `NO_COLOR`.
#[test]
fn res_4_budget_figures_4000x3000_is_its_golden_text_in_three_ways() -> TestResult {
    three_ways_stdout(
        "res_4_budget_figures_4000x3000",
        &["budget", "image", "4000x3000"],
    )
}

/// RES-4: a figure over its budget, and the key that must rise, in the three ways.
#[test]
fn res_4_budget_shortfall_8mib_is_its_golden_text_in_three_ways() -> TestResult {
    three_ways_stdout(
        "res_4_budget_shortfall_8mib",
        &["budget", "image", "4000x3000", "--max-memory", "8MiB"],
    )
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
