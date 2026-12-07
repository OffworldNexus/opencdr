//! The sink (design §3 and §6): the only writer of the command's text. It holds the standard streams, each stream's look
//! and the run's verbosity, so a function takes it as one argument. Three functions write bytes (`text`, `image`, `file`)
//! and they are the exemptions of design §6, with `main`: the one place the lints of that section allow a write method.

use std::fs::File;
use std::io::{self, Write};

use super::colour::{ColorChoice, Look};
use super::doc::{Doc, Label, Text};
use super::layout::render;
use crate::args::{Verbosity, usage};
use crate::exit::{Failure, io_message};
use crate::streams::{Env, Streams};

/// The stream a text is printed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stream {
    /// Standard output: the image bytes, the help, the budget, the completion scripts.
    Stdout,
    /// Standard error: messages, notes.
    Stderr,
}

/// The run's output: the streams, each stream's look and the verbosity the documents are filtered with.
pub(crate) struct Sink<'s, 'a> {
    /// The standard streams and what they are.
    pub(crate) streams: &'s mut Streams<'a>,
    out: Look,
    err: Look,
    verbosity: Verbosity,
}

impl<'s, 'a> Sink<'s, 'a> {
    /// A sink over `streams`, each stream's look decided by `choice`, `env` and its terminal flag and width.
    pub(crate) fn new(streams: &'s mut Streams<'a>, env: Env, choice: ColorChoice) -> Self {
        let terminal = streams.terminal;
        Self {
            streams,
            out: Look::of(choice, env, terminal.stdout, terminal.stdout_width),
            err: Look::of(choice, env, terminal.stderr, terminal.stderr_width),
            verbosity: Verbosity::Normal,
        }
    }

    /// Sets the verbosity the run prints its documents at.
    pub(crate) fn set_verbosity(&mut self, verbosity: Verbosity) {
        self.verbosity = verbosity;
    }

    /// Prints a document on `to`: the blocks the run's verbosity keeps, in the stream's look. A stream that cannot be
    /// written has nowhere to report that, so the text is dropped.
    pub(crate) fn doc(&mut self, to: Stream, doc: &Doc) {
        let text = render(doc, self.verbosity, self.look(to));
        let _ = self.emit(to, &text);
    }

    /// Prints a failure on standard error and returns its status.
    pub(crate) fn fail(&mut self, failure: Failure) -> u8 {
        let status = failure.status();
        self.doc(Stream::Stderr, &failure.into_doc());
        status
    }

    /// The refusal of image bytes to a terminal: a usage error, raised before any input is read.
    pub(crate) fn check_image(&self) -> Result<(), Failure> {
        if self.streams.terminal.stdout {
            return Err(Failure::usage(
                usage("refusing to write image bytes to a terminal").row(
                    Label::CHANGE,
                    Text::plain("name an output with -o FILE, or pipe the output"),
                ),
            ));
        }
        Ok(())
    }

    /// Prints a completion script, as clap_complete wrote it, on standard output. A script is the one text that is not a
    /// document: its bytes come from the generator, never from the developer, and it is printed as they are.
    pub(crate) fn script(&mut self, script: &str) -> io::Result<()> {
        self.emit(Stream::Stdout, script)
    }

    /// The one writer of text: every document and every script reaches the standard streams through here.
    #[expect(
        clippy::disallowed_methods,
        reason = "the one writer of text: every other path reaches the standard streams through here"
    )]
    fn emit(&mut self, to: Stream, text: &str) -> io::Result<()> {
        let stream: &mut dyn Write = match to {
            Stream::Stdout => &mut *self.streams.stdout,
            Stream::Stderr => &mut *self.streams.stderr,
        };
        stream.write_all(text.as_bytes())?;
        stream.flush()
    }

    /// Writes image bytes to standard output, after the refusal of a terminal (`check_image`).
    #[expect(
        clippy::disallowed_methods,
        reason = "image bytes reach standard output only here, and only after the terminal check"
    )]
    pub(crate) fn image(&mut self, bytes: &[u8]) -> Result<(), Failure> {
        self.check_image()?;
        let written = self
            .streams
            .stdout
            .write_all(bytes)
            .and_then(|()| self.streams.stdout.flush());
        written.map_err(|_| Failure::io(io_message("standard output could not be written")))
    }

    /// Writes the bytes of an output file. The caller creates the file, syncs it and renames it into place.
    #[expect(
        clippy::disallowed_methods,
        reason = "an output file's bytes are written only here, into the temporary file the caller created"
    )]
    pub(crate) fn file(file: &mut File, bytes: &[u8]) -> io::Result<()> {
        file.write_all(bytes)
    }

    fn look(&self, to: Stream) -> Look {
        match to {
            Stream::Stdout => self.out,
            Stream::Stderr => self.err,
        }
    }
}
