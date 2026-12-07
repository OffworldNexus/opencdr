//! `opencdr budget image WxH`: the figures the resource model gives a PNG of that size under the policy, and the budgets the
//! policy runs under. Every figure is the model's (`opencdr_policy::resource::png_budget_report`), the budgets the policy's
//! (`resolved_limits`), and this module only prints them. The text is a throwaway rendering until the typed output layer lands.

use opencdr::resource::{Figure, PngInput, Source, Unit, png_budget_report};
use opencdr::{LimitValue, Limits, parse_dimensions};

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
    text.push_str("budgets (the policy's own value, else the default):\n");
    text.push_str(&budget_lines(&policy.resolved_limits()));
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

/// The budgets the policy runs under, each with its value in its unit.
fn budget_lines(limits: &Limits) -> String {
    let bytes =
        |value: Option<u64>| value.map_or_else(String::new, |v| LimitValue::Bytes(v).to_string());
    let memory = bytes(limits.max_memory);
    let time = limits.max_time.map_or_else(String::new, |time| {
        LimitValue::Milliseconds(u64::try_from(time.as_millis()).unwrap_or(u64::MAX)).to_string()
    });
    let fuel = limits
        .max_fuel
        .map_or_else(String::new, |units| LimitValue::Fuel(units).to_string());
    format!(
        "  max_input_bytes   {}\n  max_ir_bytes      {}\n  max_output_bytes  {}\n  max_memory        {memory} per VM\n  max_fuel          {fuel} per VM\n  max_time          {time} per attempt",
        bytes(limits.max_input_bytes),
        bytes(limits.max_ir_bytes),
        bytes(limits.max_output_bytes),
    )
}

/// Prints a failure on standard error and returns its status.
fn fail(streams: &mut Streams<'_>, env: Env, failure: Failure) -> u8 {
    say(
        streams.stderr,
        &env.style(streams.terminal.stderr).error(failure.text()),
    );
    failure.status()
}
