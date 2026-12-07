//! The clap command: the root, its subcommands and every flag. Each policy flag is one `Arg` per key of
//! `opencdr::key::ALL`, its long spelling and its values and default taken from the policy's key table (`key`), so no
//! list of keys is written here.
//!
//! A key takes `ArgAction::Append`, so a repeat is never a clap conflict and the values reach the policy in the order
//! typed. `--or` takes no value but still `Append`s, so clap records each occurrence's position (the alternatives are cut
//! by those positions, see `matches.rs`). A flag that takes no value is `SetTrue` under `args_override_self`.

use clap::{Arg, ArgAction, Command};
use opencdr::key;

use crate::render::{ColorChoice, legend};

/// The heading the policy flags are listed under in every help text.
pub(crate) const POLICY_HEADING: &str = "policy flags";

const ABOUT: &str = "disarm a file into a fresh one that fits a policy";

const DISARM_HELP: &str = "Flags before the first --or form alternative 1; each --or starts the next, and the first \
alternative that disarms wins. --policy FILE reads the alternatives from a file; flags override it (--name cannot, \
with a file of several). --force replaces an existing output. -q silences the notes; -v adds the encoder that wrote \
the output.";

const BUDGET_HELP: &str = "Prints the memory and fuel a WxH PNG needs under the policy, and the budgets the policy runs \
under. A figure that is not measured yet prints as unmeasured.";

/// The example commands of `disarm`, shown by its help and by the overview.
pub(crate) const DISARM_EXAMPLES: [&str; 3] = [
    "opencdr disarm upload.png -o clean.png --kind image --max-dimensions 2048x2048",
    "cat upload.png | opencdr disarm --kind image --max-dimensions 2048x2048 > clean.png",
    "opencdr disarm upload.png -o clean.png --policy policy.toml --oversize reject",
];

/// The example commands of `budget`, shown by its help and by the overview.
pub(crate) const BUDGET_EXAMPLES: [&str; 2] = [
    "opencdr budget image 4000x3000",
    "opencdr budget image 4000x3000 --max-memory 128MiB",
];

/// An `examples:` block of the given command lines, one per line.
#[must_use]
pub(crate) fn examples(lines: &[&str]) -> String {
    let mut text = String::from("examples:");
    for line in lines {
        text.push_str(&format!("\n  {line}"));
    }
    text
}

/// The whole command: `opencdr` with its `disarm`, `budget`, `help` and `completions` subcommands.
///
/// The root's own `-h` and `-V` are plain flags, so the overview (which lists every policy flag) is printed by the CLI
/// and not by clap; clap's own help is used for each subcommand.
#[must_use]
pub(crate) fn root() -> Command {
    Command::new("opencdr")
        .about(ABOUT)
        .args_override_self(true)
        .disable_help_flag(true)
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .arg(flag("help", Some('h'), "print the overview"))
        .arg(flag("version", Some('V'), "print the version"))
        .arg(color_arg())
        .subcommand(disarm())
        .subcommand(budget())
        .subcommand(help())
        .subcommand(completions())
}

/// The policy flags alone, rendered as the overview's policy section.
#[must_use]
pub(crate) fn policy_help() -> String {
    Command::new("opencdr")
        .disable_help_flag(true)
        .disable_version_flag(true)
        .help_template(
            "policy flags (the same keys in policy.toml and in every binding):\n{options}",
        )
        .args(policy_args())
        .render_help()
        .to_string()
}

/// Every policy flag, in the order of the key table: one `--key` per key, `--lossless` with an optional value.
#[must_use]
pub(crate) fn policy_args() -> Vec<Arg> {
    key::ALL.iter().copied().map(policy_arg).collect()
}

fn disarm() -> Command {
    Command::new("disarm")
        .about(ABOUT)
        .long_about(DISARM_HELP)
        .after_help(examples(&DISARM_EXAMPLES))
        .args_override_self(true)
        .arg(subcommand_help())
        .arg(
            Arg::new("input")
                .value_name("INPUT")
                .num_args(0..)
                .action(ArgAction::Append)
                .help("the input file; - or no file reads standard input"),
        )
        .arg(
            Arg::new("output")
                .short('o')
                .value_name("FILE")
                .num_args(1)
                .action(ArgAction::Append)
                .allow_hyphen_values(true)
                .help("the output file; - is standard output"),
        )
        .arg(
            Arg::new("or")
                .long("or")
                .num_args(0)
                .default_missing_value("")
                .action(ArgAction::Append)
                .help("start the next alternative; the first that disarms wins"),
        )
        .arg(policy_file())
        .arg(flag("force", None, "replace an existing output file"))
        .arg(flag("quiet", Some('q'), "no notes on standard error").overrides_with("verbose"))
        .arg(
            flag(
                "verbose",
                Some('v'),
                "add the encoder that wrote the output to the notes",
            )
            .overrides_with("quiet"),
        )
        .args(policy_args())
}

