//! `opencdr budget image WxH`: the resource model's figures for a PNG of that size under the policy, each with its source
//! and, for memory and fuel, whether it fits; the budgets the policy runs under, each with its origin; and the figures
//! over a budget, with the size each key must reach. Every figure is the model's (`opencdr::resource::png_budget_report`)
//! and every count is printed by the policy's own `LimitValue`. This module only lays the typed report out as a document.

use opencdr::resource::{
    BudgetReport, Dimensions, Figure, Fit, Origin, PngInput, Source, Unit, png_budget_report,
};
use opencdr::{LimitValue, Limits, parse_dimensions};

use crate::args::{Budget, Verbosity, usage};
use crate::cli::BUDGET_EXAMPLE;
use crate::exit::Failure;
use crate::policies;
use crate::render::{Block, Doc, Label, Role, Sink, Stream, Table, Text};

/// Runs `budget image` and returns the exit status. A report with figures over their budgets is still a report: it exits
/// 0, and names each key to raise. Only a size the policy refuses, or a usage error, ends the run with another status.
pub fn run(budget: &Budget, sink: &mut Sink<'_, '_>) -> u8 {
    let Some(size) = parse_dimensions(&budget.size) else {
        return sink.fail(Failure::usage(
            usage("budget takes an image size WxH, each side 1 to 65535")
                .row(Label::EXAMPLE, Text::plain(BUDGET_EXAMPLE)),
        ));
    };
    let policy = match policies::budget_policy(&budget.group, budget.policy_file.as_deref()) {
        Ok(policy) => policy,
        Err(message) => return sink.fail(Failure::usage(message)),
    };
    let input = PngInput {
        width: size.0,
        height: size.1,
        input_layout: None,
        interlaced: None,
        file_bytes: None,
    };
    let report = match png_budget_report(&policy, &input) {
        Ok(report) => report,
        Err(rejected) => return sink.fail(Failure::rejected(&rejected)),
    };
    sink.doc(Stream::Stdout, &budget_doc(&report));
    0
}

/// The document of a budget: its headline and the assumption, the figures, the budgets, and the figures over a budget.
fn budget_doc(report: &BudgetReport) -> Doc {
    let mut doc = Doc::default()
        .with(Verbosity::Quiet, Block::Line(headline(report)))
        .with(
            Verbosity::Quiet,
            Block::Line(Text::plain(
                "the input file's size is assumed: the natural size of a PNG of this size, not a measurement",
            )),
        )
        .with(
            Verbosity::Quiet,
            Block::Table(Table::new(figure_rows(report))),
        );
    doc = doc.with(
        Verbosity::Quiet,
        Block::Section(
            Text::plain("budgets: the policy's own value, else the default"),
            Doc::default().with(
                Verbosity::Quiet,
                Block::Table(Table::new(budget_rows(&report.limits))),
            ),
        ),
    );
    if !report.shortfalls.is_empty() {
        doc = doc.with(
            Verbosity::Quiet,
            Block::Section(
                Text::plain("figures over their budget: raise each key to at least the size"),
                shortfall_lines(report),
            ),
        );
    }
    doc
}

/// The first line: the image's size, the fitted size when the page is resized, and the worst case the figures are for.
fn headline(report: &BudgetReport) -> Text {
    let mut text = Text::plain("budget: image ").and(dimensions(report.input));
    if report.resized {
        text = text
            .then(Role::Text, " -> ")
            .and(dimensions(report.output))
            .then(Role::Text, ", fitted to the box");
    }
    text.then(
        Role::Text,
        ", PNG; worst case over the input layouts and interlacing",
    )
}

/// A size as `WxH`, its numbers in the number role.
fn dimensions(size: Dimensions) -> Text {
    Text::of(Role::Number, size.width.to_string())
        .then(Role::Text, "x")
        .then(Role::Number, size.height.to_string())
}

/// The figure rows: label, value, source, and the fit verdict where a budget applies to the figure.
fn figure_rows(report: &BudgetReport) -> Vec<Vec<Text>> {
    let mut rows = vec![figure_row(
        "decoder memory",
        report.decoder.memory,
        Some(report.decoder.fits_memory),
    )];
    if let Some(interlaced) = report.decoder_memory_if_interlaced {
        rows.push(figure_row("decoder memory if interlaced", interlaced, None));
    }
    rows.extend([
        figure_row(
            "verifier memory",
            report.verifier.memory,
            Some(report.verifier.fits_memory),
        ),
        figure_row(
            "encoder memory",
            report.encoder.memory,
            Some(report.encoder.fits_memory),
        ),
        figure_row("host frame buffer", report.host_buffer, None),
        figure_row("host results", report.host_result, None),
        figure_row("IR bytes", report.ir_bytes, None),
        figure_row("input bytes", report.input_bytes, Some(report.input_fits)),
        figure_row("output bytes", report.output_bytes, None),
        figure_row(
            "fuel: decoder",
            report.decoder.fuel,
            Some(report.decoder.fits_fuel),
        ),
        figure_row(
            "fuel: verifier",
            report.verifier.fuel,
            Some(report.verifier.fits_fuel),
        ),
        figure_row(
            "fuel: encoder",
            report.encoder.fuel,
            Some(report.encoder.fits_fuel),
        ),
    ]);
    rows
}

/// One figure row: its label, its value, its source word, and the fit verdict (empty where no budget applies).
fn figure_row(label: &'static str, figure: Figure, fit: Option<Fit>) -> Vec<Text> {
    vec![
        Text::plain(label),
        value_text(figure),
        source_text(figure.source),
        fit.map_or_else(Text::default, fit_text),
    ]
}

