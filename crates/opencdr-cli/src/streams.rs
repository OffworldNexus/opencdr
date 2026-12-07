//! The process's inputs as values: the environment the CLI honours, the three standard streams with their terminal flags
//! and widths. `main` reads them once and passes them in; `run` never reads the environment or the terminal itself, so a
//! test can drive every rule with a fixed `Env` and `Terminal` and its own byte streams.

use std::io::{Read, Write};

/// The environment the CLI honours. Each flag is set when the variable is set in the way its convention names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Env {
    /// `NO_COLOR` is set to a non-empty value.
    pub no_color: bool,
    /// `TERM` is `dumb`.
    pub term_dumb: bool,
    /// `CLICOLOR_FORCE` is set to a value other than `0`.
    pub clicolor_force: bool,
    /// `CLICOLOR` is `0`.
    pub clicolor_off: bool,
}

/// Which of the three standard streams are terminals, and how wide the two output terminals are. `main` reads these
/// once (`std::io::IsTerminal`, `terminal_size`); a width is `None` for a pipe or a terminal that reports none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Terminal {
    /// Standard input is a terminal.
    pub stdin: bool,
    /// Standard output is a terminal.
    pub stdout: bool,
    /// Standard error is a terminal.
    pub stderr: bool,
    /// The columns of standard output, when it is a terminal of known width.
    pub stdout_width: Option<u16>,
    /// The columns of standard error, when it is a terminal of known width.
    pub stderr_width: Option<u16>,
}

/// The three standard streams and what they are. `stdin` is read only when the input is standard input.
pub struct Streams<'a> {
    /// Standard input.
    pub stdin: &'a mut dyn Read,
    /// Standard output: the image bytes, never a terminal.
    pub stdout: &'a mut dyn Write,
    /// Standard error: notes, rejections and usage errors.
    pub stderr: &'a mut dyn Write,
    /// Which streams are terminals, and their widths.
    pub terminal: Terminal,
}
