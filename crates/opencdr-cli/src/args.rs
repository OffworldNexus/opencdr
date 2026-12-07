//! The command line, parsed with no I/O. Every flag that is a policy key is spelled from the policy's own key table
//! (`key::ALL`, `key::flag`), so the CLI, `policy.toml` and the bindings cannot disagree on a name. A usage error comes
//! back as its full text (`error[usage]: ...`): the caller prints it and exits `2` before any input is read.

use opencdr::key;

use crate::help::TOPICS;

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `help`, `--help` or `help TOPIC`: the overview, or one topic's text.
    Help(Option<String>),
    /// `--version`.
    Version,
    /// `disarm`.
    Disarm(Disarm),
    /// `budget image WxH`.
    Budget(Budget),
}

/// How much a run says on standard error.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Verbosity {
    /// `-q`: no notes; errors are still printed.
    Quiet,
    /// The default notes.
    #[default]
    Normal,
    /// `-v`: the notes plus the encoder that wrote the output.
    Verbose,
}

/// A `disarm` invocation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Disarm {
    /// The input file, or `None` (standard input). `-` is standard input too.
    pub input: Option<String>,
    /// The output file, or `None` (standard output). `-` is standard output too.
    pub output: Option<String>,
    /// One group of flags per alternative: flags before the first `--or` form the first.
    pub groups: Vec<Group>,
    /// The `--policy` file, if one was named.
    pub policy_file: Option<String>,
    /// `--force`: replace an existing output file.
    pub force: bool,
    /// `-q` or `-v`.
    pub verbosity: Verbosity,
}

/// One alternative's flags: each `(key, value)` as the developer typed it, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Group {
    /// The key and its text value, in the order given.
    pub pairs: Vec<(String, String)>,
}

/// A `budget image WxH` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    /// The image size as typed, `WxH`.
    pub size: String,
    /// The policy flags.
    pub group: Group,
    /// The `--policy` file, if one was named.
    pub policy_file: Option<String>,
}

/// The text of a usage error: the stable `error[usage]:` prefix, then what is wrong.
#[must_use]
pub fn usage(text: impl AsRef<str>) -> String {
    format!("error[usage]: {}", text.as_ref())
}

/// Parses the arguments after the program name.
///
/// # Errors
///
/// The full usage text for an unknown command, option, value or topic, or a missing one. With no command at all, the
/// overview text.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some((first, rest)) = args.split_first() else {
        return Err(crate::help::overview());
    };
    match first.as_str() {
        "-h" | "--help" => Ok(Command::Help(None)),
        "-V" | "--version" => Ok(Command::Version),
        "help" => parse_help(rest),
        "disarm" if asks_for_help(rest) => Ok(Command::Help(Some("disarm".to_owned()))),
        "budget" if asks_for_help(rest) => Ok(Command::Help(Some("budget".to_owned()))),
        "disarm" => parse_disarm(rest).map(Command::Disarm),
        "budget" => parse_budget(rest).map(Command::Budget),
        other => Err(usage(format!(
            "unknown command {}\n  valid commands:\n    disarm\n    budget\n    help",
            shown(other)
        ))),
    }
}

/// Whether a command's words ask for its help: `-h` or `--help` anywhere after the command name.
fn asks_for_help(words: &[String]) -> bool {
    words.iter().any(|word| word == "-h" || word == "--help")
}

fn parse_help(rest: &[String]) -> Result<Command, String> {
    match rest {
        [] => Ok(Command::Help(None)),
        [topic] if TOPICS.contains(&topic.as_str()) => Ok(Command::Help(Some(topic.clone()))),
        [topic] => Err(usage(format!(
            "no help topic {}\n  valid topics: {}",
            shown(topic),
            TOPICS.join(", ")
        ))),
        _ => Err(usage("help takes one topic: opencdr help disarm")),
    }
}

fn parse_disarm(rest: &[String]) -> Result<Disarm, String> {
    let scanned = scan(rest, Verb::Disarm)?;
    Ok(Disarm {
        input: scanned.input,
        output: scanned.output,
        groups: scanned.groups,
        policy_file: scanned.policy_file,
        force: scanned.force,
        verbosity: scanned.verbosity,
    })
}

fn parse_budget(rest: &[String]) -> Result<Budget, String> {
    let (kind, size, flags) = match rest {
        [kind, size, flags @ ..] => (kind, size, flags),
        _ => {
            return Err(usage(
                "budget takes a kind and a size: opencdr budget image 4000x3000",
            ));
        }
    };
    if kind != "image" {
        return Err(usage("budget takes a kind\n  valid kinds: image"));
    }
    let mut scanned = scan(flags, Verb::Budget)?;
    let group = scanned.groups.pop().unwrap_or_default();
    Ok(Budget {
        size: size.clone(),
        group,
        policy_file: scanned.policy_file,
    })
}

/// Which command the flags belong to: `budget` takes only the policy's flags and `--policy`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Verb {
    Disarm,
    Budget,
}