/// A figure's value in its unit, its number in the number role; a figure with no value says so, dimmed.
fn value_text(figure: Figure) -> Text {
    match (figure.value, figure.unit) {
        (None, _) => Text::of(Role::Hint, "unmeasured"),
        (Some(value), Unit::Bytes) => Text::of(Role::Number, LimitValue::Bytes(value).to_string()),
        (Some(value), Unit::FuelUnits) => {
            Text::of(Role::Number, LimitValue::Fuel(value).to_string())
        }
    }
}

/// Where a figure's value comes from, in words, dimmed.
fn source_text(source: Source) -> Text {
    let word = match source {
        Source::MeasuredModel => "measured model",
        Source::Fixed => "fixed",
        Source::Assumed => "assumed",
        Source::Unmeasured => "unmeasured",
    };
    Text::of(Role::Hint, word)
}

/// A fit verdict in words: a figure over its budget is an error-role word, one it cannot be compared for is dimmed.
fn fit_text(fit: Fit) -> Text {
    match fit {
        Fit::Fits => Text::plain("fits"),
        Fit::DoesNotFit => Text::of(Role::Error, "does not fit"),
        Fit::Unknown => Text::of(Role::Hint, "unknown"),
    }
}

/// The budget rows: key, value with its unit, and the origin word. The per-VM and per-attempt scopes follow the value.
fn budget_rows(limits: &opencdr::resource::EffectiveLimits) -> Vec<Vec<Text>> {
    vec![
        budget_row(
            "max_input_bytes",
            Text::of(
                Role::Number,
                LimitValue::Bytes(limits.max_input_bytes.value).to_string(),
            ),
            origin_text(limits.max_input_bytes.origin),
        ),
        budget_row(
            "max_ir_bytes",
            Text::of(
                Role::Number,
                LimitValue::Bytes(limits.max_ir_bytes.value).to_string(),
            ),
            origin_text(limits.max_ir_bytes.origin),
        ),
        budget_row(
            "max_output_bytes",
            Text::of(
                Role::Number,
                LimitValue::Bytes(limits.max_output_bytes.value).to_string(),
            ),
            origin_text(limits.max_output_bytes.origin),
        ),
        budget_row(
            "max_memory",
            per(LimitValue::Bytes(limits.max_memory.value), " per VM"),
            origin_text(limits.max_memory.origin),
        ),
        budget_row(
            "max_fuel",
            per(LimitValue::Fuel(limits.max_fuel.value), " per VM"),
            origin_text(limits.max_fuel.origin),
        ),
        budget_row(
            "max_time",
            per(
                LimitValue::Milliseconds(limits.max_time_ms.value),
                " per attempt",
            ),
            origin_text(limits.max_time_ms.origin),
        ),
    ]
}

/// One budget row: its key in the key role, its value, and its origin.
fn budget_row(key: &'static str, value: Text, origin: Text) -> Vec<Text> {
    vec![Text::of(Role::Key, key), value, origin]
}

/// A value followed by its scope, such as `per VM`.
fn per(value: LimitValue, scope: &'static str) -> Text {
    Text::of(Role::Number, value.to_string()).then(Role::Text, scope)
}

/// Where a budget's value comes from: the policy names it, or the generated default supplies it.
fn origin_text(origin: Origin) -> Text {
    match origin {
        Origin::Policy => Text::of(Role::Hint, "policy"),
        Origin::Default => Text::of(Role::Hint, "default"),
    }
}

/// One line per figure over its budget: `needs <key> >= <size>`, the key in the code role and the size in the number role.
fn shortfall_lines(report: &BudgetReport) -> Doc {
    report
        .shortfalls
        .iter()
        .fold(Doc::default(), |doc, shortfall| {
            let unit = shortfall.unit;
            let size = match unit {
                Unit::Bytes => LimitValue::Bytes(shortfall.needed),
                Unit::FuelUnits => LimitValue::Fuel(shortfall.needed),
            };
            doc.with(
                Verbosity::Quiet,
                Block::Line(
                    Text::plain("needs ")
                        .then(Role::Code, shortfall.key)
                        .then(Role::Text, " >= ")
                        .then(Role::Number, size.to_string()),
                ),
            )
        })
}

/// The limits of a resolved policy, each with its value in its unit: the list `-v` prints after a disarm. `resolved_limits`
/// gives every budget a value, so each limit is printed in full.
pub(crate) fn limits_pairs(limits: &Limits) -> Vec<(Text, Text)> {
    vec![
        limit(
            "max_input_bytes",
            LimitValue::Bytes(limits.max_input_bytes.unwrap_or_default()),
            "",
        ),
        limit(
            "max_ir_bytes",
            LimitValue::Bytes(limits.max_ir_bytes.unwrap_or_default()),
            "",
        ),
        limit(
            "max_output_bytes",
            LimitValue::Bytes(limits.max_output_bytes.unwrap_or_default()),
            "",
        ),
        limit(
            "max_memory",
            LimitValue::Bytes(limits.max_memory.unwrap_or_default()),
            " per VM",
        ),
        limit(
            "max_fuel",
            LimitValue::Fuel(limits.max_fuel.unwrap_or_default()),
            " per VM",
        ),
        limit(
            "max_time",
            LimitValue::Milliseconds(millis(limits.max_time.unwrap_or_default())),
            " per attempt",
        ),
    ]
}

/// A duration in whole milliseconds, saturating at the largest count.
fn millis(time: core::time::Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// One limit: its key, then its value in its unit followed by `suffix`.
fn limit(key: &'static str, value: LimitValue, suffix: &'static str) -> (Text, Text) {
    (
        Text::of(Role::Key, key),
        Text::of(Role::Number, value.to_string()).then(Role::Text, suffix),
    )
}
