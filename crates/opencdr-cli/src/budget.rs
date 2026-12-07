//! `opencdr budget image WxH`: the rows of a PNG of that size under the policy, and the budgets the policy runs under.
//! Every figure is the policy's own: the model supplies the rows (`opencdr_policy::resource::png_budget`), the policy
//! the budgets (`resolved_limits`), and this module only prints them.

use opencdr::resource::{Figure, png_budget};
use opencdr::{LimitValue, Limits, parse_dimensions};

use crate::args::{Budget, usage};
use crate::disarm::say;
use crate::exit::{Failure, INTERNAL};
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
    let limits = policy.resolved_limits();
    let Ok(rows) = png_budget(&limits, size) else {
        let rejected = opencdr::Rejected::new(opencdr::Code::InternalError);
        say(
            streams.stderr,
            &env.style(streams.terminal.stderr).error(&rejected.render()),
        );
        return INTERNAL;
    };
    let mut text = format!(
        "budget: image {}x{}, PNG; worst case: interlaced, 8 bytes per pixel, input at its cap\n",
        size.0, size.1
    );
    for row in rows {
        text.push_str(&format!("  {:<19}{}\n", row.label, figure(row.figure)));
    }
    text.push_str("budgets (the policy's own value, else the default):\n");
    text.push_str(&budget_lines(&limits));
    say(streams.stdout, text.trim_end());
    0
}

/// One figure as its text.
fn figure(figure: Figure) -> String {
    figure.to_string()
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
