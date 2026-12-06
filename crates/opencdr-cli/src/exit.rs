//! The exit statuses of the command, and the one table that documents them. A rejection takes its status from its code
//! (`Code::exit_status`), so the table cannot drift from the rejections the policy names.

use opencdr::Code;

/// The exit status of a disarmed document, of help and of the version.
pub const DISARMED: u8 = 0;
/// The exit status of an I/O failure: the input or the output could not be read or written. Nothing is replaced.
pub const IO: u8 = 1;
/// The exit status of a usage error, which stops before any input is read.
pub const USAGE: u8 = 2;
/// The exit status of a rejection: the input or a limit refused it.
pub const REJECTED: u8 = 3;
/// The exit status of an internal error: a fault inside OpenCDR.
pub const INTERNAL: u8 = Code::InternalError.exit_status();

/// The rows of the exit table: the status and what it means, in order.
pub const TABLE: &[(u8, &str)] = &[
    (DISARMED, "disarmed: the fresh file was written"),
    (
        IO,
        "I/O error: the input or the output could not be read or written; nothing was replaced",
    ),
    (USAGE, "usage error: stopped before any input was read"),
    (
        REJECTED,
        "rejected: a limit or the input refused it; the message names the setting to change",
    ),
    (INTERNAL, "internal error: a fault inside OpenCDR"),
];

/// A failure the command reports and ends with, and its status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// A usage error, stopped before the input was read (exit 2). The text starts `error[usage]:`.
    Usage(String),
    /// An I/O error (exit 1). The text starts `error[io]:`.
    Io(String),
}

impl Failure {
    /// The exit status of the failure.
    #[must_use]
    pub const fn status(&self) -> u8 {
        match self {
            Self::Usage(_) => USAGE,
            Self::Io(_) => IO,
        }
    }

    /// The text to print on standard error.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Usage(text) | Self::Io(text) => text,
        }
    }
}
