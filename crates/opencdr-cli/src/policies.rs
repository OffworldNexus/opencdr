//! Turning the flags and the `--policy` file into the alternatives of a run. The key rules are the policy's; the file's
//! shape and its size are the policy-file's; this module decides only the CLI's own rule: `--or` does not mix with a
//! file, and `--name` does not name every alternative of a file. Every failure is the usage message the caller prints.

use std::fs::File;

use opencdr::{Alternatives, Policy, UsageError, key};
use opencdr_policy_file::{FileError, overlay, read_pairs, read_policy_text};

use crate::args::{Disarm, Group, usage};
use crate::explain::{file_error, usage_error};
use crate::render::{Label, Message, Text};

/// The alternatives a `disarm` runs: one per `--or` group, or the file's alternatives with the flags laid over them.
///
/// # Errors
///
/// The usage message of a file that cannot be read, is too large or not parsed, a key or value rule, a duplicate name,
/// `--or` with `--policy`, or `--name` over a file of several alternatives.
pub fn alternatives(disarm: &Disarm) -> Result<Alternatives, Message> {
    let Some(path) = &disarm.policy_file else {
        let policies = disarm
            .groups
            .iter()
            .map(|group| policy_of(&group.pairs))
            .collect::<Result<Vec<Policy>, Message>>()?;
        return Alternatives::new(policies).map_err(|error| usage_error(&error));
    };
    if disarm.groups.len() > 1 {
        return Err(usage("--or cannot be combined with --policy").row(
            Label::CHANGE,
            Text::plain("write the alternatives in the file"),
        ));
    }
    let text = read_policy(path)?;
    let files = read_pairs(&text).map_err(|error| file_error(&error))?;
    let flags = disarm
        .groups
        .first()
        .map(|group| group.pairs.as_slice())
        .unwrap_or_default();
    if files.len() > 1 && flags.iter().any(|(name, _)| name == key::NAME) {
        return Err(usage("--name would name every alternative of the file")
            .row(Label::CHANGE, Text::plain("name them in the file")));
    }
    let policies = files
        .iter()
        .map(|file| policy_of(&overlay(file, flags)))
        .collect::<Result<Vec<Policy>, Message>>()?;
    Alternatives::new(policies).map_err(|error| usage_error(&error))
}

/// The policy of one budget invocation: `budget image` is `kind = image`, so a `--kind` is the usage error it would be.
///
/// # Errors
///
/// The usage message of the same rules as [`alternatives`], of a `--kind` given to `budget image`, or of a file of
/// several alternatives (a budget reads one policy).
pub fn budget_policy(group: &Group, policy_file: Option<&str>) -> Result<Policy, Message> {
    if group.pairs.iter().any(|(name, _)| name == key::KIND) {
        return Err(usage("budget image is for kind image").row(
            Label::CHANGE,
            Text::plain("drop --kind; the budget reads the image kind itself"),
        ));
    }
    let mut pairs = group.pairs.clone();
    pairs.push((key::KIND.to_owned(), "image".to_owned()));
    let disarm = Disarm {
        groups: vec![Group { pairs }],
        policy_file: policy_file.map(str::to_owned),
        ..Disarm::default()
    };
    let list = alternatives(&disarm)?;
    match list.as_slice() {
        [only] => Ok(only.policy().clone()),
        _ => Err(usage(
            "budget reads one policy; the file holds several alternatives",
        )),
    }
}

/// One policy from its pairs, through the policy's one parser of every key.
fn policy_of(pairs: &[(String, String)]) -> Result<Policy, Message> {
    Policy::from_pairs(
        pairs
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str())),
    )
    .map_err(|error: UsageError| usage_error(&error))
}

/// The text of a policy file, read at most to the policy-file's cap.
fn read_policy(path: &str) -> Result<String, Message> {
    let mut file = File::open(path).map_err(|_| {
        usage("cannot read the policy file").row(
            Label::CHANGE,
            Text::plain("pass an existing, readable file to --policy FILE"),
        )
    })?;
    read_policy_text(&mut file).map_err(|error: FileError| file_error(&error))
}
