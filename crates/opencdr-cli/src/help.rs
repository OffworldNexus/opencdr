//! The help text. Every policy key is listed from the policy's own table (`key::ALL` with `key::HELP`), each with its
//! values and its default, so the help and the reference describe the same keys.

use opencdr::key;

use crate::exit::TABLE as EXITS;

/// The topics `opencdr help` names.
pub const TOPICS: &[&str] = &["disarm", "budget"];

/// The text of `opencdr help` with no topic.
#[must_use]
pub fn overview() -> String {
    let mut text = String::from(
        "opencdr: disarm a file into a fresh one that fits a policy\n\n\
usage:\n  \
opencdr disarm [INPUT|-] [-o OUTPUT|-] [POLICY FLAGS] [--or POLICY FLAGS]...\n  \
opencdr disarm [INPUT|-] [-o OUTPUT|-] --policy FILE [FLAGS OVERRIDING THE FILE]\n  \
opencdr budget image WxH [POLICY FLAGS] [--policy FILE]\n  \
opencdr help [disarm|budget]\n  \
opencdr --version\n\n\
examples:\n  \
opencdr disarm upload.png -o clean.png --kind image --output-format png --max-dimensions 2048x2048\n  \
cat upload.png | opencdr disarm --kind image --output-format png > clean.png\n  \
opencdr budget image 4000x3000 --max-memory 128MiB\n\n",
    );
    text.push_str(&exit_table());
    text.push('\n');
    text.push_str(&policy_flags());
    text
}

/// The text of one topic.
#[must_use]
pub fn topic(name: &str) -> String {
    match name {
        "disarm" => format!(
            "opencdr disarm [INPUT|-] [-o OUTPUT|-] [POLICY FLAGS] [--or POLICY FLAGS]...\n\n\
Flags before the first --or form alternative 1; each --or starts the next, and the first alternative that disarms\n\
wins. --policy FILE reads the alternatives from a file; flags override it (--name cannot, with a file of several).\n\
--force replaces an existing output. -q silences the notes; -v adds the encoder that wrote the output.\n\n\
examples:\n  \
opencdr disarm upload.png -o clean.png --kind image --output-format png --max-dimensions 2048x2048\n  \
cat upload.png | opencdr disarm --kind image --output-format png > clean.png\n  \
opencdr disarm upload.png -o clean.png --policy policy.toml --oversize reject\n\n{}",
            policy_flags()
        ),
        "budget" => format!(
            "opencdr budget image WxH [POLICY FLAGS] [--policy FILE]\n\n\
Prints the memory and fuel a WxH PNG needs under the policy, and the budgets the policy runs under. A figure that is\n\
not measured yet prints as unmeasured.\n\n\
examples:\n  \
opencdr budget image 4000x3000\n  \
opencdr budget image 4000x3000 --max-memory 128MiB\n\n{}",
            policy_flags()
        ),
        other => format!(
            "no help topic {other}\n  valid topics: {}\n",
            TOPICS.join(", ")
        ),
    }
}

/// The exit statuses, one per line.
#[must_use]
pub fn exit_table() -> String {
    let mut text = String::from("exit status:\n");
    for (status, meaning) in EXITS {
        text.push_str(&format!("  {status}  {meaning}\n"));
    }
    text
}

/// Every policy key: its flag, its values, and its default on the next line.
#[must_use]
pub fn policy_flags() -> String {
    let mut text =
        String::from("policy flags (the same keys in policy.toml and in every binding):\n");
    for known in key::ALL {
        let (values, default) = key::HELP
            .iter()
            .find(|(name, _, _)| name == known)
            .map_or(("", ""), |(_, values, default)| (*values, *default));
        text.push_str(&format!(
            "  {:<22}{values}\n  {:<22}default: {default}\n",
            key::flag(known),
            ""
        ));
    }
    text
}
