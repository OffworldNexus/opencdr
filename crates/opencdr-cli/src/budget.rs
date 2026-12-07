//! `opencdr budget image WxH`: the figures the resource model gives a PNG of that size under the policy, and the budgets the
//! policy runs under, each with where its value comes from (the policy's own, or the generated default). Every figure is the
//! model's (`opencdr_policy::resource::png_budget_report`) and this module only prints them. The text is a throwaway
//! rendering until the typed output layer lands.

use opencdr::resource::{
    BudgetReport, EffectiveLimit, Figure, Fit, Origin, PngInput, Source, Unit, png_budget_report,
};
use opencdr::{LimitValue, parse_dimensions};

use crate::args::{Budget, usage};
use crate::disarm::say;
use crate::exit::Failure;
use crate::policies;
use crate::streams::{Env, Streams};

/// Runs `budget image` and returns the exit status.
pub fn run(budget: &Budget, env: Env, streams: &mut Streams<'_>) -> u8 {
    let Some(size) = parse_dimensions(&budget.size) else {
        return fail(
            streams,
            env,
            Failure::Usage(usage(
                "budget takes an image size WxH, each side 1 to 65535\n  example: opencdr budget image 4000x3000",
            )),
        );
    };
    let policy = match policies::budget_policy(&budget.group, budget.policy_file.as_deref()) {
        Ok(policy) => policy,
        Err(text) => return fail(streams, env, Failure::Usage(text)),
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
        Err(rejected) => {
            say(
                streams.stderr,
                &env.style(streams.terminal.stderr).error(&rejected.render()),
            );
            return rejected.code().exit_status();
        }
    };
    let rows = [
        ("decoder memory", report.decoder.memory),
        ("verifier memory", report.verifier.memory),
        ("encoder memory", report.encoder.memory),
        ("host frame buffer", report.host_buffer),
        ("host results", report.host_result),
        ("IR bytes", report.ir_bytes),
        ("input bytes", report.input_bytes),
        ("fuel: decoder", report.decoder.fuel),
        ("fuel: verifier", report.verifier.fuel),
        ("fuel: encoder", report.encoder.fuel),
    ];
    let mut text = format!(
        "budget: image {}x{}, PNG; worst case over the input layouts and interlacing\n",
        size.0, size.1
    );
    for (label, figure) in rows {
        text.push_str(&format!("  {:<19}{}\n", label, figure_text(figure)));
    }
    text.push_str("budgets (the policy's own value, else the generated default):\n");
    text.push_str(&budget_lines(&report));
    if !report.shortfalls.is_empty() {
        text.push_str("\nfigures over their budgets (raise each key to at least the size):\n");
        text.push_str(&shortfall_lines(&report));
    }
    say(streams.stdout, text.trim_end());
    0
}

/// One figure as its text: its value in its unit and its source, or `unmeasured` while its constant has no measurement.
fn figure_text(figure: Figure) -> String {
    match figure.value {
        None => "unmeasured".to_owned(),
        Some(value) => format!(
            "{} ({})",
            value_text(value, figure.unit),
            source_word(figure.source)
        ),
    }
}

/// A value in its unit, as the budget and figure lines print it.
fn value_text(value: u64, unit: Unit) -> String {
    match unit {
        Unit::Bytes => LimitValue::Bytes(value).to_string(),
        Unit::FuelUnits => LimitValue::Fuel(value).to_string(),
    }
}

/// Where a figure's value comes from, in words.
fn source_word(source: Source) -> &'static str {
    match source {
        Source::MeasuredModel => "measured model",
        Source::Fixed => "fixed",
        Source::Assumed => "assumed",
        Source::Unmeasured => "unmeasured",
    }
}

/// The budgets the policy runs under, each with its value and where it comes from; the memory and fuel budgets also say
/// whether each VM's figure fits.
fn budget_lines(report: &BudgetReport) -> String {
    let limits = &report.limits;
    let bytes = |limit: EffectiveLimit<u64>| {
        format!(
            "{} ({})",
            LimitValue::Bytes(limit.value),
            origin_word(limit.origin)
        )
    };
    let memory_fits = fits_words([
        ("decoder", report.decoder.fits_memory),
        ("verifier", report.verifier.fits_memory),
        ("encoder", report.encoder.fits_memory),
    ]);
    let fuel_fits = fits_words([
        ("decoder", report.decoder.fits_fuel),
        ("verifier", report.verifier.fits_fuel),
        ("encoder", report.encoder.fits_fuel),
    ]);
    let time = limits.max_time_ms;
    format!(
        "  max_input_bytes   {}\n  max_ir_bytes      {}\n  max_output_bytes  {}\n  max_memory        {} per VM ({}; {memory_fits})\n  max_fuel          {} per VM ({}; {fuel_fits})\n  max_time          {} per attempt ({})",
        bytes(limits.max_input_bytes),
        bytes(limits.max_ir_bytes),
        bytes(limits.max_output_bytes),
        LimitValue::Bytes(limits.max_memory.value),
        origin_word(limits.max_memory.origin),
        LimitValue::Fuel(limits.max_fuel.value),
        origin_word(limits.max_fuel.origin),
        LimitValue::Milliseconds(time.value),
        origin_word(time.origin),
    )
}

/// One line per figure over its budget: the key to raise and the size it must reach.
fn shortfall_lines(report: &BudgetReport) -> String {
    report
        .shortfalls
        .iter()
        .map(|shortfall| {
            format!(
                "  needs {} >= {}",
                shortfall.key,
                value_text(shortfall.needed, shortfall.unit)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `policy` or `default`: where a budget's value comes from.
fn origin_word(origin: Origin) -> &'static str {
    match origin {
        Origin::Policy => "policy",
        Origin::Default => "default",
    }
}

/// Each VM's fit in plain words: `decoder fits, verifier fits, encoder does not fit`.
fn fits_words(vms: [(&str, Fit); 3]) -> String {
    vms.into_iter()
        .map(|(name, fit)| match fit {
            Fit::Fits => format!("{name} fits"),
            Fit::DoesNotFit => format!("{name} does not fit"),
            Fit::Unknown => format!("{name} unknown"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Prints a failure on standard error and returns its status.
fn fail(streams: &mut Streams<'_>, env: Env, failure: Failure) -> u8 {
    say(
        streams.stderr,
        &env.style(streams.terminal.stderr).error(failure.text()),
    );
    failure.status()
}
