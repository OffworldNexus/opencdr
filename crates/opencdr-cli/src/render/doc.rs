//! The document model (design §1). Every line the command prints is a `Doc` of blocks that command logic builds, and
//! one renderer turns it into text. Text is safe by construction: every span replaces each character that the verifier's
//! own text table does not class `Allowed` with U+FFFD, and a span longer than 512 characters is cut with an ellipsis.
//! So nothing a span carries can move the cursor, set a title or link, or reorder or hide a line.

use std::borrow::Cow;

use opencdr_ir::tables::text::{TextClass, class};

use super::colour::Mode;
use super::palette;
use crate::args::Verbosity;

/// The most characters one span carries. A longer span is cut and ends in an ellipsis.
const MAX_SPAN_CHARS: usize = 512;
/// The characters a span keeps when it is cut: one less than the cap, so the ellipsis fits in it.
const KEPT_CHARS: usize = MAX_SPAN_CHARS - 1;
/// What replaces a character the text table does not allow.
const REPLACEMENT: char = '\u{FFFD}';
/// What ends a cut span.
const ELLIPSIS: char = '\u{2026}';

/// What the palette makes of a span. Meaning is always carried by the words too, never by the colour alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Values and sentences: no style.
    Text,
    /// The word `error` of a message's tag.
    Error,
    /// The word `ok` of the result line's tag.
    Ok,
    /// The word `note` of a note's tag.
    Note,
    /// Labels such as `why:` and `change:`, the headings of sections and the keys of pairs.
    Key,
    /// A code in its brackets (`[usage]`), a command, and a name of a setting or of an environment variable.
    Code,
    /// A limit, a size, a count or a figure: a number with its unit.
    Number,
    /// A suggestion, or a figure that is not measured: dimmed.
    Hint,
}

/// One piece of a line, in one role.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Span {
    role: Role,
    text: Cow<'static, str>,
}

/// One line of text: spans in order. Each span is safe by construction (see the module docs).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Text(Vec<Span>);

impl Text {
    /// Text in the plain role.
    pub(crate) fn plain(text: impl Into<Cow<'static, str>>) -> Self {
        Self::of(Role::Text, text)
    }

    /// Text in `role`.
    pub(crate) fn of(role: Role, text: impl Into<Cow<'static, str>>) -> Self {
        Self(vec![span(role, text)])
    }

    /// This text followed by one more span in `role`.
    pub(crate) fn then(mut self, role: Role, text: impl Into<Cow<'static, str>>) -> Self {
        self.0.push(span(role, text));
        self
    }

    /// This text followed by `other`.
    pub(crate) fn and(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    /// This text with every span in `role`: a hint is dimmed whatever it is made of.
    pub(crate) fn in_role(self, role: Role) -> Self {
        Self(
            self.0
                .into_iter()
                .map(|span| Span { role, ..span })
                .collect(),
        )
    }

    /// The text as it is printed in `mode`: styled spans carry their escape sequences, plain text carries none.
    pub(crate) fn paint(&self, mode: Mode) -> String {
        self.0
            .iter()
            .map(|span| palette::paint(span.role, mode, &span.text))
            .collect()
    }

    /// The spans in order, each with its role: what a wrapped line is painted from, piece by piece.
    pub(super) fn pieces(&self) -> impl Iterator<Item = (Role, &str)> + '_ {
        self.0.iter().map(|span| (span.role, span.text.as_ref()))
    }
}

impl From<&'static str> for Text {
    fn from(text: &'static str) -> Self {
        Self::plain(text)
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Self::plain(text)
    }
}

/// A span of `text` in `role`, made safe.
fn span(role: Role, text: impl Into<Cow<'static, str>>) -> Span {
    Span {
        role,
        text: sanitise(text.into()),
    }
}

/// `text` with every character the table does not allow replaced, and cut at the cap.
fn sanitise(text: Cow<'static, str>) -> Cow<'static, str> {
    let total = text.chars().count();
    let kept = if total > MAX_SPAN_CHARS {
        KEPT_CHARS
    } else {
        total
    };
    let mut clean: String = text.chars().take(kept).map(safe_char).collect();
    if total > MAX_SPAN_CHARS {
        clean.push(ELLIPSIS);
    }
    Cow::Owned(clean)
}

/// `c` when the text table allows it, the replacement character otherwise.
fn safe_char(c: char) -> char {
    if class(u32::from(c)) == TextClass::Allowed {
        c
    } else {
        REPLACEMENT
    }
}

/// The level of a message: the word that tags it. `warn` joins when its first producer does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Level {
    /// `error`: the command stopped, or the input was refused.
    Error,
    /// `ok`: the run wrote its output (the result line).
    Ok,
    /// `note`: what changed in the output.
    Note,
}

impl Level {
    /// The tag word, in its role.
    fn tag(self) -> Text {
        match self {
            Self::Error => Text::of(Role::Error, "error"),
            Self::Ok => Text::of(Role::Ok, "ok"),
            Self::Note => Text::of(Role::Note, "note"),
        }
    }
}

/// The label of a row: printed as `label: text`. The words are the renderer's, so the colon is never typed twice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Label(Cow<'static, str>);

impl Label {
    /// `why`: the limit or rule that explains a refusal.
    pub(crate) const WHY: Self = Self(Cow::Borrowed("why"));
    /// `change`: the setting or action that changes the outcome.
    pub(crate) const CHANGE: Self = Self(Cow::Borrowed("change"));
    /// `key`: the policy key a file error is about.
    pub(crate) const KEY: Self = Self(Cow::Borrowed("key"));
    /// `valid`: the choices the value may take.
    pub(crate) const VALID: Self = Self(Cow::Borrowed("valid"));
    /// `example`: a command line that works.
    pub(crate) const EXAMPLE: Self = Self(Cow::Borrowed("example"));

