//! The command line. clap reads the arguments against the command `command.rs` builds from the policy's key table;
//! `matches.rs` turns what it read into the commands the rest of the CLI runs, and `usage.rs` names what it refused.
//! Clap never prints and never exits: `try_get_matches_from_mut` returns its help and its errors as values, and no
//! error text is clap's own (its messages echo the words typed).

mod command;
mod complete;
mod matches;
mod usage;

use clap::error::ErrorKind;
use clap::{Arg, Command as ClapCommand};

use crate::args::{Command, usage};
use crate::exit::Failure;
use crate::help;
use crate::render::{ColorChoice, Doc, Label, Message, Text};

pub(crate) use command::{
    ABOUT, BUDGET_EXAMPLE, BUDGET_EXAMPLES, DISARM_EXAMPLES, color_arg, policy_args, root,
};
pub(crate) use complete::script;

/// Parses the arguments after the program name.
///
/// # Errors
///
/// The usage error for an unknown command, option, value or topic, or a missing one. With no arguments at all, the
/// `no command given` line and the overview (the caller prints both as a usage error).
pub(crate) fn parse(args: &[String]) -> Result<Command, Failure> {
    if args.is_empty() {
        return Err(help::no_command());
    }
    let mut root = root();
    let spelled = spell_lossless(args, &root)?;
    let argv = std::iter::once("opencdr".to_owned()).chain(spelled);
    match root.try_get_matches_from_mut(argv) {
        Ok(matches) => matches::command(&matches),
        Err(error) if error.kind() == ErrorKind::DisplayHelp => {
            Ok(Command::Print(help_of(args, &root)))
        }
        Err(error) => Err(Failure::usage(usage::describe(&error, &root, args))),
    }
}

/// The help a `-h` or `--help` asks for: the named command's help (the same document as `help COMMAND`), or the overview
/// when the line names no command.
fn help_of(words: &[String], root: &ClapCommand) -> Doc {
    usage::verb_of(root, words)
        .and_then(help::topic)
        .unwrap_or_else(help::overview)
}

/// The colour choice the words ask for. A usage error prints before the command is parsed, so this reads `--color` with
/// a parser of its own (never by hand). Clap stops at the first word it refuses, so a refused word (`disarm --bogus
/// --color never`) would hide the `--color` after it: the refused word is removed and the parse is run again, until the
/// line parses or the refused word cannot be found. Each round removes one word, so the loop ends. A missing or invalid
/// value is `auto`.
#[must_use]
pub(crate) fn color_choice(words: &[String]) -> ColorChoice {
    let mut words: Vec<String> = words.to_vec();
    for _ in 0..=words.len() {
        let argv = std::iter::once("opencdr".to_owned()).chain(words.iter().cloned());
        match colour_probe().try_get_matches_from_mut(argv) {
            Ok(matches) => {
                return matches
                    .get_one::<String>("color")
                    .and_then(|name| ColorChoice::from_name(name))
                    .unwrap_or_default();
            }
            Err(error) => {
                let Some(at) = refused_word(&error).and_then(|word| position_of(&words, &word))
                else {
                    return ColorChoice::Auto;
                };
                words.remove(at);
            }
        }
    }
    ColorChoice::Auto
}

/// The word clap refused, by its flag part (`--bogus=x` is `--bogus`), when the error names one.
fn refused_word(error: &clap::Error) -> Option<String> {
    match error.get(clap::error::ContextKind::InvalidArg) {
        Some(clap::error::ContextValue::String(text)) => {
            Some(text.split(['=', ' ']).next().unwrap_or_default().to_owned())
        }
        _ => None,
    }
}

/// The first word whose flag part is `word`.
fn position_of(words: &[String], word: &str) -> Option<usize> {
    words
        .iter()
        .position(|typed| typed.split(['=', ' ']).next() == Some(word))
}

/// The parser that reads only `--color`: the root's own global option, with help and version left out, so `-h` and `-V`
/// are refused words like any other (`color_choice` removes them).
fn colour_probe() -> ClapCommand {
    ClapCommand::new("opencdr")
        .disable_help_flag(true)
        .disable_version_flag(true)
        .arg(color_arg())
}

/// `--lossless` takes an optional value that only `=` attaches, but the value may be written as the next word. So
/// `--lossless true` and `--lossless false` are read as `--lossless=true` and `--lossless=false`. A next word that is
/// neither (and is not a flag) is refused by name: it would otherwise be taken as the input file. A word that a value
/// flag takes (`-o`, `--policy`, any key) is that flag's value, and is passed through untouched.
fn spell_lossless(words: &[String], root: &ClapCommand) -> Result<Vec<String>, Message> {
    let mut spelled = Vec::with_capacity(words.len());
    let mut rest = words.iter();
    while let Some(word) = rest.next() {
        if takes_value(root, word) {
            spelled.push(word.clone());
            if let Some(value) = rest.next() {
                spelled.push(value.clone());
            }
            continue;
        }
        if word != "--lossless" {
            spelled.push(word.clone());
            continue;
        }
        match rest.as_slice().first().map(String::as_str) {
            Some(value @ ("true" | "false")) => {
                spelled.push(["--lossless=", value].concat());
                rest.next();
            }
            Some(other) if !other.starts_with('-') => {
                return Err(usage("--lossless takes true or false").row(
                    Label::CHANGE,
                    Text::plain("write --lossless=true, or omit it"),
                ));
            }
            _ => spelled.push(word.clone()),
        }
    }
    Ok(spelled)
}

/// Whether `word` names an option of some command that takes a value (its values follow it as words).
fn takes_value(root: &ClapCommand, word: &str) -> bool {
    root.get_subcommands()
        .flat_map(ClapCommand::get_arguments)
        .any(|arg| named(arg, word) && takes_value_arg(arg))
}

/// Whether an option takes a value that must follow it (an optional value, or none, does not).
pub(super) fn takes_value_arg(arg: &Arg) -> bool {
    arg.get_num_args()
        .is_some_and(|range| range.min_values() > 0)
}

/// Whether an argument is spelled `word`: its `--long` or its `-s` short form.
pub(super) fn named(arg: &Arg, word: &str) -> bool {
    arg.get_long()
        .is_some_and(|long| word == ["--", long].concat())
        || arg
            .get_short()
            .is_some_and(|short| word == String::from_iter(['-', short]))
}
