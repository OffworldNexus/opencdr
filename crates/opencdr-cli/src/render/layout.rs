//! The renderer (design §1 and §5): one document becomes text for one stream's look. Prose (a line, a message, a heading, a
//! table cell) is wrapped by textwrap, whose width is ANSI-aware, but always over the spans of a `Text`: each wrapped line
//! is painted from the spans it covers, so a style closes on the line it opens and opens again on the next. A table is
//! laid out by tabled (`table.rs`). A code line is printed as it is, and a section indents its blocks. `INDENT` and `GAP`
//! are the only layout constants: no column is aligned by hand.

use textwrap::Options;

use super::colour::{Look, Mode};
use super::doc::{Block, Doc, Message, Role, Row, Text};
use super::palette;
use super::table::grid;
use crate::args::Verbosity;

/// The indent of a message's continuation lines, of its nested rows and of the blocks under a section.
pub(super) const INDENT: &str = "  ";
/// The spaces after a table's column, except the last: the gap between two columns.
pub(super) const GAP: usize = 2;
/// The narrowest stream a table is wrapped to. Below it a table is printed unwrapped: a column too narrow for its words
/// would lose them, and the text must never vanish.
const MIN_TABLE_WIDTH: u16 = 20;

/// The text of every block a run at `verbosity` prints, each line ending in a newline.
pub(crate) fn render(doc: &Doc, verbosity: Verbosity, look: Look) -> String {
    blocks_text(doc, verbosity, look)
}

/// The text of the blocks of `doc` that `verbosity` shows, in order.
fn blocks_text(doc: &Doc, verbosity: Verbosity, look: Look) -> String {
    doc.blocks(verbosity)
        .map(|block| block_text(block, verbosity, look))
        .collect()
}

fn block_text(block: &Block, verbosity: Verbosity, look: Look) -> String {
    match block {
        Block::Message(message) => message_text(message, look),
        Block::Code(lines) => lines
            .iter()
            .map(|line| newline(trim_end_visible(&line.paint(look.mode))))
            .collect(),
        Block::Line(text) => newline(wrap(text, look.width, look.mode, "", "")),
        Block::Pairs(pairs) => {
            let rows: Vec<Vec<Text>> = pairs
                .iter()
                .map(|(key, value)| vec![key.clone(), value.clone()])
                .collect();
            table_text(&rows, look)
        }
        Block::Table(table) => table_text(table.rows(), look),
        Block::Section(heading, body) => section_text(heading, body, verbosity, look),
    }
}

/// `text` with a newline after it.
fn newline(mut text: String) -> String {
    text.push('\n');
    text
}

/// The lines of a table laid out by tabled, each trimmed of the spaces that end it. A table with no rows prints nothing.
fn table_text(rows: &[Vec<Text>], look: Look) -> String {
    if rows.is_empty() {
        return String::new();
    }
    grid(rows, look.mode, table_width(look.width))
        .lines()
        .map(|line| newline(trim_end_visible(line)))
        .collect()
}

/// The columns a table wraps to: the stream's width, when it is wide enough for a table to keep its text.
fn table_width(width: Option<u16>) -> Option<usize> {
    width
        .filter(|columns| *columns >= MIN_TABLE_WIDTH)
        .map(usize::from)
}

/// A section: its heading in the key role, wrapped to the stream, then its blocks one indent deeper, at the width left
/// after the indent.
fn section_text(heading: &Text, body: &Doc, verbosity: Verbosity, look: Look) -> String {
    let inner = Look {
        width: narrower(look.width),
        ..look
    };
    let heading = heading.clone().in_role(Role::Key);
    let mut text = newline(wrap(&heading, look.width, look.mode, "", ""));
    text.push_str(&textwrap::indent(
        &blocks_text(body, verbosity, inner),
        INDENT,
    ));
    text
}

/// A message: its head, then each row, then a newline. The head's continuation lines take `INDENT`.
fn message_text(message: &Message, look: Look) -> String {
    let mut text = wrap(&message.head(), look.width, look.mode, "", INDENT);
    for row in message.rows() {
        text.push('\n');
        text.push_str(&row_text(row, look.mode, look.width));
    }
    text.push('\n');
    text
}

