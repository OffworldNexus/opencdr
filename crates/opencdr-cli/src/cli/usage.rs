//! A clap error as the CLI's usage message. Clap's own message is never printed: it echoes the words typed, and it can
//! carry any of them. The message here is built only from fixed wording, from the names of the command's own options and
//! subcommands, and from a word the developer typed only through `shown` (short printable ASCII, otherwise not named).
//! An error this module has no wording for is the constant `invalid command line`, with the valid options.

use clap::error::{ContextKind, ContextValue, Error, ErrorKind};
use clap::{Arg, Command};
use opencdr::key;

use super::{named, takes_value_arg};
use crate::args::{ONE_INPUT, ONE_INPUT_CHANGE, budget_shape, shown, usage};
use crate::render::{ColorChoice, Label, Message, Role, Row, Text};

/// The usage message of a clap error. `root` is the whole command; `words` are the arguments the developer typed.
pub(crate) fn describe(error: &Error, root: &Command, words: &[String]) -> Message {
    let verb = verb_of(root, words);
    let scope = verb
        .and_then(|name| root.find_subcommand(name))
        .unwrap_or(root);
    match error.kind() {
        ErrorKind::UnknownArgument => {
            let token = flag_token(error, words);
            unknown_argument(root, scope, words, verb, token)
        }
        ErrorKind::InvalidSubcommand => unknown_command(error, root, words),
        ErrorKind::MissingRequiredArgument if verb == Some("budget") => usage(budget_shape()),
        ErrorKind::InvalidValue if flag_token(error, words).as_deref() == Some("--color") => {
            colour_value()
        }
        ErrorKind::InvalidValue
        | ErrorKind::NoEquals
        | ErrorKind::ValueValidation
        | ErrorKind::TooManyValues
        | ErrorKind::TooFewValues
        | ErrorKind::WrongNumberOfValues
        | ErrorKind::ArgumentConflict => flag_token(error, words)
            .and_then(|token| flag_named(&token, scope))
            .unwrap_or_else(|| invalid(scope)),
        _ => invalid(scope),
    }
}

/// `--color` given a value it does not take: the three values it does.
fn colour_value() -> Message {
    usage("--color takes one of three values")
        .row(Label::VALID, Text::plain(ColorChoice::NAMES.join(", ")))
}

/// An option the command does not take, after the reason that fits it: a flag typed before its command, a value given
/// to a flag that takes none (or none given to one that takes one), or a flag that is not an option at all.
fn unknown_argument(
    root: &Command,
    scope: &Command,
    words: &[String],
    verb: Option<&str>,
    token: Option<String>,
) -> Message {
    let Some(token) = token else {
        return invalid(scope);
    };
    if !token.starts_with('-') {
        return unexpected(verb, scope, &token);
    }
    if let Some(message) = typed_before_command(root, words, &token) {
        return message;
    }
    if let Some(message) = flag_named(&token, scope) {
        return message;
    }
    if verb.is_none() && version_given(words) {
        return version_takes_nothing();
    }
    unknown_option(&token, scope)
}

/// A word that is not an option, where the command takes none: the rule of that command.
fn unexpected(verb: Option<&str>, scope: &Command, token: &str) -> Message {
    match verb {
        Some("budget") => usage(Text::plain("unexpected argument ").and(shown(token)))
            .say(Text::plain(budget_shape())),
        Some("help") => usage("help takes one topic: opencdr help disarm"),
        Some("completions") => usage(Text::plain("unexpected argument ").and(shown(token))).say(
            Text::plain("completions takes one shell: opencdr completions bash"),
        ),
        Some("disarm") => usage(ONE_INPUT).say(Text::plain(ONE_INPUT_CHANGE)),
        _ => invalid(scope),
    }
}

/// A flag that is an option of the command, given a value it does not take (or without the value it takes). The flag is
/// one the command names, so its text is safe to print as it is.
fn flag_named(token: &str, scope: &Command) -> Option<Message> {
    let arg = scope.get_arguments().find(|arg| named(arg, token))?;
    Some(if takes_value_arg(arg) {
        let message = usage([token, " needs a value"].concat());
        match valid_values(arg) {
            Some(values) => message.row(Label::VALID, Text::plain(values)),
            None => message,
        }
    } else {
        usage([token, " takes no value"].concat())
    })
}

/// A flag typed before the command name that it belongs to: the command (or commands) that take it, named. The flag is
/// one an option of some command names, so its text is safe to print as it is.
fn typed_before_command(root: &Command, words: &[String], token: &str) -> Option<Message> {
    let typed_at = words.iter().position(|word| flag_part(word) == token)?;
    let command_at = words
        .iter()
        .position(|word| root.find_subcommand(word).is_some())
        .unwrap_or(words.len());
    if typed_at >= command_at {
        return None;
    }
    let owners: Vec<&str> = root
        .get_subcommands()
        .filter(|command| {
            command
                .get_arguments()
                .any(|arg| !arg.is_hide_set() && named(arg, token))
        })
        .map(Command::get_name)
        .collect();
    if owners.is_empty() {
        return None;
    }
    let owned = listed(&owners);
    Some(
        usage(["unknown option ", token].concat()).say(Text::plain(
            [
                token,
                " is an option of ",
                owned.as_str(),
                ": write it after the command name",
            ]
            .concat(),
        )),
    )
}

