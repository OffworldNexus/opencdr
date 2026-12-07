//! The exit statuses of the command, the one table that documents them, and the failures a run ends with. A rejection
//! takes its status from its code (`Code::exit_status`), so the table cannot drift from the rejections the policy names.

use opencdr::{Code, Rejected};

use crate::args::Verbosity;
use crate::explain;
use crate::render::{Block, Doc, Level, Message, Text};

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

/// A failure the command reports and ends with: its status, its message, and any lines printed after the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    status: u8,
    message: Message,
    detail: Vec<Text>,
}

impl Failure {
    /// A usage error (exit 2): the command line or a policy asked for something it cannot do.
    pub(crate) fn usage(message: Message) -> Self {
        Self {
            status: USAGE,
            message,
            detail: Vec::new(),
        }
    }

    /// An I/O error (exit 1): an input or an output could not be read or written.
    pub(crate) fn io(message: Message) -> Self {
        Self {
            status: IO,
            message,
            detail: Vec::new(),
        }
    }

    /// A rejection (exit 3), or an internal error (exit 4), with the status its code names.
    pub(crate) fn rejected(rejected: &Rejected) -> Self {
        Self {
            status: rejected.code().exit_status(),
            message: explain::rejected(rejected),
            detail: Vec::new(),
        }
    }

    /// The same failure with `lines` printed after its message, as they are.
    pub(crate) fn with_detail(mut self, lines: Vec<Text>) -> Self {
        self.detail = lines;
        self
    }

    /// The exit status of the failure.
    pub(crate) const fn status(&self) -> u8 {
        self.status
    }

    /// The failure as a document: its message, then its detail, both printed at every verbosity.
    pub(crate) fn into_doc(self) -> Doc {
        let doc = Doc::default().with(Verbosity::Quiet, Block::Message(self.message));
        if self.detail.is_empty() {
            doc
        } else {
            doc.with(Verbosity::Quiet, Block::Code(self.detail))
        }
    }
}

impl From<Message> for Failure {
    /// A message is a usage error unless a caller builds the failure itself.
    fn from(message: Message) -> Self {
        Self::usage(message)
    }
}

/// The message of an I/O error: the stable `io` code, then what could not be done.
#[must_use]
pub(crate) fn io_message(what: impl Into<Text>) -> Message {
    Message::new(Level::Error, "io", what.into())
}
