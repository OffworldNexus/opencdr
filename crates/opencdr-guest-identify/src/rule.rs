//! The identify rule (design §4.3): three precedence groups over the first 256 bytes, the first match
//! wins, so a polyglot always routes the same way.
//!
//! 1. offset-0 magic numbers (`magic`), where CR2 precedes TIFF;
//! 2. the ISOBMFF `ftyp` brands (`isobmff`);
//! 3. the SVG prologue token scan (`svg`), only when nothing binary matched.

use opencdr_core::FormatId;

use crate::{isobmff::match_isobmff, magic::match_magic, svg::match_svg};

/// The number of bytes identification reads: the input's first 256 bytes, at most.
pub const PREFIX_LEN: usize = opencdr_core::IDENTIFY_PREFIX_BYTES;

/// Names the format of `prefix`, reading at most its first [`PREFIX_LEN`] bytes in one forward pass
/// with fixed work. `None` covers unknown, empty and short input; it never panics.
#[must_use]
pub fn identify(prefix: &[u8]) -> Option<FormatId> {
    let bytes = prefix.get(..PREFIX_LEN).unwrap_or(prefix);
    match_magic(bytes)
        .or_else(|| match_isobmff(bytes))
        .or_else(|| match_svg(bytes))
}
