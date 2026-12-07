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
use crate::help;

pub(crate) use command::{BUDGET_EXAMPLES, DISARM_EXAMPLES, examples, policy_help, root};
pub(crate) use complete::script;

/// Parses the arguments after the program name.
///
/// # Errors
///
/// The usage text for an unknown command, option, value or topic, or a missing one. With no arguments at all, the
/// `no command given` line and the overview (the caller prints it as a usage error).
pub(crate) fn parse(args: &[String]) -> Result<Command, String> {
    if args.is_empty() {
        return Err(help::no_command());
    }
    let mut root = root();
    let spelled = spell_lossless(args, &root)?;
    let argv = std::iter::once("opencdr".to_owned()).chain(spelled);
    match root.try_get_matches_from_mut(argv) {
        Ok(matches) => matches::command(&matches),
        Err(error) if error.kind() == ErrorKind::DisplayHelp => {
            Ok(Command::Print(error.to_string()))
        }
        Err(error) => Err(usage::describe(&error, &root, args)),
    }
}

/// `--lossless` takes an optional value that only `=` attaches, but the value may be written as the next word. So
/// `--lossless true` and `--lossless false` are read as `--lossless=true` and `--lossless=false`. A next word that is
/// neither (and is not a flag) is refused by name: it would otherwise be taken as the input file. A word that a value
/// flag takes (`-o`, `--policy`, any key) is that flag's value, and is passed through untouched.
fn spell_lossless(words: &[String], root: &ClapCommand) -> Result<Vec<String>, String> {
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
                spelled.push(format!("--lossless={value}"));
                rest.next();
            }
            Some(other) if !other.starts_with('-') => {
                return Err(usage(
                    "--lossless takes true or false\n  change: write --lossless=true, or omit it",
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
        .is_some_and(|long| word == format!("--{long}"))
        || arg
            .get_short()
            .is_some_and(|short| word == format!("-{short}"))
}
