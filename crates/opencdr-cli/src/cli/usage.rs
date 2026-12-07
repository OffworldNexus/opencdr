//! A clap error as the CLI's usage text. Clap's own message is never printed: it echoes the words typed, and it can carry
//! any of them. The text here is built only from fixed wording, from the names of the command's own options and
//! subcommands, and from a word the developer typed only through `shown` (short printable ASCII, otherwise not named).
//! An error this module has no wording for is the constant `invalid command line`, with the valid options.

use clap::error::{ContextKind, ContextValue, Error, ErrorKind};
use clap::{Arg, Command};
use opencdr::key;

use super::{named, takes_value_arg};
use crate::args::{shown, usage};

/// The usage text of a clap error. `root` is the whole command; `words` are the arguments the developer typed.
pub(crate) fn describe(error: &Error, root: &Command, words: &[String]) -> String {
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
        ErrorKind::MissingRequiredArgument if verb == Some("budget") => {
            usage("budget takes a kind and a size: opencdr budget image 4000x3000")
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

/// An option the command does not take, after the reason that fits it: a flag typed before its command, a value given
/// to a flag that takes none (or none given to one that takes one), or a flag that is not an option at all.
fn unknown_argument(
    root: &Command,
    scope: &Command,
    words: &[String],
    verb: Option<&str>,
    token: Option<String>,
) -> String {
    let Some(token) = token else {
        return invalid(scope);
    };
    if !token.starts_with('-') {
        return unexpected(verb, scope, &token);
    }
    if let Some(text) = typed_before_command(root, words, &token) {
        return text;
    }
    if let Some(text) = flag_named(&token, scope) {
        return text;
    }
    if verb.is_none() && version_given(words) {
        return version_takes_nothing();
    }
    unknown_option(&token, scope)
}

/// A word that is not an option, where the command takes none: the rule of that command.
fn unexpected(verb: Option<&str>, scope: &Command, token: &str) -> String {
    match verb {
        Some("budget") => usage(format!(
            "unexpected argument {}\n  budget takes a kind and a size: opencdr budget image 4000x3000",
            shown(token)
        )),
        Some("help") => usage("help takes one topic: opencdr help disarm"),
        Some("completions") => usage(format!(
            "unexpected argument {}\n  completions takes one shell: opencdr completions bash",
            shown(token)
        )),
        Some("disarm") => {
            usage("one input at most\n  name one file, or pipe the input to standard input")
        }
        _ => invalid(scope),
    }
}

/// A flag that is an option of the command, given a value it does not take (or without the value it takes).
fn flag_named(token: &str, scope: &Command) -> Option<String> {
    let arg = scope.get_arguments().find(|arg| named(arg, token))?;
    Some(if takes_value_arg(arg) {
        usage(format!("{token} needs a value{}", valid_values(arg)))
    } else {
        usage(format!("{token} takes no value"))
    })
}

/// A flag typed before the command name that it belongs to: the command (or commands) that take it, named.
fn typed_before_command(root: &Command, words: &[String], token: &str) -> Option<String> {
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
    Some(usage(format!(
        "unknown option {token}\n  {token} is an option of {}: write it after the command name",
        listed(&owners)
    )))
}

/// An option the command does not take: the name, the nearest policy flag when one is close (never the flag itself),
/// and every option the command takes.
fn unknown_option(token: &str, scope: &Command) -> String {
    let mut text = usage(format!("unknown option {}", shown(token)));
    if let Some(known) = key::nearest_long(token.trim_start_matches('-'))
        && key::flag(known) != token
    {
        text.push_str(&format!("\n  did you mean {}?", key::flag(known)));
    }
    push_valid_options(&mut text, scope);
    text
}

fn unknown_command(error: &Error, root: &Command, words: &[String]) -> String {
    if verb_of(root, words).is_none() && version_given(words) {
        return version_takes_nothing();
    }
    let name = context(error, ContextKind::InvalidSubcommand).unwrap_or_default();
    let mut text = usage(format!("unknown command {}", shown(&name)));
    if let Some(ContextValue::Strings(names)) = error.get(ContextKind::SuggestedSubcommand)
        && let Some(first) = names.first()
    {
        text.push_str(&format!("\n  did you mean {first}?"));
    }
    text.push_str("\n  valid commands:");
    for command in root.get_subcommands() {
        text.push_str(&format!("\n    {}", command.get_name()));
    }
    text
}

/// Any error this module has no wording for: the constant line, and the command's valid options.
fn invalid(scope: &Command) -> String {
    let mut text = usage("invalid command line");
    push_valid_options(&mut text, scope);
    text
}

fn push_valid_options(text: &mut String, scope: &Command) {
    text.push_str("\n  valid options:");
    for arg in scope
        .get_arguments()
        .filter(|arg| !arg.is_positional() && !arg.is_hide_set())
    {
        text.push_str(&format!("\n    {}", option_line(arg)));
    }
}

/// The valid values a policy flag takes, from the policy's own table (`key::HELP`), for the `needs a value` line.
fn valid_values(arg: &Arg) -> String {
    let Some(known) = arg.get_long().and_then(key::from_long) else {
        return String::new();
    };
    key::HELP
        .iter()
        .find(|(name, _, _)| *name == known)
        .map_or_else(String::new, |(_, values, _)| format!("\n  valid: {values}"))
}

/// The first word a command takes: the first word of the line that names a subcommand, if any.
fn verb_of<'a>(root: &Command, words: &'a [String]) -> Option<&'a str> {
    words
        .iter()
        .map(String::as_str)
        .find(|word| root.find_subcommand(word).is_some())
}

fn version_given(words: &[String]) -> bool {
    words.iter().any(|word| word == "-V" || word == "--version")
}

fn version_takes_nothing() -> String {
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
        names.push(format!("-{short}"));
    }
    if let Some(long) = arg.get_long() {
        names.push(format!("--{long}"));
    }
    let mut line = names.join(", ");
    if let Some(value) = arg.get_value_names().and_then(|values| values.first()) {
        line.push_str(&format!(" {value}"));
    }
    line
}

/// Names joined for a sentence: `a`, `a and b`, `a, b and c`.
fn listed(names: &[&str]) -> String {
    match names.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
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