/// The flags and positional arguments of one command.
#[derive(Debug, Default)]
struct Scanned {
    input: Option<String>,
    output: Option<String>,
    groups: Vec<Group>,
    policy_file: Option<String>,
    force: bool,
    verbosity: Verbosity,
}

fn scan(words: &[String], verb: Verb) -> Result<Scanned, String> {
    let mut scanned = Scanned::default();
    let mut current = Group::default();
    let mut index = 0;
    while let Some(word) = words.get(index) {
        index = index.saturating_add(1);
        match word.as_str() {
            "--or" if verb == Verb::Disarm => {
                scanned.groups.push(std::mem::take(&mut current));
            }
            "-o" if verb == Verb::Disarm => {
                scanned.output = Some(value_of(words, &mut index, word)?);
            }
            "--policy" => scanned.policy_file = Some(value_of(words, &mut index, word)?),
            "--force" if verb == Verb::Disarm => scanned.force = true,
            "-q" | "--quiet" if verb == Verb::Disarm => scanned.verbosity = Verbosity::Quiet,
            "-v" | "--verbose" if verb == Verb::Disarm => scanned.verbosity = Verbosity::Verbose,
            "-" if verb == Verb::Disarm => set_input(&mut scanned.input, word)?,
            text if text.starts_with("--") => {
                let (name, inline) = match text.split_once('=') {
                    Some((name, value)) => (name, Some(value.to_owned())),
                    None => (text, None),
                };
                let Some(known) = flag_key(name) else {
                    return Err(unknown_flag(name, verb));
                };
                let value = match inline {
                    Some(value) => value,
                    None if known == key::LOSSLESS => lossless_value(words, &mut index),
                    None => value_of(words, &mut index, name)?,
                };
                current.pairs.push((known.to_owned(), value));
            }
            text if text.starts_with('-') && text.len() > 1 => {
                return Err(unknown_flag(text, verb));
            }
            text if verb == Verb::Disarm => set_input(&mut scanned.input, text)?,
            text => {
                return Err(usage(format!(
                    "unexpected argument {}\n  budget takes its size before the flags: opencdr budget image 4000x3000",
                    shown(text)
                )));
            }
        }
    }
    scanned.groups.push(current);
    Ok(scanned)
}

/// The policy key a flag names: `--max-dimensions` is `max_dimensions`. `None` for a name that is not a key.
fn flag_key(name: &str) -> Option<&'static str> {
    let bare = name.strip_prefix("--")?;
    key::ALL
        .iter()
        .copied()
        .find(|known| known.replace('_', "-") == bare)
}

/// The value after a flag that needs one. A missing value is a usage error naming the flag.
fn value_of(words: &[String], index: &mut usize, flag: &str) -> Result<String, String> {
    let value = words
        .get(*index)
        .cloned()
        .ok_or_else(|| usage(format!("{flag} needs a value")))?;
    *index = index.saturating_add(1);
    Ok(value)
}

/// `--lossless` takes no value: it is `true`, unless `true` or `false` follows it.
fn lossless_value(words: &[String], index: &mut usize) -> String {
    match words.get(*index).map(String::as_str) {
        Some(flag @ ("true" | "false")) => {
            *index = index.saturating_add(1);
            flag.to_owned()
        }
        _ => "true".to_owned(),
    }
}

fn set_input(slot: &mut Option<String>, text: &str) -> Result<(), String> {
    if slot.is_some() {
        return Err(usage(
            "one input at most\n  name one file, or pipe the input to standard input",
        ));
    }
    *slot = Some(text.to_owned());
    Ok(())
}

/// The usage error for an option the command does not take: the nearest policy key as a hint when one is close, then
/// every option the command takes, one per line.
fn unknown_flag(name: &str, verb: Verb) -> String {
    let bare = name.trim_start_matches('-').replace('-', "_");
    let mut text = format!("error[usage]: unknown option {}", shown(name));
    if let Some(hint) = opencdr::nearest_key(&bare) {
        text.push_str(&format!("\n  did you mean {}?", key::flag(hint)));
    }
    text.push_str("\n  valid options:");
    for option in options(verb) {
        text.push_str(&format!("\n    {option}"));
    }
    text
}

/// The options a command takes, as they are spelled.
fn options(verb: Verb) -> Vec<String> {
    let mut options: Vec<String> = match verb {
        Verb::Disarm => [
            "-o FILE",
            "--or",
            "--policy FILE",
            "--force",
            "-q, --quiet",
            "-v, --verbose",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect(),
        Verb::Budget => vec!["--policy FILE".to_owned()],
    };
    options.extend(key::ALL.iter().map(|known| key::flag(known)));
    options
}

/// The text of a word the developer typed, when it is short printable ASCII; anything else is named without its text.
#[must_use]
pub fn shown(text: &str) -> String {
    let printable = text.len() <= 40 && text.bytes().all(|byte| (0x20..=0x7E).contains(&byte));
    if printable {
        format!("\"{text}\"")
    } else {
        "(not printable)".to_owned()
    }
}