fn budget() -> Command {
    Command::new("budget")
        .about("print the memory and fuel an image of a size needs under a policy")
        .long_about(BUDGET_HELP)
        .after_help(examples(&BUDGET_EXAMPLES))
        .args_override_self(true)
        .arg(subcommand_help())
        .arg(
            Arg::new("budget_kind")
                .value_name("KIND")
                .index(1)
                .required(true)
                .help("the kind of the budget: image"),
        )
        .arg(
            Arg::new("budget_size")
                .value_name("WxH")
                .index(2)
                .required(true)
                .help("the image size, each side 1 to 65535"),
        )
        .arg(policy_file())
        // The budget reads the image kind itself: `--kind` is refused with its own message, so it is not offered.
        .args(policy_args().into_iter().map(hide_kind))
}

fn help() -> Command {
    Command::new("help")
        .about("print the overview, or one command's help: help disarm")
        .arg(subcommand_help())
        .arg(
            Arg::new("topic")
                .value_name("TOPIC")
                .index(1)
                .help("a command whose help to print"),
        )
}

fn completions() -> Command {
    Command::new("completions")
        .about("print a completion script for bash, zsh or fish to standard output")
        .arg(subcommand_help())
        .arg(
            Arg::new("shell")
                .value_name("SHELL")
                .index(1)
                .help("bash, zsh or fish"),
        )
}

/// The `-h, --help` of a subcommand: clap's own help for that command. The root's disabled help flag reaches every
/// subcommand, so each one declares its own.
fn subcommand_help() -> Arg {
    Arg::new("help")
        .short('h')
        .long("help")
        .action(ArgAction::Help)
        .help("print this command's help")
}

/// The global `--color`: one option every command takes. Its help names the palette in one line (design §2).
pub(crate) fn color_arg() -> Arg {
    Arg::new("color")
        .long("color")
        .value_name("WHEN")
        .num_args(1)
        .global(true)
        .value_parser(ColorChoice::NAMES)
        .action(ArgAction::Set)
        .help(format!("colour: {}; a pipe is never coloured", legend()))
}

/// A flag that takes no value. A repeat is not a conflict (the command sets `args_override_self`).
fn flag(name: &'static str, short: Option<char>, help: &'static str) -> Arg {
    let arg = Arg::new(name)
        .long(name)
        .action(ArgAction::SetTrue)
        .help(help);
    match short {
        Some(letter) => arg.short(letter),
        None => arg,
    }
}

fn policy_file() -> Arg {
    Arg::new("policy")
        .long("policy")
        .value_name("FILE")
        .num_args(1)
        .action(ArgAction::Append)
        .allow_hyphen_values(true)
        .help("read the policy from FILE; the flags override it")
}

fn hide_kind(arg: Arg) -> Arg {
    if arg.get_id().as_str() == key::KIND {
        arg.hide(true)
    } else {
        arg
    }
}

/// One policy flag, from its row of the key table.
fn policy_arg(known: &'static str) -> Arg {
    let (values, default) = key::HELP
        .iter()
        .find(|(name, _, _)| *name == known)
        .map_or(("", ""), |(_, values, default)| (*values, *default));
    let arg = Arg::new(known)
        .long(key::long(known))
        .value_name(known.to_uppercase())
        .action(ArgAction::Append)
        .allow_hyphen_values(true)
        .help_heading(POLICY_HEADING)
        .help(format!("{values}; default: {default}"));
    if known == key::LOSSLESS {
        // Bare `--lossless` is `true`; `--lossless=false` is the other value. Only `=` attaches a value (the CLI reads
        // `--lossless true` as `--lossless=true` before clap runs, see `cli::spell_lossless`).
        arg.num_args(0..=1)
            .require_equals(true)
            .default_missing_value("true")
            .value_name("true|false")
    } else {
        arg.num_args(1)
    }
}
