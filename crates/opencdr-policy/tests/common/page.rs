//! The rendering of the resource reference page (ADR-0003 decision 10; RES-4). `docs/reference/resources.md` is generated
//! from the model: every number and formula in it is read here from the resource model (the PNG terms, the shipped
//! calibration, the budget report, the generated defaults, the contract and the ladder record). The template is prose
//! and `{{generated:<name>}}` markers only. The example `resources_page` prints the page; the test `res_4_page` checks the
//! committed file against this same rendering, and the CLI test checks the figures against it.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the page's own fixed-point and byte arithmetic, on values the model bounds"
)]

use opencdr_policy::resource::{
    BudgetReport, Calibration, Constant, DEFAULT_MAX_TIME, LAYOUTS, PngInput, PngShape, Quantity,
    RATIO_SCALE, REFERENCE_WORKLOAD, RateTable, TOLERANCE, Tag, generated_defaults,
    measured_ladder, natural_file_bytes, png_budget_report, png_model, png_value,
};
use opencdr_policy::{Format, Kind, Orientation, Policy};

/// The sizes the page's budget table states, in the order it prints them.
const SIZES: [(u32, u32); 4] = [(640, 480), (1920, 1080), (4000, 3000), (8192, 8192)];

/// The marker a generated block is written as in the template.
const MARKER: &str = "{{generated:";

/// The page for `template`: every marker replaced by its generated text.
///
/// # Errors
///
/// A marker the page does not know, a marker that is not closed, or a model that cannot give a figure.
pub fn render(template: &str) -> Result<String, String> {
    let calibration = Calibration::png();
    let mut page = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once(MARKER) {
        page.push_str(before);
        let (name, tail) = after
            .split_once("}}")
            .ok_or("a {{generated:...}} marker is not closed")?;
        page.push_str(block(name.trim(), &calibration)?.trim_end_matches('\n'));
        rest = tail;
    }
    page.push_str(rest);
    Ok(page)
}

/// The generated text of one named marker.
fn block(name: &str, calibration: &Calibration) -> Result<String, String> {
    Ok(match name {
        "terms" => terms_table(),
        "constants" => constants_table(calibration)?,
        "rate_tables" => indented(&rate_tables(calibration)?),
        "budget_sizes" => budget_sizes()?,
        "defaults" => defaults_table()?,
        "ratio" => decimal(TOLERANCE.ratio_permille),
        "fit_target" => decimal(TOLERANCE.fit_target_permille),
        "slack" => format!("{} KiB", grouped(TOLERANCE.memory_slack_bytes / 1024)),
        "ratio_scale" => grouped(RATIO_SCALE),
        "ladder_rows" => measured_ladder().rows.to_string(),
        "ladder" => measured_ladder().sizes_description.to_owned(),
        "ladder_reference" => measured_ladder().reference.to_owned(),
        "max_time" => format!("{} s", DEFAULT_MAX_TIME.as_secs()),
        "reference" => format!("{}x{}", REFERENCE_WORKLOAD.width, REFERENCE_WORKLOAD.height),
        "reference_description" => REFERENCE_WORKLOAD.description.to_owned(),
        other => return Err(format!("the template names an unknown block {other:?}")),
    })
}

/// The PNG model's terms: quantity, formula, tag and reason, read from the terms themselves.
fn terms_table() -> String {
    let mut out = String::from("| Quantity | Formula | Tag | Reason |\n|---|---|---|---|\n");
    for term in png_model(Orientation::Normal) {
        out.push_str(&format!(
            "| {} | `{}` | {} | {} |\n",
            quantity_name(term.quantity),
            term.formula(),
            tag_name(term.tag),
            term.reason
        ));
    }
    out
}

/// Every scalar constant: symbol, value in its unit (stored ÷ `RATIO_SCALE`) and the unit.
fn constants_table(calibration: &Calibration) -> Result<String, String> {
    let mut out = String::from("| Symbol | Value | Unit |\n|---|---:|---|\n");
    for constant in Constant::ALL {
        let stored = value_of(calibration, constant)?;
        out.push_str(&format!(
            "| `{}` | {} | {} |\n",
            constant.symbol(),
            fixed_point(stored, 4),
            constant.unit()
        ));
    }
    Ok(out)
}

/// The two rate tables: fuel units per pixel, rows the input layout, columns the output layout.
fn rate_tables(calibration: &Calibration) -> Result<String, String> {
    let mut out = String::new();
    for (table, title) in [
        (
            RateTable::Decode,
            "Decoder, `DEC`: fuel units per input pixel",
        ),
        (
            RateTable::Encode,
            "Encoder, `ENC`: fuel units per output pixel",
        ),
    ] {
        out.push_str(&format!(
            "**{title}**, rows input layout, columns output layout\n\n"
        ));
        out.push_str("| in \\ out |");
        for output in LAYOUTS {
            out.push_str(&format!(" {} |", layout_name(output)));
        }
        out.push_str("\n|---|");
        for _ in LAYOUTS {
            out.push_str("---:|");
        }
        out.push('\n');
        for input in LAYOUTS {
            out.push_str(&format!("| {} |", layout_name(input)));
            for output in LAYOUTS {
                let stored = calibration
                    .rate(table, input, output)
                    .ok_or_else(|| format!("{} has no value", table.symbol()))?;
                out.push_str(&format!(" {} |", fixed_point(stored, 2)));
            }
            out.push('\n');
        }
        out.push('\n');
    }
    Ok(out)
}