    /// `valid <what>`: the choices of a named list, such as `valid topics`.
    pub(crate) fn valid_of(what: &'static str) -> Self {
        Self(Cow::Owned(String::from("valid ") + what))
    }

    fn text(&self) -> Text {
        Text::of(Role::Key, self.0.clone())
    }
}

/// One row of a message: an optional label, its text, and the rows nested one indent deeper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    label: Option<Label>,
    text: Text,
    items: Vec<Row>,
}

impl Row {
    /// A row without nested rows.
    pub(crate) const fn new(label: Option<Label>, text: Text) -> Self {
        Self {
            label,
            text,
            items: Vec::new(),
        }
    }

    /// The row as one text, its label first (`label: text`).
    pub(crate) fn as_text(&self) -> Text {
        match &self.label {
            Some(label) => label.text().then(Role::Text, ": ").and(self.text.clone()),
            None => self.text.clone(),
        }
    }

    /// The rows nested under this one.
    pub(crate) fn items(&self) -> &[Row] {
        &self.items
    }
}

/// A message: its level and code, what happened, and the rows that say why and what to change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Message {
    level: Level,
    code: Cow<'static, str>,
    what: Text,
    rows: Vec<Row>,
}

impl Message {
    /// A message with no rows yet.
    pub(crate) fn new(level: Level, code: impl Into<Cow<'static, str>>, what: Text) -> Self {
        Self {
            level,
            code: code.into(),
            what,
            rows: Vec::new(),
        }
    }

    /// A labelled row: `why: …`, `change: …`, `valid topics: …`.
    pub(crate) fn row(self, label: Label, text: Text) -> Self {
        self.push(Row::new(Some(label), text))
    }

    /// An unlabelled hint, dimmed: `did you mean disarm?`.
    pub(crate) fn hint(self, text: Text) -> Self {
        self.push(Row::new(None, text.in_role(Role::Hint)))
    }

    /// An unlabelled plain row, one indent deep.
    pub(crate) fn say(self, text: Text) -> Self {
        self.push(Row::new(None, text))
    }

    /// A row with rows nested under it: one alternative of a list, or the items of a list.
    pub(crate) fn nested(self, head: Text, items: Vec<Row>) -> Self {
        self.push(Row {
            label: None,
            text: head,
            items,
        })
    }

    fn push(mut self, row: Row) -> Self {
        self.rows.push(row);
        self
    }

    /// The first line: the level's tag, the code in brackets, then what happened.
    pub(crate) fn head(&self) -> Text {
        self.level
            .tag()
            .then(Role::Text, "[")
            .then(Role::Code, self.code.clone())
            .then(Role::Text, "]: ")
            .and(self.what.clone())
    }

    /// The rows under the head, in order.
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }
}

/// One block of a document. A message and code lines are the first two; a line of text, pairs and a table are laid out
/// in columns by the renderer; a section is a heading with the blocks under it, one indent deeper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Block {
    /// A message: the tagged head and its rows, wrapped to the stream's width.
    Message(Message),
    /// Lines printed as they are, never wrapped: commands to copy, and clap's own help.
    Code(Vec<Text>),
    /// One line of text, wrapped to the stream's width.
    Line(Text),
    /// Keys, each with its value after it, the keys aligned in one column.
    Pairs(Vec<(Text, Text)>),
    /// Cells in rows, aligned in columns; a cell is wrapped inside its column when the stream has a width.
    Table(Table),
    /// A heading, printed in the key role, then the blocks under it, one indent deeper.
    Section(Text, Doc),
}

/// Rows of cells. Each cell is one `Text`; the renderer aligns the columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Table(Vec<Vec<Text>>);

impl Table {
    /// A table of `rows`.
    pub(crate) fn new(rows: Vec<Vec<Text>>) -> Self {
        Self(rows)
    }

    /// The rows, in order.
    pub(super) fn rows(&self) -> &[Vec<Text>] {
        &self.0
    }
}

/// A block and the lowest verbosity that prints it: a block whose level is above the run's is dropped.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Shown {
    at: Verbosity,
    block: Block,
}

/// A document: the blocks a command prints, in order, each with its verbosity.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Doc(Vec<Shown>);

impl Doc {
    /// This document with one more block, printed at `at` and above.
    pub(crate) fn with(mut self, at: Verbosity, block: Block) -> Self {
        self.0.push(Shown { at, block });
        self
    }

    /// This document with the blocks of `other` after its own.
    pub(crate) fn and(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    /// The blocks a run at `verbosity` prints, in order.
    pub(crate) fn blocks(&self, verbosity: Verbosity) -> impl Iterator<Item = &Block> + '_ {
        self.0
            .iter()
            .filter(move |shown| shown.at <= verbosity)
            .map(|shown| &shown.block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A span replaces every character the table refuses (C0, bidi overrides, U+009D, OSC's ESC) and keeps the rest.
    #[test]
    fn dx_2_a_span_replaces_what_the_text_table_refuses() {
        let hostile = "ok\u{1b}]8;;x\u{7}\u{202e}\u{9d}é";
        let shown = Text::plain(hostile).paint(Mode::Plain);
        assert_eq!(shown, "ok\u{FFFD}]8;;x\u{FFFD}\u{FFFD}\u{FFFD}é");
    }

    /// A span longer than the cap is cut to it, the last character an ellipsis.
    #[test]
    fn dx_2_a_span_is_cut_at_512_characters_with_an_ellipsis() {
        let long = vec!["a"; 600].concat();
        let shown = Text::plain(long).paint(Mode::Plain);
        assert_eq!(shown.chars().count(), MAX_SPAN_CHARS);
        assert!(shown.ends_with(ELLIPSIS));
    }
}
