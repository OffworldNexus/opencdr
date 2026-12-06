//! The process's inputs as values: the environment the CLI honours and the three standard streams with their terminal
//! flags. `main` reads them once and passes them in; `run` never reads the environment or the terminal itself, so a test
//! can drive every rule with a fixed `Env` and `Terminal` and its own byte streams.

use std::io::{Read, Write};

use crate::usage_style::Style;

/// The environment the CLI honours: `NO_COLOR` (set and not empty) and `TERM=dumb`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Env {
    /// `NO_COLOR` is set to a non-empty value.
    pub no_color: bool,
    /// `TERM` is `dumb`.
    pub term_dumb: bool,
}

impl Env {
    /// The style of a stream: colour only when that stream is a terminal, and neither `NO_COLOR` nor `TERM=dumb` is set.
    #[must_use]
    pub const fn style(self, is_terminal: bool) -> Style {
        Style::new(is_terminal && !self.no_color && !self.term_dumb)
    }
}

/// Which of the three standard streams are terminals (`std::io::IsTerminal`, read once by `main`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Terminal {
    /// Standard input is a terminal.
    pub stdin: bool,
    /// Standard output is a terminal.
    pub stdout: bool,
    /// Standard error is a terminal.
    pub stderr: bool,
}

/// The three standard streams and what they are. `stdin` is read only when the input is standard input.
pub struct Streams<'a> {
    /// Standard input.
    pub stdin: &'a mut dyn Read,
    /// Standard output: the image bytes, never a terminal.
    pub stdout: &'a mut dyn Write,
    /// Standard error: notes, rejections and usage errors.
    pub stderr: &'a mut dyn Write,
    /// Which streams are terminals.
    pub terminal: Terminal,
}