/// The budget table: each size's worst case under the default policy, and the defaults it exceeds.
fn budget_sizes() -> Result<String, String> {
    let defaults = generated_defaults();
    let mut out = String::from(
        "| Size | Decoder memory | Encoder memory | Verifier memory | IR bytes | Input bytes | Fuel decoder | Fuel verifier | Fuel encoder | Over a default |\n\
         |---|---:|---:|---:|---:|---:|---:|---:|---:|---|\n",
    );
    for (width, height) in SIZES {
        let report = reference_report(width, height)?;
        let over = over_defaults(&report, &defaults);
        out.push_str(&format!(
            "| {width}x{height} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            grouped(report.decoder.memory.value),
            grouped(report.encoder.memory.value),
            grouped(report.verifier.memory.value),
            grouped(report.ir_bytes.value),
            grouped(report.input_bytes.value),
            grouped(report.decoder.fuel.value),
            grouped(report.verifier.fuel.value),
            grouped(report.encoder.fuel.value),
            if over.is_empty() {
                "none".to_owned()
            } else {
                over.join(", ")
            },
        ));
    }
    Ok(out)
}

/// The default budgets: each one's value, its power of two and what it was generated from.
fn defaults_table() -> Result<String, String> {
    let limits = generated_defaults();
    let reference = reference_report(REFERENCE_WORKLOAD.width, REFERENCE_WORKLOAD.height)?;
    let widest = PngShape {
        in_width: REFERENCE_WORKLOAD.width,
        in_height: REFERENCE_WORKLOAD.height,
        width: REFERENCE_WORKLOAD.width,
        height: REFERENCE_WORKLOAD.height,
        in_layout: opencdr_ir::Layout::Rgb8,
        out_layout: opencdr_ir::Layout::Rgba16,
        interlaced: false,
        file_bytes: 0,
    };
    let ir_widest = png_value(&widest, Quantity::IrBytes, &Calibration::png())
        .map_err(|error| error.to_string())?;
    let file_widest = natural_file_bytes(
        opencdr_ir::Layout::Rgba16,
        REFERENCE_WORKLOAD.width,
        REFERENCE_WORKLOAD.height,
        false,
    )
    .map_err(|error| error.to_string())?
    .checked_add(1 << 20)
    .ok_or("the output bound overflows")?;
    let memory = reference
        .decoder
        .memory
        .value
        .max(reference.encoder.memory.value);
    let fuel = reference
        .decoder
        .fuel
        .value
        .max(reference.encoder.fuel.value)
        .max(reference.verifier.fuel.value);
    let rows = [
        (
            "`max_input_bytes`",
            bytes_text(limits.max_input_bytes.unwrap_or(0)),
            format!(
                "the largest natural PNG file of the reference workload, {} bytes",
                grouped(reference.input_bytes.value)
            ),
        ),
        (
            "`max_ir_bytes`",
            bytes_text(limits.max_ir_bytes.unwrap_or(0)),
            format!(
                "the IR of the reference at the widest output, 16-bit RGBA: {} bytes",
                grouped(ir_widest)
            ),
        ),
        (
            "`max_output_bytes`",
            bytes_text(limits.max_output_bytes.unwrap_or(0)),
            format!(
                "the 16-bit RGBA PNG of the reference, {} bytes, plus 1 MiB of metadata",
                grouped(file_widest)
            ),
        ),
        (
            "`max_memory`",
            bytes_text(limits.max_memory.unwrap_or(0)),
            format!("the largest VM, the decoder at {} bytes", grouped(memory)),
        ),
        (
            "`max_fuel`",
            fuel_text(limits.max_fuel.unwrap_or(0)),
            format!("the largest VM, the encoder at {} units", grouped(fuel)),
        ),
    ];
    let mut out = String::from("| Budget | Default | Where it comes from |\n|---|---|---|\n");
    for (name, value, source) in rows {
        out.push_str(&format!(
            "| {name} | {value} | {source}, rounded up to a power of two |\n"
        ));
    }
    out.push_str(&format!(
        "| `max_time` | {} s per attempt | a named backstop, not generated: time is not deterministic (ADR-0003 decision 7) |\n",
        DEFAULT_MAX_TIME.as_secs()
    ));
    Ok(out)
}

/// The reference picture's report under the default policy: every candidate, no named budget.
fn reference_report(width: u32, height: u32) -> Result<BudgetReport, String> {
    let policy = default_policy()?;
    let input = PngInput {
        width,
        height,
        input_layout: None,
        interlaced: None,
        file_bytes: None,
    };
    png_budget_report(&policy, &input).map_err(|rejected| rejected.render())
}

