//! RES-4 through the command: `budget image WxH` prints the resource model's rows for the size and the budgets the policy
//! runs under. The documented figures are read from the resource page (`docs/reference/resources.md`), row by row: a
//! row names its term and gives its formula, which is evaluated for one page. The golden text of 4000x3000 pins the
//! whole output; the checks here read the page, a policy's own budget and a size that is refused.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "a test drives the command over injected streams and reads the documentation page"
)]

mod common;

use std::path::Path;

use common::golden::three_ways_stdout;
use common::{PIPES, PLAIN, drive};
use opencdr::LimitValue;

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

/// The resource page, read from the repository's documentation.
fn resource_page() -> Result<String, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/resources.md");
    std::fs::read_to_string(&path)
        .map_err(|error| format!("cannot read the resource page: {error}"))
}

/// The formula a page's table gives for `term`: the second cell of the row whose first cell is `term`.
fn documented_formula(page: &str, term: &str) -> Result<String, String> {
    page.lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            match cells.get(1) {
                Some(first) if *first == term => cells
                    .get(2)
                    .map(|formula| formula.trim_matches('`').to_owned()),
                _ => None,
            }
        })
        .next()
        .ok_or_else(|| format!("the page gives no row for {term}"))
}

/// A formula of sums and products of numbers, with `N` the page count, as bytes. `None` for a formula with a symbol
/// the page leaves to the input (`M`, `P`, ...).
fn evaluate(formula: &str, pages: u64) -> Option<u64> {
    let mut total: u64 = 0;
    for term in formula.split(" + ") {
        let mut product: u64 = 1;
        for factor in term.split(" × ") {
            let factor = factor.trim();
            let value = if factor == "N" {
                pages
            } else {
                factor.replace(',', "").parse::<u64>().ok()?
            };
            product = product.checked_mul(value)?;
        }
        total = total.checked_add(product)?;
    }
    Some(total)
}

/// RES-4: each figure the page documents for one page prints as the page states it. A `Host buffer` of `8 + 524,288`
/// prints its sum in bytes; a `Host result` of `12 × N` prints 12 for one page; the verifier's `at most 1 MiB` is a
/// ceiling that is not measured; a formula with the input's own size prints as depending on the input.
#[test]
fn res_4_the_documented_figures_print_as_documented() -> TestResult {
    let page = resource_page()?;
    let text = budget_text(&["budget", "image", "4000x3000"])?;
    let pairs = [
        ("Verifier", "verifier memory"),
        ("Host buffer", "host frame buffer"),
        ("Host result", "host results"),
        ("IR bytes", "IR bytes"),
    ];
    for (term, label) in pairs {
        let formula = documented_formula(&page, term)?;
        let printed = row(&text, label)?;
        let expected = if let Some(limit) = formula.strip_prefix("at most ") {
            ["ceiling ", limit, " (not measured)"].concat()
        } else if let Some(bytes) = evaluate(&formula, 1) {
            LimitValue::Bytes(bytes).to_string()
        } else {
            "depends on the input size".to_owned()
        };
        if !printed.trim_start().starts_with(label) || !printed.ends_with(expected.as_str()) {
            return Err(format!(
                "{term} is documented as {formula:?}; printed: {printed}"
            ));
        }
    }
    Ok(())
}

/// RES-4: a figure the page leaves unmeasured prints as unmeasured, because its formula has constants no measurement has
/// set yet. No number is invented for it.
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
    Ok(())
}

/// RES-4: the budget of 4000x3000 is the same text in pipes, on an 80-column terminal and under `NO_COLOR`.
#[test]
fn res_4_the_budget_of_a_4000x3000_image_is_its_golden_text_in_three_ways() -> TestResult {
    three_ways_stdout("res_4_budget_4000x3000", &["budget", "image", "4000x3000"])
}

#[test]
fn res_4_a_policy_budget_replaces_the_default_it_names() -> TestResult {
    let text = budget_text(&["budget", "image", "100x100", "--max-memory", "32MiB"])?;
    if !row(&text, "max_memory")?.contains("32 MiB per VM") {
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
