//! The report of a finished disarm (design §4): the result line, which says what was written and where, then the notes of
//! what changed. The encoder and the limits the run used show at `-v` only. Everything here is read from the verified
//! output and the matched policy; no path and no input text reaches it.

use opencdr::{Alternatives, Disarmed, LimitValue, Note, notes};

use crate::args::Verbosity;
use crate::budget::limits_pairs;
use crate::render::{Block, Doc, Level, Message, Role, Text};

/// The document of a finished run. `destination` names where the bytes went: `the output file` or `standard output`.
#[must_use]
pub(crate) fn finished(
    done: &Disarmed,
    alternatives: &Alternatives,
    destination: &'static str,
) -> Doc {
    let result = Message::new(Level::Ok, "disarmed", result_text(done, destination));
    let mut doc = Doc::default().with(Verbosity::Normal, Block::Message(result));
    for note in notes(done, alternatives) {
        let at = if matches!(note, Note::Encoder { .. }) {
            Verbosity::Verbose
        } else {
            Verbosity::Normal
        };
        let message = Message::new(Level::Note, note.code(), numbered(&note.text()));
        doc = doc.with(at, Block::Message(message));
    }
    // The matched alternative's limits, as a section shown at `-v`. The filter finds at most one alternative.
    alternatives
        .iter()
        .filter(|alternative| alternative.position() == done.matched.position())
        .fold(doc, |doc, alternative| {
            let limits = limits_pairs(&alternative.policy().resolved_limits());
            // The section is the only level filter: its pairs print at every level the section is shown at.
            let body = Doc::default().with(Verbosity::Quiet, Block::Pairs(limits));
            doc.with(
                Verbosity::Verbose,
                Block::Section(Text::plain("limits"), body),
            )
        })
}

/// `wrote 2048x1536 png, 901109 bytes, to the output file`: the geometry, the format and the size of the verified output.
fn result_text(done: &Disarmed, destination: &'static str) -> Text {
    Text::plain("wrote ")
        .and(geometry(done))
        .then(Role::Text, " ")
        .then(Role::Text, done.format.name())
        .then(Role::Text, ", ")
        .and(size(done))
        .then(Role::Text, ", to ")
        .then(Role::Text, destination)
}

/// The size of the page written, `WxH`. The output has one page today; a run with no page names no size.
fn geometry(done: &Disarmed) -> Text {
    done.pages.first().map_or_else(Text::default, |page| {
        Text::of(Role::Number, page.width.to_string())
            .then(Role::Text, "x")
            .then(Role::Number, page.height.to_string())
    })
}

/// The output's byte length, in the policy's own unit (`48 KiB`).
fn size(done: &Disarmed) -> Text {
    let bytes = u64::try_from(done.bytes.len()).unwrap_or(u64::MAX);
    Text::of(Role::Number, LimitValue::Bytes(bytes).to_string())
}

/// A note's text with each run of digits in the number role and the other characters plain. The figures of a note are
/// its numbers, so they stand out; its words do not change.
fn numbered(text: &str) -> Text {
    let mut out = Text::default();
    let mut run = String::new();
    let mut in_digits = false;
    for c in text.chars() {
        let digit = c.is_ascii_digit();
        if digit != in_digits && !run.is_empty() {
            out = span(out, in_digits, std::mem::take(&mut run));
        }
        in_digits = digit;
        run.push(c);
    }
    if !run.is_empty() {
        out = span(out, in_digits, run);
    }
    out
}

/// `text` followed by `run` in the number role when it is digits, in the plain role otherwise.
fn span(text: Text, digits: bool, run: String) -> Text {
    let role = if digits { Role::Number } else { Role::Text };
    text.then(role, run)
}
