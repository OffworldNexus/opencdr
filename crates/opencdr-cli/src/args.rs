//! What the command line asks for, once clap has read it (`cli` builds these), and the text of a usage error. Nothing here
//! parses an argument: the flags are clap's, generated from the policy's key table.

/// What the command line asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Command {
    /// Text for standard output with exit 0: the overview, or one command's help.
    Print(String),
    /// `--version`.
    Version,
    /// `disarm`.
    Disarm(Disarm),
    /// `budget image WxH`.
    Budget(Budget),
    /// `completions SHELL`.
    Completions(Shell),
}

/// How much a run says on standard error.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Verbosity {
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
pub(crate) struct Disarm {
    /// The input file, or `None` (standard input). `-` is standard input too.
    pub(crate) input: Option<String>,
    /// The output file, or `None` (standard output). `-` is standard output too.
    pub(crate) output: Option<String>,
    /// One group of flags per alternative: flags before the first `--or` form the first.
    pub(crate) groups: Vec<Group>,
    /// The `--policy` file, if one was named.
    pub(crate) policy_file: Option<String>,
    /// `--force`: replace an existing output file.
    pub(crate) force: bool,
    /// `-q` or `-v`.
    pub(crate) verbosity: Verbosity,
}

/// One alternative's flags: each `(key, value)` as the developer typed it, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Group {
    /// The key and its text value, in the order given.
    pub(crate) pairs: Vec<(String, String)>,
}

/// A `budget image WxH` invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Budget {
    /// The image size as typed, `WxH`.
    pub(crate) size: String,
    /// The policy flags.
    pub(crate) group: Group,
    /// The `--policy` file, if one was named.
    pub(crate) policy_file: Option<String>,
}

/// The shells `completions` writes a script for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shell {
    /// Bash.
    Bash,
    /// Zsh.
    Zsh,
    /// Fish.
    Fish,
}

impl Shell {
    /// Every shell, in the order they are named.
    pub(crate) const ALL: [Self; 3] = [Self::Bash, Self::Zsh, Self::Fish];

    /// The name the developer types after `completions`.
    #[must_use]
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Bash => "bash",
            Self::Zsh => "zsh",
            Self::Fish => "fish",
        }
    }

    /// The shell a name spells, when it is one of [`Shell::ALL`].
    #[must_use]
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|shell| shell.name() == name)
    }

    /// Every shell's name, comma-separated: the one list the usage text and the overview both print.
    #[must_use]
    pub(crate) fn names() -> String {
        Self::ALL.map(Self::name).join(", ")
    }
}

/// The text of a usage error: the stable `error[usage]:` prefix, then what is wrong.
#[must_use]
pub(crate) fn usage(text: impl AsRef<str>) -> String {
    format!("error[usage]: {}", text.as_ref())
}

/// The text of a word the developer typed, when it is short printable ASCII; anything else is named without its text.
#[must_use]
pub(crate) fn shown(text: &str) -> String {
    let printable = text.len() <= 40 && text.bytes().all(|byte| (0x20..=0x7E).contains(&byte));
    if printable {
        format!("\"{text}\"")
    } else {
        "(not printable)".to_owned()
    }
}