/// A row and the rows nested under it, one indent deeper. The nested rows are wrapped to the narrower width they have.
fn row_text(row: &Row, mode: Mode, width: Option<u16>) -> String {
    let mut text = wrap(&row.as_text(), width, mode, INDENT, INDENT);
    if row.items().is_empty() {
        return text;
    }
    let items: Vec<String> = row
        .items()
        .iter()
        .map(|item| row_text(item, mode, narrower(width)))
        .collect();
    text.push('\n');
    text.push_str(&textwrap::indent(&items.join("\n"), INDENT));
    text
}

/// `text` wrapped to `width` columns: `first` before its first line and `rest` before the others. A stream with no width
/// (a pipe) gets the text as one line. The lines are painted from the spans they cover (`wrapped`).
fn wrap(text: &Text, width: Option<u16>, mode: Mode, first: &str, rest: &str) -> String {
    match width {
        None => [first, text.paint(mode).as_str()].concat(),
        Some(columns) => wrapped(text, usize::from(columns), first, rest, mode).join("\n"),
    }
}

/// The lines of `text` wrapped to `width` columns, each painted from the spans it covers: a style that breaks closes on
/// its line and opens again on the next. `first` precedes the first line and `rest` the others, and textwrap counts them
/// in the width. textwrap chooses the break points over the plain text; it drops only the spaces where it breaks, so
/// each line is found at or after the end of the one before.
pub(super) fn wrapped(
    text: &Text,
    width: usize,
    first: &str,
    rest: &str,
    mode: Mode,
) -> Vec<String> {
    let pieces: Vec<(Role, &str)> = text.pieces().collect();
    let plain: String = pieces.iter().map(|&(_, piece)| piece).collect();
    let options = Options::new(width.max(1))
        .initial_indent(first)
        .subsequent_indent(rest);
    let lines = textwrap::wrap(&plain, options);
    if lines.is_empty() {
        return vec![first.to_owned()];
    }
    let mut cursor = 0;
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let lead = if index == 0 { first } else { rest };
            let content = line.strip_prefix(lead).unwrap_or(line.as_ref());
            let start = plain
                .get(cursor..)
                .and_then(|tail| tail.find(content))
                .map_or(cursor, |at| cursor.saturating_add(at));
            cursor = start.saturating_add(content.len());
            [lead, painted(&pieces, start, cursor, mode).as_str()].concat()
        })
        .collect()
}

/// The bytes `start..end` of the spans' text, each piece painted in its own role.
fn painted(pieces: &[(Role, &str)], start: usize, end: usize, mode: Mode) -> String {
    let mut out = String::new();
    let mut from: usize = 0;
    for &(role, piece) in pieces {
        let to = from.saturating_add(piece.len());
        let (lo, hi) = (start.max(from), end.min(to));
        if lo < hi
            && let Some(part) = piece.get(lo.saturating_sub(from)..hi.saturating_sub(from))
        {
            out.push_str(&palette::paint(role, mode, part));
        }
        from = to;
    }
    out
}

/// The width left for a nested block: the stream's width less one indent.
fn narrower(width: Option<u16>) -> Option<u16> {
    let indent = u16::try_from(INDENT.len()).unwrap_or(0);
    width.map(|columns| columns.saturating_sub(indent))
}

/// `line` without the plain spaces that end its visible text. Escape sequences stay, so a style that closes after a space
/// still closes, and the visible text ends where its plain text does.
fn trim_end_visible(line: &str) -> String {
    let pieces = pieces(line);
    let visible_end = pieces
        .iter()
        .rposition(|piece| !is_escape(piece) && piece.as_str() != " ")
        .map_or(0, |index| index.saturating_add(1));
    pieces
        .iter()
        .enumerate()
        .filter(|(index, piece)| *index < visible_end || is_escape(piece))
        .map(|(_, piece)| piece.as_str())
        .collect()
}

/// Whether a piece is an escape sequence (a piece is one escape or one visible character).
fn is_escape(piece: &str) -> bool {
    piece.starts_with('\u{1b}')
}

/// `line` cut into its visible characters and its escape sequences, one piece each, in order.
fn pieces(line: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            pieces.push(c.to_string());
            continue;
        }
        // A CSI sequence (`ESC [`, parameters, then one final byte from `@` to `~`): the palette writes no other kind.
        let mut escape = String::from(c);
        for next in chars.by_ref() {
            escape.push(next);
            if next != '[' && ('@'..='~').contains(&next) {
                break;
            }
        }
        pieces.push(escape);
    }
    pieces
}
