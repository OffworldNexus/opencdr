//! `opencdr budget image WxH`: the figures the resource model gives a PNG of that size under the policy, and the budgets the
//! policy runs under, each with where its value comes from (the policy's own, or the generated default). Every figure is the
//! model's (`opencdr_policy::resource::png_budget_report`) and this module only prints them. The text is a throwaway
//! rendering until the typed output layer lands.

use opencdr::resource::{BudgetReport, Figure, Origin, PngInput, Source, Unit, png_budget_report};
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
    say(streams.stdout, text.trim_end());
    0
}

/// One figure as its text: its value in its unit, or `unmeasured` while its constant has no measurement.
fn figure_text(figure: Figure) -> String {
    match (figure.source, figure.unit) {
        (Source::Unmeasured, _) => "unmeasured".to_owned(),
        (_, Unit::Bytes) => LimitValue::Bytes(figure.value).to_string(),
        (_, Unit::FuelUnits) => LimitValue::Fuel(figure.value).to_string(),
    }
}

/// The budgets the policy runs under, each with its value and where it comes from; the memory and fuel budgets also say
/// whether each VM's figure fits.
fn budget_lines(report: &BudgetReport) -> String {
    let limits = &report.limits;
    let bytes = |limit: opencdr::resource::EffectiveLimit<u64>| {
        format!(
            "{} ({})",
            LimitValue::Bytes(limit.value),
            origin_word(limit.origin)
        )
    };
    let memory_fits = fits_words(
        report.decoder.fits_memory,
        report.verifier.fits_memory,
        report.encoder.fits_memory,
    );
    let fuel_fits = fits_words(
        report.decoder.fits_fuel,
        report.verifier.fits_fuel,
        report.encoder.fits_fuel,
    );
    let time = limits.max_time;
    let time_millis = u64::try_from(time.value.as_millis()).unwrap_or(u64::MAX);
    format!(
        "  max_input_bytes   {}\n  max_ir_bytes      {}\n  max_output_bytes  {}\n  max_memory        {} per VM ({}; {memory_fits})\n  max_fuel          {} per VM ({}; {fuel_fits})\n  max_time          {} per attempt ({})",
        bytes(limits.max_input_bytes),
        bytes(limits.max_ir_bytes),
        bytes(limits.max_output_bytes),
        LimitValue::Bytes(limits.max_memory.value),
        origin_word(limits.max_memory.origin),
        LimitValue::Fuel(limits.max_fuel.value),
        origin_word(limits.max_fuel.origin),
        LimitValue::Milliseconds(time_millis),
        origin_word(time.origin),
    )
}

/// `policy` or `default`: where a budget's value comes from.
fn origin_word(origin: Origin) -> &'static str {
    match origin {
        Origin::Policy => "policy",
        Origin::Default => "default",
    }
}

/// Each VM's fit in plain words: `decoder fits, verifier fits, encoder does not fit`.
fn fits_words(decoder: Option<bool>, verifier: Option<bool>, encoder: Option<bool>) -> String {
    [
        ("decoder", decoder),
        ("verifier", verifier),
        ("encoder", encoder),
    ]
    .into_iter()
    .map(|(name, fit)| match fit {
        Some(true) => format!("{name} fits"),
        Some(false) => format!("{name} does not fit"),
        None => format!("{name} unknown"),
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
