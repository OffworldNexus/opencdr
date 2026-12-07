//! The help text (design §7): the overview, and each command's help, both documents. A command's help is built from the
//! command's own metadata (its about, its usage line, and each argument with its help text and possible values), so every
//! part is a block the renderer lays out for the stream's width: prose wraps, the arguments are aligned pairs, and a
//! command line is copied as it is. `disarm -h` and `help disarm` are one route: `topic`.

use clap::{Arg, Command};

use crate::args::{Shell, Verbosity, usage};
use crate::cli::{self, ABOUT, BUDGET_EXAMPLES, DISARM_EXAMPLES};
use crate::exit::{Failure, TABLE as EXITS};
use crate::render::{Block, Doc, LEGEND, Role, Table, Text};

/// The failure of `opencdr` with no command: the error line, then the overview, both on standard error.
#[must_use]
pub(crate) fn no_command() -> Failure {
    Failure::usage(usage("no command given")).with_detail(overview())
}

/// The document of `opencdr help` with no topic, of `opencdr --help` and of the root's `-h`.
#[must_use]
pub(crate) fn overview() -> Doc {
    let examples: Vec<&'static str> = DISARM_EXAMPLES
        .iter()
        .chain(BUDGET_EXAMPLES.iter())
        .copied()
        .collect();
    let policy = cli::policy_args();
    [
        Block::Line(Text::plain("opencdr: ").then(Role::Text, ABOUT)),
        blank(),
        section("usage:", Block::Code(usage_lines())),
        blank(),
        section("examples:", Block::Code(example_lines(&examples))),
        blank(),
        section("exit status:", exit_table()),
        blank(),
        section("environment:", environment()),
        blank(),
        section("colours:", colours()),
        blank(),
        section(
            "policy flags (the same keys in policy.toml and in every binding):",
            arguments(policy.iter()),
        ),
    ]
    .into_iter()
    .fold(Doc::default(), |doc, block| {
        doc.with(Verbosity::Quiet, block)
    })
}

/// The commands `opencdr help` names as topics: every subcommand of the command tree but `help` itself.
#[must_use]
pub(crate) fn topics() -> Vec<String> {
    cli::root()
        .get_subcommands()
        .map(|command| command.get_name().to_owned())
        .filter(|name| name != "help")
        .collect()
}

/// The document of one topic, `None` for a name that is not a topic.
#[must_use]
pub(crate) fn topic(name: &str) -> Option<Doc> {
    if !topics().iter().any(|topic| topic == name) {
        return None;
    }
    let mut root: Command = cli::root();
    root.build();
    let command = root.find_subcommand(name)?;
    Some(command_doc(command, examples_of(name)))
}

/// A command's help: its about, its usage line, one section per group of its arguments, then its examples.
fn command_doc(command: &Command, examples: Option<&'static [&'static str]>) -> Doc {
    let mut blocks = vec![
        Block::Line(Text::plain(about(command))),
        blank(),
        section(
            "Usage:",
            Block::Code(vec![Text::plain(usage_line(command))]),
        ),
    ];
    for (heading, args) in argument_groups(command) {
        blocks.push(blank());
        blocks.push(section(heading, arguments(args.into_iter())));
    }
    if let Some(lines) = examples {
        blocks.push(blank());
        blocks.push(section("examples:", Block::Code(example_lines(lines))));
    }
    blocks.into_iter().fold(Doc::default(), |doc, block| {
        doc.with(Verbosity::Quiet, block)
    })
}

/// The example command lines of a topic, when it has some.
fn examples_of(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "disarm" => Some(DISARM_EXAMPLES.as_slice()),
        "budget" => Some(BUDGET_EXAMPLES.as_slice()),
        _ => None,
    }
}

/// The about of a command: its long about when it has one.
fn about(command: &Command) -> String {
    command
        .get_long_about()
        .or_else(|| command.get_about())
        .map(ToString::to_string)
        .unwrap_or_default()
}

/// The usage line of a command, as clap writes it, without the `Usage:` its heading carries.
fn usage_line(command: &Command) -> String {
    let usage = command.clone().render_usage().to_string();
    usage
        .strip_prefix("Usage: ")
        .unwrap_or(usage.as_str())
        .trim_end()
        .to_owned()
}

/// The argument groups of a command, positional arguments first, then the options and each custom heading in the order
/// the command declares them.
fn argument_groups(command: &Command) -> Vec<(String, Vec<&Arg>)> {
    let mut groups: Vec<(String, Vec<&Arg>)> = Vec::new();
    for arg in command.get_arguments().filter(|arg| !arg.is_hide_set()) {
        let heading = heading_of(arg);
        match groups.iter_mut().find(|group| group.0 == heading) {
            Some(group) => group.1.push(arg),
            None => groups.push((heading, vec![arg])),
        }
    }
    groups.sort_by_key(|(heading, _)| heading.as_str() != "Arguments:");
    groups
}

/// The heading an argument is listed under: its custom help heading, `Options` for an option, `Arguments` for a
/// positional.
fn heading_of(arg: &Arg) -> String {
    if arg.is_positional() {
        return "Arguments:".to_owned();
    }
    match arg.get_help_heading() {
        Some(heading) => [heading, ":"].concat(),
        None => "Options:".to_owned(),
    }
}

