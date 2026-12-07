//! RES-4 through the command: `budget image WxH` prints the resource model's figures for the size and the budgets the policy
//! runs under. A figure whose constant is not measured prints as unmeasured, never as an invented number.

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
    // The host buffer is `8 + 524,288`; the host result `12 × N` for N pages. Both are fixed formulas, so their source is
    // said to be fixed.
    if !row(&text, "host frame buffer")?.ends_with("524296 bytes (fixed)") {
        return Err(format!(
            "host buffer row: {}",
            row(&text, "host frame buffer")?
        ));
    }
    if !row(&text, "host results")?.ends_with("12 bytes (fixed)") {
        return Err(format!("host result row: {}", row(&text, "host results")?));
    }
    Ok(())
}

#[test]
fn res_4_the_shipped_figures_are_numbers_and_follow_the_size() -> TestResult {
    // The shipped constants are the measurement: no PNG row prints "unmeasured", and the figures grow with the size.
    let small = budget_text(&["budget", "image", "200x200"])?;
    let big = budget_text(&["budget", "image", "4000x4000"])?;
    for text in [&small, &big] {
        if text.contains("unmeasured") {
            return Err(format!("a PNG row prints unmeasured: {text}"));
        }
    }
    for label in ["decoder memory", "encoder memory", "IR bytes"] {
        if bytes_of(row(&big, label)?)? <= bytes_of(row(&small, label)?)? {
            return Err(format!(
                "{label} does not grow with the size: {}",
                row(&big, label)?
            ));
        }
    }
    for label in ["fuel: decoder", "fuel: verifier", "fuel: encoder"] {
        if units_of(row(&big, label)?)? <= units_of(row(&small, label)?)? {
            return Err(format!(
                "{label} does not grow with the size: {}",
                row(&big, label)?
            ));
        }
    }
    // The verifier's memory is its module's constant: the same at every size.
    if row(&big, "verifier memory")? != row(&small, "verifier memory")? {
        return Err(format!(
            "verifier memory moves with the size: {}",
            row(&big, "verifier memory")?
        ));
    }
    Ok(())
}

/// A printed row without its trailing source or origin: `134036715 bytes (measured model)` is `134036715 bytes`.
fn without_source(line: &str) -> &str {
    line.rsplit_once(" (").map_or(line, |(head, _)| head)
}

/// The bytes a printed figure states: its count and unit (`134036715 bytes`, `128 MiB`).
fn bytes_of(line: &str) -> Result<u64, String> {
    let line = without_source(line);
    for pair in line.split_whitespace().collect::<Vec<_>>().windows(2) {
        let [number, unit] = pair else {
            continue;
        };
        let scale: u64 = match *unit {
            "bytes" => 1,
            "KiB" => 1 << 10,
            "MiB" => 1 << 20,
            "GiB" => 1 << 30,
            _ => continue,
        };
        if let Ok(count) = number.parse::<u64>() {
            return count
                .checked_mul(scale)
                .ok_or_else(|| format!("a figure overflows: {line}"));
        }
    }
    Err(format!("no byte figure in {line}"))
}

/// The fuel units a printed figure states: `2^38 units (274,877,906,944) per VM`, or `218,827,288,111 units`.
fn units_of(line: &str) -> Result<u64, String> {
    let plain = without_source(line).replace(',', "");
    let head = match plain.split_once('(') {
        Some((_, inside)) => inside.split(')').next().unwrap_or_default(),
        None => plain.split(" units").next().unwrap_or_default(),
    };
    head.split_whitespace()
        .last()
        .and_then(|word| word.parse::<u64>().ok())
        .ok_or_else(|| format!("no fuel figure in {line}"))
}

#[test]
fn res_4_the_generated_defaults_bound_the_reference_workload_and_say_so() -> TestResult {
    // The defaults are the model's, rounded up to powers of two (ADR-0003 decision 10). The reference workload (a 4096
    // square) fits every VM under them, and each cap is at least the figure it bounds and less than twice the largest.
    let text = budget_text(&["budget", "image", "4096x4096"])?;
    for label in [
        "max_input_bytes",
        "max_ir_bytes",
        "max_output_bytes",
        "max_memory",
        "max_fuel",
        "max_time",
    ] {
        if !row(&text, label)?.contains("(default") {
            return Err(format!("{label} does not say it is the default: {text}"));
        }
    }
    for label in ["max_memory", "max_fuel"] {
        if !row(&text, label)?.contains("decoder fits, verifier fits, encoder fits") {
            return Err(format!(
                "the reference workload does not fit {label}: {text}"
            ));
        }
    }
    let memory_cap = bytes_of(row(&text, "max_memory")?)?;
    let largest_memory = ["decoder memory", "encoder memory", "verifier memory"]
        .into_iter()
        .map(|label| bytes_of(row(&text, label)?))
        .try_fold(0_u64, |largest, figure| {
            figure.map(|bytes| largest.max(bytes))
        })?;
    if !memory_cap.is_power_of_two()
        || memory_cap < largest_memory
        || memory_cap / 2 >= largest_memory
    {
        return Err(format!(
            "max_memory {memory_cap} does not bound {largest_memory} tightly"
        ));
    }
    let fuel_cap = units_of(row(&text, "max_fuel")?)?;
    let largest_fuel = ["fuel: decoder", "fuel: verifier", "fuel: encoder"]
        .into_iter()
        .map(|label| units_of(row(&text, label)?))
        .try_fold(0_u64, |largest, figure| {
            figure.map(|units| largest.max(units))
        })?;
    if !fuel_cap.is_power_of_two() || fuel_cap < largest_fuel || fuel_cap / 2 >= largest_fuel {
        return Err(format!(
            "max_fuel {fuel_cap} does not bound {largest_fuel} tightly"
        ));
    }
    let input_cap = bytes_of(row(&text, "max_input_bytes")?)?;
    let input_file = bytes_of(row(&text, "input bytes")?)?;
    if input_cap < input_file || input_cap / 2 >= input_file {
        return Err(format!(
            "max_input_bytes {input_cap} does not bound {input_file} tightly"
        ));
    }
    Ok(())
}

#[test]
fn res_4_a_policy_budget_replaces_the_default_it_names() -> TestResult {
    let text = budget_text(&["budget", "image", "100x100", "--max-memory", "32MiB"])?;
    if !text.contains("max_memory        32 MiB per VM (policy;") {
        return Err(format!(
            "the policy's memory is not printed as the policy's: {text}"
        ));
    }
    if !row(&text, "max_fuel")?.contains("(default") {
        return Err(format!(
            "an unnamed budget does not say it is the default: {text}"
        ));
    }
    Ok(())
}

/// The committed reference page, read through the workspace root.
fn committed_page() -> Result<String, String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/reference/resources.md"
    );
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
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
fn res_4_the_cli_prints_the_figures_of_the_pages_4000x3000_row() -> TestResult {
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
    for (label, column, is_fuel) in [
        ("decoder memory", "Decoder memory", false),
        ("encoder memory", "Encoder memory", false),
        ("IR bytes", "IR bytes", false),
        ("fuel: decoder", "Fuel decoder", true),
        ("fuel: verifier", "Fuel verifier", true),
        ("fuel: encoder", "Fuel encoder", true),
    ] {
        let printed = if is_fuel {
            units_of(row(&cli, label)?)?
        } else {
            bytes_of(row(&cli, label)?)?
        };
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