/// An option the command does not take: the name, the nearest policy flag when one is close (never the flag itself),
/// the change, and every option the command takes.
fn unknown_option(token: &str, scope: &Command) -> Message {
    let mut message = usage(Text::plain("unknown option ").and(shown(token)));
    if let Some(known) = key::nearest_long(token.trim_start_matches('-'))
        && key::flag(known) != token
    {
        let flag = key::flag(known);
        message = message.hint(Text::plain(["did you mean ", flag.as_str(), "?"].concat()));
    }
    message = message.row(Label::CHANGE, Text::plain(change_of(scope)));
    valid_options(message, scope)
}

/// The change that names the help of the command an unknown option belongs to.
fn change_of(scope: &Command) -> String {
    if scope.get_name() == "opencdr" {
        "run opencdr help for the commands".to_owned()
    } else {
        ["run opencdr help ", scope.get_name(), " for its options"].concat()
    }
}

fn unknown_command(error: &Error, root: &Command, words: &[String]) -> Message {
    if verb_of(root, words).is_none() && version_given(words) {
        return version_takes_nothing();
    }
    let name = context(error, ContextKind::InvalidSubcommand).unwrap_or_default();
    let mut message = usage(Text::plain("unknown command ").and(shown(&name)));
    if let Some(ContextValue::Strings(names)) = error.get(ContextKind::SuggestedSubcommand)
        && let Some(first) = names.first()
    {
        message = message.hint(Text::plain(["did you mean ", first.as_str(), "?"].concat()));
    }
    let items = root
        .get_subcommands()
        .map(|command| Row::new(None, Text::plain(command.get_name().to_owned())))
        .collect();
    message.nested(Text::of(Role::Key, "valid commands:"), items)
}

/// Any error this module has no wording for: the constant line, and the command's valid options.
fn invalid(scope: &Command) -> Message {
    valid_options(usage("invalid command line"), scope)
}

/// The command's options, listed under `valid options:`, one row each.
fn valid_options(message: Message, scope: &Command) -> Message {
    let items = scope
        .get_arguments()
        .filter(|arg| !arg.is_positional() && !arg.is_hide_set())
        .map(|arg| Row::new(None, Text::plain(option_line(arg))))
        .collect();
    message.nested(Text::of(Role::Key, "valid options:"), items)
}

/// The valid values a policy flag takes, from the policy's own table (`key::HELP`), for the `needs a value` row.
fn valid_values(arg: &Arg) -> Option<String> {
    let known = arg.get_long().and_then(key::from_long)?;
    key::HELP
        .iter()
        .find(|(name, _, _)| *name == known)
        .map(|(_, values, _)| (*values).to_owned())
}

/// The first word a command takes: the first word of the line that names a subcommand, if any.
pub(super) fn verb_of<'a>(root: &Command, words: &'a [String]) -> Option<&'a str> {
    words
        .iter()
        .map(String::as_str)
        .find(|word| root.find_subcommand(word).is_some())
}

fn version_given(words: &[String]) -> bool {
    words.iter().any(|word| word == "-V" || word == "--version")
}

fn version_takes_nothing() -> Message {
    usage("--version takes no arguments")
}

/// The option an error names. Clap names a short flag it cannot read as a bare `-`; then the developer's own word (the
/// one with an `=`, which is how such a flag fails) names it.
fn flag_token(error: &Error, words: &[String]) -> Option<String> {
    let text = context(error, ContextKind::InvalidArg)?;
    let part = flag_part(&text);
    if !part.is_empty() && part != "-" {
        return Some(part.to_owned());
    }
    words
        .iter()
        .map(String::as_str)
        .filter(|word| word.starts_with('-') && *word != "--" && word.contains('='))
        .map(|word| flag_part(word).to_owned())
        .next()
}

/// The flag part of a word: everything before `=`, or before the space that starts a value placeholder.
fn flag_part(word: &str) -> &str {
    word.split(['=', ' ']).next().unwrap_or_default()
}

/// Every option of a command, one line each: its short and long names, then its value's name when it takes one.
fn option_line(arg: &Arg) -> String {
    let mut names = Vec::new();
    if let Some(short) = arg.get_short() {
        names.push(String::from_iter(['-', short]));
    }
    if let Some(long) = arg.get_long() {
        names.push(["--", long].concat());
    }
    let mut line = names.join(", ");
    let optional = arg
        .get_num_args()
        .is_some_and(|range| range.min_values() == 0);
    if let Some(value) = arg.get_value_names().and_then(|values| values.first()) {
        let value = value.to_string();
        // An optional value is written as the help writes it: `--lossless[=<true|false>]`.
        if optional {
            line.push_str(&["[=<", value.as_str(), ">]"].concat());
        } else {
            line.push_str(&[" ", value.as_str()].concat());
        }
    }
    line
}

/// Names joined for a sentence: `a`, `a and b`, `a, b and c`.
fn listed(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => [rest.join(", ").as_str(), " and ", *last].concat(),
        None => String::new(),
    }
}

/// The text a clap error carries for `kind`, when it carries one.
fn context(error: &Error, kind: ContextKind) -> Option<String> {
    match error.get(kind) {
        Some(ContextValue::String(text)) => Some(text.clone()),
        _ => None,
    }
}
