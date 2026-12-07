//! `opencdr budget image WxH`: the rows of a PNG of that size under the policy, and the budgets the policy runs under.
//! Every figure is the policy's own: the model supplies the rows (`opencdr_policy::resource::png_budget`), the policy the
//! budgets (`resolved_limits`), and this module only lays them out as one table.

use opencdr::resource::{Figure, Row, png_budget};
use opencdr::{Code, LimitValue, Limits, Rejected, parse_dimensions};

use crate::args::{Budget, Verbosity, usage};
use crate::cli::BUDGET_EXAMPLE;
use crate::exit::Failure;
use crate::policies;
use crate::render::{Block, Doc, Label, Role, Sink, Stream, Table, Text};

/// Runs `budget image` and returns the exit status.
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
    let limits = policy.resolved_limits();
    let Ok(rows) = png_budget(&limits, size) else {
        return sink.fail(Failure::rejected(&Rejected::new(Code::InternalError)));
    };
    sink.doc(Stream::Stdout, &budget_doc(size, &rows, &limits));
    0
}

/// The document of a budget: its headline, then one table with the figure rows, a `budgets` row, and the limits.
fn budget_doc(size: (u32, u32), rows: &[Row], limits: &Limits) -> Doc {
    let mut table = figure_rows(rows);
    table.push(vec![Text::default(), Text::default()]);
    table.push(vec![
        Text::of(Role::Key, "budgets"),
        Text::plain("the policy's own value, else the default"),
    ]);
    table.extend(
        limits_pairs(limits)
            .into_iter()
            .map(|(key, value)| vec![key, value]),
    );
    Doc::default()
        .with(Verbosity::Quiet, Block::Line(headline(size)))
        .with(Verbosity::Quiet, Block::Table(Table::new(table)))
}

/// The first line: the image's size and the worst case the figures are for.
fn headline((width, height): (u32, u32)) -> Text {
    let size = [width.to_string(), "x".to_owned(), height.to_string()].concat();
    Text::plain("budget: image ").then(Role::Number, size).then(
        Role::Text,
        ", PNG; worst case: interlaced, 8 bytes per pixel, input at its cap",
    )
}

/// The figure rows of the resource model, each as its name then its figure. The one place that reads `png_budget`'s rows.
fn figure_rows(rows: &[Row]) -> Vec<Vec<Text>> {
    rows.iter()
        .map(|row| vec![Text::plain(row.label), figure(row.figure)])
        .collect()
}

/// One figure as its text: a number in the number role, a figure that is not measured dimmed.
fn figure(figure: Figure) -> Text {
    match figure {
        Figure::Bytes(bytes) => Text::of(Role::Number, LimitValue::Bytes(bytes).to_string()),
        Figure::Units(units) => Text::of(Role::Number, LimitValue::Fuel(units).to_string()),
        Figure::Ceiling(bytes) => Text::plain("ceiling ")
            .then(Role::Number, LimitValue::Bytes(bytes).to_string())
            .then(Role::Hint, " (not measured)"),
        Figure::Unmeasured => Text::of(Role::Hint, "unmeasured"),
        Figure::DependsOnInput => Text::plain("depends on the input size"),
    }
}

/// The limits of a resolved policy, each with its value in its unit: the list `budget` prints, and the list `-v` will
/// print. `resolved_limits` gives every budget a value, so each limit is printed in full.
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
