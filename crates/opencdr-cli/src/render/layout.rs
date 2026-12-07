//! The renderer (design §1 and §5): one document becomes text for one stream's look. A message is wrapped with textwrap,
//! whose width is ANSI-aware, so a styled line wraps where its plain text does. A code line is printed as it is.
//! `INDENT` is the only layout constant here: no column is aligned by hand.

use textwrap::Options;

use super::colour::{Look, Mode};
use super::doc::{Block, Doc, Message, Row};
use crate::args::Verbosity;

/// The indent of a message's continuation lines and of its nested rows.
pub(super) const INDENT: &str = "  ";

/// The text of every block a run at `verbosity` prints, each line ending in a newline.
pub(crate) fn render(doc: &Doc, verbosity: Verbosity, look: Look) -> String {
    let mut out = String::new();
    for block in doc.blocks(verbosity) {
        out.push_str(&block_text(block, look));
    }
    out
}

fn block_text(block: &Block, look: Look) -> String {
    match block {
        Block::Message(message) => message_text(message, look),
        Block::Code(lines) => {
            let mut text = String::new();
            for line in lines {
                text.push_str(&line.paint(look.mode));
                text.push('\n');
            }
            text
        }
    }
}

/// A message: its head, then each row, then a newline. The head's continuation lines take `INDENT`.
fn message_text(message: &Message, look: Look) -> String {
    let mut text = wrap(&message.head().paint(look.mode), look.width, "", INDENT);
    for row in message.rows() {
        text.push('\n');
        text.push_str(&row_text(row, look.mode, look.width));
    }
    text.push('\n');
    text
}

/// A row and the rows nested under it, one indent deeper. The nested rows are wrapped to the narrower width they have.
fn row_text(row: &Row, mode: Mode, width: Option<u16>) -> String {
    let own = wrap(&row.line(mode), width, INDENT, INDENT);
    if row.items().is_empty() {
        return own;
    }
    let items: Vec<String> = row
        .items()
        .iter()
        .map(|item| row_text(item, mode, narrower(width)))
        .collect();
    format!("{own}\n{}", textwrap::indent(&items.join("\n"), INDENT))
}

/// `text` wrapped to `width` columns: `first` before its first line and `rest` before the others. A stream with no
/// width (a pipe) gets the text as one line.
fn wrap(text: &str, width: Option<u16>, first: &str, rest: &str) -> String {
    match width {
        None => format!("{first}{text}"),
        Some(columns) => {
            let options = Options::new(usize::from(columns).max(1))
                .initial_indent(first)
                .subsequent_indent(rest);
            textwrap::wrap(text, options).join("\n")
        }
    }
}

/// The width left for a nested row: the stream's width less one indent.
fn narrower(width: Option<u16>) -> Option<u16> {
    let indent = u16::try_from(INDENT.len()).unwrap_or(0);
    width.map(|columns| columns.saturating_sub(indent))
}
