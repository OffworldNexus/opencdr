//! Precedence group 3: the SVG prologue (design §4.3). A bounded token scan, one forward pass over
//! the prefix. No XML is parsed: no entity, attribute or namespace is read, and bytes compare exactly
//! and case-sensitively. Every skip moves the cursor forward, so the scan is bounded by the prefix.

use opencdr_core::FormatId;

use crate::bytes::{at, byte};

const BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// `Svg` when the prologue names an `<svg>` root, or `None`. A prologue that runs past the prefix
/// (inside a declaration or a comment) is `None`.
pub(crate) fn match_svg(bytes: &[u8]) -> Option<FormatId> {
    let mut pos = if at(bytes, 0, BOM) { BOM.len() } else { 0 };
    loop {
        pos = skip_whitespace(bytes, pos);
        if at(bytes, pos, b"<?xml")
            && byte(bytes, pos.saturating_add(5)).is_some_and(declaration_end)
        {
            pos = skip_past(bytes, pos.saturating_add(5), b"?>")?;
        } else if at(bytes, pos, b"<!--") {
            pos = skip_past(bytes, pos.saturating_add(4), b"-->")?;
        } else {
            break;
        }
    }
    if at(bytes, pos, b"<svg") && byte(bytes, pos.saturating_add(4)).is_some_and(svg_name_end) {
        return Some(FormatId::Svg);
    }
    if at(bytes, pos, b"<!DOCTYPE") {
        let name = skip_whitespace(bytes, pos.saturating_add(9));
        if name > pos.saturating_add(9)
            && at(bytes, name, b"svg")
            && byte(bytes, name.saturating_add(3)).is_some_and(doctype_name_end)
        {
            return Some(FormatId::Svg);
        }
    }
    None
}

/// What may follow `<?xml`: whitespace, or `?` (so `<?xml-stylesheet` is not a declaration).
fn declaration_end(c: u8) -> bool {
    is_whitespace(c) || c == b'?'
}

/// What may follow `<svg`: whitespace, `>`, `/` or `:` (a prefixed name).
fn svg_name_end(c: u8) -> bool {
    is_whitespace(c) || matches!(c, b'>' | b'/' | b':')
}

/// What may follow `DOCTYPE svg`: whitespace, `>` or `[`.
fn doctype_name_end(c: u8) -> bool {
    is_whitespace(c) || matches!(c, b'>' | b'[')
}

fn is_whitespace(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

fn skip_whitespace(bytes: &[u8], mut pos: usize) -> usize {
    while byte(bytes, pos).is_some_and(is_whitespace) {
        pos = pos.saturating_add(1);
    }
    pos
}

/// The offset just past the first `pattern` at or after `from`, or `None` when the prefix ends
/// first.
fn skip_past(bytes: &[u8], from: usize, pattern: &[u8]) -> Option<usize> {
    let last = bytes.len().checked_sub(pattern.len())?;
    (from..=last)
        .find(|&found| at(bytes, found, pattern))
        .map(|found| found.saturating_add(pattern.len()))
}
