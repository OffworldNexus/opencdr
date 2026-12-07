//! The matches clap read, as the commands the CLI runs.
//!
//! The alternatives of `disarm` come from one parse, not from a split of the arguments: `--or` is a flag that takes no
//! value, but it is an `Append` argument, so clap records its position as an occurrence (`ArgMatches::indices_of`), and
//! so does every policy flag. A policy flag belongs to the alternative of the last `--or` before its position; a `--name`
//! is a policy flag, so it belongs to the alternative it sits in. Positions only need their order, which clap keeps.

use clap::ArgMatches;
use opencdr::key;

use crate::args::{
    Budget, Command, Disarm, Group, ONE_INPUT, ONE_INPUT_CHANGE, Shell, Verbosity, budget_shape,
    shown, usage,
};
use crate::exit::Failure;
use crate::help;
use crate::render::{Label, Message, Text};

/// The command the matches of the root parser name.
pub(crate) fn command(matches: &ArgMatches) -> Result<Command, Failure> {
    if flag(matches, "help") {
        return Ok(Command::Print(help::overview()));
    }
    if flag(matches, "version") {
        return Ok(Command::Version);
    }
    match matches.subcommand() {
        Some(("disarm", sub)) => Ok(Command::Disarm(disarm(sub)?)),
        Some(("budget", sub)) => Ok(Command::Budget(budget(sub)?)),
        Some(("help", sub)) => Ok(help_topic(sub)?),
        Some(("completions", sub)) => Ok(completions(sub)?),
        _ => Err(help::no_command()),
    }
}

fn disarm(matches: &ArgMatches) -> Result<Disarm, Message> {
    let mut input = values(matches, "input");
    if input.len() > 1 {
        return Err(usage(ONE_INPUT).say(Text::plain(ONE_INPUT_CHANGE)));
    }
    if values(matches, "or").iter().any(|value| !value.is_empty()) {
        return Err(usage("--or takes no value").row(
            Label::CHANGE,
            Text::plain("write --or on its own, then the next alternative's flags"),
        ));
    }
    Ok(Disarm {
        input: input.pop(),
        output: values(matches, "output").pop(),
        groups: groups(matches, &occurrences(matches, "or"))?,
        policy_file: values(matches, "policy").pop(),
        force: flag(matches, "force"),
        verbosity: verbosity(matches),
    })
}

fn budget(matches: &ArgMatches) -> Result<Budget, Message> {
    let (Some(kind), Some(size)) = (text(matches, "budget_kind"), text(matches, "budget_size"))
    else {
        return Err(usage(budget_shape()));
    };
    if kind != "image" {
        return Err(
            usage("budget takes a kind").row(Label::valid_of("kinds"), Text::plain("image"))
        );
    }
    Ok(Budget {
        size,
        group: Group {
            pairs: key_pairs(matches)?
                .into_iter()
                .map(|(_, name, value)| (name, value))
                .collect(),
        },
        policy_file: values(matches, "policy").pop(),
    })
}

fn help_topic(matches: &ArgMatches) -> Result<Command, Message> {
    let Some(topic) = text(matches, "topic") else {
        return Ok(Command::Print(help::overview()));
    };
    help::topic(&topic).map(Command::Print).ok_or_else(|| {
        usage(Text::plain("no help topic ").and(shown(&topic))).row(
            Label::valid_of("topics"),
            Text::plain(help::topics().join(", ")),
        )
    })
}

fn completions(matches: &ArgMatches) -> Result<Command, Message> {
    let Some(name) = text(matches, "shell") else {
        return Err(usage("completions takes a shell")
            .row(Label::valid_of("shells"), Text::plain(Shell::names())));
    };
    Shell::from_name(&name)
        .map(Command::Completions)
        .ok_or_else(|| {
            usage(Text::plain("no shell ").and(shown(&name)))
                .row(Label::valid_of("shells"), Text::plain(Shell::names()))
        })
}

/// The alternatives of a `disarm`: one group before the first `--or`, one per `--or` after it. Every policy flag goes
/// to the group of the last `--or` before its position.
fn groups(matches: &ArgMatches, or: &[usize]) -> Result<Vec<Group>, Message> {
    let mut groups = vec![Group::default(); or.len().saturating_add(1)];
    for (at, name, value) in key_pairs(matches)? {
        let alternative = or.iter().filter(|&&marker| marker < at).count();
        if let Some(group) = groups.get_mut(alternative) {
            group.pairs.push((name, value));
        }
    }
    Ok(groups)
}

/// Every policy flag's occurrence as `(position, key, text value)`, in the order the developer typed them. A key whose
/// positions and values do not pair up is a usage error, never a dropped flag.
fn key_pairs(matches: &ArgMatches) -> Result<Vec<(usize, String, String)>, Message> {
    let mut pairs = Vec::new();
    for known in key::ALL.iter().copied() {
        let positions = occurrences(matches, known);
        let given = values(matches, known);
        if positions.len() != given.len() {
            return Err(usage("invalid command line"));
        }
        pairs.extend(
            positions
                .into_iter()
                .zip(given)
                .map(|(at, value)| (at, known.to_owned(), value)),
        );
    }
    pairs.sort_by_key(|(at, _, _)| *at);
    Ok(pairs)
}

/// `--quiet` and `--verbose` override each other, so at most one is set; neither is the default notes.
fn verbosity(matches: &ArgMatches) -> Verbosity {
    if flag(matches, "quiet") {
        Verbosity::Quiet
    } else if flag(matches, "verbose") {
        Verbosity::Verbose
    } else {
        Verbosity::Normal
    }
}

fn flag(matches: &ArgMatches, id: &str) -> bool {
    matches.get_flag(id)
}

fn text(matches: &ArgMatches, id: &str) -> Option<String> {
    matches.get_one::<String>(id).cloned()
}

fn values(matches: &ArgMatches, id: &str) -> Vec<String> {
    matches
        .get_many::<String>(id)
        .map(|values| values.cloned().collect())
        .unwrap_or_default()
}

fn occurrences(matches: &ArgMatches, id: &str) -> Vec<usize> {
    matches
        .indices_of(id)
        .map(|indices| indices.collect())
        .unwrap_or_default()
}
