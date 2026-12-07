//! The help text: the overview (usage, examples, the exit statuses and every policy flag) and each command's own help.
//! The usage lines name the commands the command tree has, the policy flags are clap's rendering of the command's own
//! arguments (generated from the policy's key table), and the exit statuses come from `exit::TABLE`. No column is
//! aligned by hand.

use clap::Command;

use crate::args::{Shell, usage};
use crate::cli;
use crate::cli::{BUDGET_EXAMPLES, DISARM_EXAMPLES, examples};
use crate::exit::{Failure, TABLE as EXITS};
use crate::render::Text;

/// The failure of `opencdr` with no command: the error line, then the overview, both on standard error.
#[must_use]
pub(crate) fn no_command() -> Failure {
    Failure::usage(usage("no command given")).with_detail(Text::lines(&overview()))
}

/// The text of `opencdr help` with no topic, and of `opencdr --help`.
#[must_use]
pub(crate) fn overview() -> String {
    let all_examples: Vec<&str> = DISARM_EXAMPLES
        .iter()
        .chain(BUDGET_EXAMPLES.iter())
        .copied()
        .collect();
    let mut text = String::from(
        "opencdr: disarm a file into a fresh one that fits a policy\n\nusage:\n  \
opencdr disarm [INPUT|-] [-o OUTPUT|-] [POLICY FLAGS] [--or POLICY FLAGS]...\n  \
opencdr disarm [INPUT|-] [-o OUTPUT|-] --policy FILE [FLAGS OVERRIDING THE FILE]\n  \
opencdr budget image WxH [POLICY FLAGS] [--policy FILE]\n",
    );
    text.push_str(&format!("  opencdr help [{}]\n", topics().join("|")));
    text.push_str(&format!(
        "  opencdr completions {}\n",
        Shell::names().replace(", ", "|")
    ));
    text.push_str("  opencdr --version\n\n");
    text.push_str(&examples(&all_examples));
    text.push_str("\n\n");
    text.push_str(&exit_table());
    text.push('\n');
    text.push_str(&cli::policy_help());
    text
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

/// The help of one topic, as clap renders that command's help. `None` for a name that is not a topic.
#[must_use]
pub(crate) fn topic(name: &str) -> Option<String> {
    if !topics().iter().any(|topic| topic == name) {
        return None;
    }
    let mut root: Command = cli::root();
    root.build();
    root.find_subcommand_mut(name)
        .map(|command| command.render_long_help().to_string())
}

/// The exit statuses, one per line.
fn exit_table() -> String {
    let mut text = String::from("exit status:\n");
    for (status, meaning) in EXITS {
        text.push_str(&format!("  {status}  {meaning}\n"));
    }
    text
}