/// Arguments as pairs: each one's spelling in the code role, then its help.
fn arguments<'a>(args: impl Iterator<Item = &'a Arg>) -> Block {
    Block::Pairs(
        args.map(|arg| {
            (
                Text::of(Role::Code, spelling(arg)),
                Text::plain(description(arg)),
            )
        })
        .collect(),
    )
}

/// An argument as it is typed: `[INPUT]...` or `<KIND>` for a positional, `-o <FILE>` and `--lossless[=<true|false>]`
/// for an option.
fn spelling(arg: &Arg) -> String {
    let value = arg
        .get_value_names()
        .and_then(|names| names.first())
        .map_or_else(|| arg.get_id().as_str().to_uppercase(), ToString::to_string);
    let range = arg.get_num_args();
    if arg.is_positional() {
        let (open, close) = if arg.is_required_set() {
            ("<", ">")
        } else {
            ("[", "]")
        };
        let more = if range.is_some_and(|range| range.max_values() > 1) {
            "..."
        } else {
            ""
        };
        return [open, value.as_str(), close, more].concat();
    }
    let mut names: Vec<String> = Vec::new();
    if let Some(short) = arg.get_short() {
        names.push(String::from_iter(['-', short]));
    }
    if let Some(long) = arg.get_long() {
        names.push(["--", long].concat());
    }
    let mut spelled = names.join(", ");
    if range.is_some_and(|range| range.max_values() > 0) {
        if range.is_some_and(|range| range.min_values() == 0) {
            spelled.push_str(&["[=<", value.as_str(), ">]"].concat());
        } else {
            spelled.push_str(&[" <", value.as_str(), ">"].concat());
        }
    }
    spelled
}

/// An argument's help, with its possible values named after it.
fn description(arg: &Arg) -> String {
    let mut text = arg.get_help().map(ToString::to_string).unwrap_or_default();
    let values: Vec<String> = arg
        .get_possible_values()
        .iter()
        .filter(|value| !value.is_hide_set())
        .map(|value| value.get_name().to_owned())
        .collect();
    if !values.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(&["[possible values: ", values.join(", ").as_str(), "]"].concat());
    }
    text
}

/// The usage lines: each form of the command line, as a command to copy.
fn usage_lines() -> Vec<Text> {
    let topics = topics().join("|");
    let completions = Shell::names().replace(", ", "|");
    vec![
        Text::plain("opencdr disarm [INPUT|-] [-o OUTPUT|-] [POLICY FLAGS] [--or POLICY FLAGS]..."),
        Text::plain(
            "opencdr disarm [INPUT|-] [-o OUTPUT|-] --policy FILE [FLAGS OVERRIDING THE FILE]",
        ),
        Text::plain("opencdr budget image WxH [POLICY FLAGS] [--policy FILE]"),
        Text::plain(["opencdr help [", topics.as_str(), "]"].concat()),
        Text::plain(["opencdr completions ", completions.as_str()].concat()),
        Text::plain("opencdr --version"),
    ]
}

/// The example command lines, one per line, as commands to copy.
fn example_lines(lines: &[&'static str]) -> Vec<Text> {
    lines.iter().map(|line| Text::plain(*line)).collect()
}

/// The exit statuses: each status in its number's role, and what it means.
fn exit_table() -> Block {
    let rows = EXITS
        .iter()
        .map(|(status, meaning)| {
            vec![
                Text::of(Role::Number, status.to_string()),
                Text::plain(*meaning),
            ]
        })
        .collect();
    Block::Table(Table::new(rows))
}

/// The environment variables the colour decision reads, in the order the decision takes them (design §3).
fn environment() -> Block {
    Block::Pairs(vec![
        (
            Text::of(Role::Code, "NO_COLOR"),
            Text::plain("no colour, when set to a value that is not empty"),
        ),
        (
            Text::of(Role::Code, "CLICOLOR_FORCE"),
            Text::plain(
                "colour on a terminal, when set to a value other than 0 and NO_COLOR is not set",
            ),
        ),
        (
            Text::of(Role::Code, "CLICOLOR"),
            Text::plain("no colour on a terminal, when set to 0"),
        ),
        (
            Text::of(Role::Code, "TERM=dumb"),
            Text::plain("no colour on a terminal"),
        ),
    ])
}

/// The palette, each word in its own style with how it looks, then the `--color` choice that overrides it.
fn colours() -> Block {
    let mut pairs: Vec<(Text, Text)> = LEGEND
        .iter()
        .map(|(role, word, how)| (Text::of(*role, *word), Text::plain(*how)))
        .collect();
    pairs.push((
        Text::of(Role::Code, "--color WHEN"),
        Text::plain(
            "auto (the default), always or never; always and never override the variables; a pipe is coloured only by always",
        ),
    ));
    Block::Pairs(pairs)
}

/// A heading and the block under it, printed at every verbosity.
fn section(heading: impl Into<Text>, block: Block) -> Block {
    Block::Section(heading.into(), Doc::default().with(Verbosity::Quiet, block))
}

/// An empty line: the gap between two parts of a document.
fn blank() -> Block {
    Block::Line(Text::default())
}
