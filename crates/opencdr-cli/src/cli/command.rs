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

/// What the command is, in one line: the root's about, and the overview's first line after `opencdr: `.
pub(crate) const ABOUT: &str = "disarm a file into a fresh one that fits a policy";

const DISARM_HELP: &str = "Flags before the first --or form alternative 1; each --or starts the next, and the first \
alternative that disarms wins. --policy FILE reads the alternatives from a file; flags override it (--name cannot, \
with a file of several). --force replaces an existing output. -q prints nothing on success; -v adds the encoder and the \
limits the run used.";

const BUDGET_HELP: &str = "Prints the memory and fuel a WxH PNG needs under the policy, and the budgets the policy runs \
under. A figure that is not measured yet prints as unmeasured.";

/// The example commands of `disarm`, shown by its help (`help::topic`) and by the overview.
pub(crate) const DISARM_EXAMPLES: [&str; 3] = [
    "opencdr disarm upload.png -o clean.png --kind image --max-dimensions 2048x2048",
    "cat upload.png | opencdr disarm --kind image --max-dimensions 2048x2048 > clean.png",
    "opencdr disarm upload.png -o clean.png --policy policy.toml --oversize reject",
];

/// The one budget command line that the usage error and the budget's own examples both print.
pub(crate) const BUDGET_EXAMPLE: &str = "opencdr budget image 4000x3000";

/// The example commands of `budget`, shown by its help (`help::topic`) and by the overview.
pub(crate) const BUDGET_EXAMPLES: [&str; 2] = [
    BUDGET_EXAMPLE,
    "opencdr budget image 4000x3000 --max-memory 128MiB",
];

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

/// Every policy flag, in the order of the key table: one `--key` per key, `--lossless` with an optional value.
#[must_use]
pub(crate) fn policy_args() -> Vec<Arg> {
    key::ALL.iter().copied().map(policy_arg).collect()
}

fn disarm() -> Command {
    Command::new("disarm")
        .about(ABOUT)
        .long_about(DISARM_HELP)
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
        .arg(flag("quiet", Some('q'), "print nothing on success").overrides_with("verbose"))
        .arg(
            flag(
                "verbose",
                Some('v'),
                "add the encoder and the limits to the notes",
            )
            .overrides_with("quiet"),
        )
        .args(policy_args())
}

fn budget() -> Command {
    Command::new("budget")
        .about("print the memory and fuel an image of a size needs under a policy")
        .long_about(BUDGET_HELP)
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
        .help(
            [
                "colour: ",
                legend().as_str(),
                "; a pipe is coloured only by always",
            ]
            .concat(),
        )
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
        .help([values, "; default: ", default].concat());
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