/// The policy the page reports under: an image, the default channels and depth, no named budget.
fn default_policy() -> Result<Policy, String> {
    Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .build()
        .map_err(|error| format!("{error:?}"))
}

/// The names of the figures a report's worst case exceeds in the generated defaults.
fn over_defaults(report: &BudgetReport, defaults: &opencdr_policy::Limits) -> Vec<&'static str> {
    let mut over = Vec::new();
    for (name, fit) in [
        ("decoder memory", report.decoder.fits_memory),
        ("encoder memory", report.encoder.fits_memory),
        ("verifier memory", report.verifier.fits_memory),
    ] {
        if fit == Some(false) {
            over.push(name);
        }
    }
    if report.ir_bytes.value > defaults.max_ir_bytes.unwrap_or(0) {
        over.push("IR bytes");
    }
    if report.input_bytes.value > defaults.max_input_bytes.unwrap_or(0) {
        over.push("input bytes");
    }
    for (name, fit) in [
        ("fuel decoder", report.decoder.fits_fuel),
        ("fuel verifier", report.verifier.fits_fuel),
        ("fuel encoder", report.encoder.fits_fuel),
    ] {
        if fit == Some(false) {
            over.push(name);
        }
    }
    over
}

fn value_of(calibration: &Calibration, constant: Constant) -> Result<u64, String> {
    calibration
        .value(constant)
        .ok_or_else(|| format!("{} has no value", constant.symbol()))
}

/// A quantity's name in the page's tables.
const fn quantity_name(quantity: Quantity) -> &'static str {
    match quantity {
        Quantity::DecoderMemory => "decoder memory",
        Quantity::VerifierMemory => "verifier memory",
        Quantity::EncoderMemory => "encoder memory",
        Quantity::HostBuffer => "host frame buffer",
        Quantity::HostResult => "host results",
        Quantity::IrBytes => "IR bytes",
        Quantity::FuelDecode => "fuel decoder",
        Quantity::FuelVerify => "fuel verifier",
        Quantity::FuelEncode => "fuel encoder",
    }
}

const fn tag_name(tag: Tag) -> &'static str {
    match tag {
        Tag::Band => "band",
        Tag::Page => "page",
        Tag::Frame => "frame",
    }
}

/// An IR layout's name, as the IR spells it.
const fn layout_name(layout: opencdr_ir::Layout) -> &'static str {
    use opencdr_ir::Layout;
    match layout {
        Layout::Rgb8 => "rgb8",
        Layout::Rgba8 => "rgba8",
        Layout::Gray8 => "gray8",
        Layout::GrayAlpha8 => "gray-alpha8",
        Layout::Rgb16 => "rgb16",
        Layout::Rgba16 => "rgba16",
        Layout::Gray16 => "gray16",
        Layout::GrayAlpha16 => "gray-alpha16",
    }
}

/// A count with a comma between each group of three digits.
fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// A stored fixed-point value at `RATIO_SCALE`, with `decimals` digits after the point, rounded.
fn fixed_point(stored: u64, decimals: u32) -> String {
    let scale = RATIO_SCALE;
    let factor = 10_u64.pow(decimals);
    let mut whole = stored / scale;
    let mut fraction = (stored % scale * factor + scale / 2) / scale;
    if fraction == factor {
        whole += 1;
        fraction = 0;
    }
    format!(
        "{}.{:0width$}",
        grouped(whole),
        fraction,
        width = decimals as usize
    )
}

/// A thousandths ratio as text: 1250 is `1.25`.
fn decimal(permille: u64) -> String {
    let whole = permille / 1000;
    let fraction = permille % 1000;
    if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{:03}", fraction)
            .trim_end_matches('0')
            .to_owned()
    }
}

/// A byte count in its largest exact binary unit, with its power of two when it is one.
fn bytes_text(bytes: u64) -> String {
    let unit = [(1_u64 << 30, "GiB"), (1 << 20, "MiB"), (1 << 10, "KiB")]
        .into_iter()
        .find(|(size, _)| bytes >= *size && bytes.is_multiple_of(*size));
    let plain = match unit {
        Some((size, name)) => format!("{} {name}", bytes / size),
        None => format!("{} bytes", grouped(bytes)),
    };
    if bytes.is_power_of_two() {
        format!("2^{} ({plain})", bytes.trailing_zeros())
    } else {
        plain
    }
}

/// A fuel count as `2^N units` when it is a power of two, else grouped units.
fn fuel_text(units: u64) -> String {
    if units.is_power_of_two() {
        format!("2^{} units", units.trailing_zeros())
    } else {
        format!("{} units", grouped(units))
    }
}

/// The text of a block indented by four spaces, for a collapsed `???` note; blank lines stay blank.
fn indented(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.is_empty() {
                String::from("\n")
            } else {
                format!("    {line}\n")
            }
        })
        .collect()
}
