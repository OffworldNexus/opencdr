//! The text filter of an honest decoder (design §4.7, IMG-4, ADR-0004 decision 9).
//!
//! The verifier's predicate (`textOk` in `proofs/OpenCDR/IR/Text.lean`: the allowed table, the bidi and
//! invisible rules, canonical ordering and isolate balance) is the authority, and it refuses a whole
//! stream whose field fails. This filter runs before a value is emitted and drops on doubt: a field it
//! cannot vouch for is dropped, never rewritten.
//!
//! It is the conservative courtesy of the honest decoder, a strict subset of the verifier's predicate:
//! a text it keeps has only code points the verifier's `Allowed` class admits (assigned, not hard-denied,
//! not a context-set character such as a bidi mark, an isolate, a joiner or a variation selector), and
//! only starters (combining class `0`), so canonical ordering holds trivially and no isolate can open.
//! Confusables and every other text the verifier accepts are dropped here; issue #174's shared predicate
//! may widen this filter, never past the verifier.

use opencdr_ir::tables::text::{TextClass, class, combining_class};

/// Whether `bytes` is a metadata text this decoder keeps: well-formed UTF-8 (shortest form, no surrogates,
/// which `str` refuses), not empty, and every code point is an `Allowed` starter.
#[must_use]
pub fn is_valid_text(bytes: &[u8]) -> bool {
    let Ok(text) = core::str::from_utf8(bytes) else {
        return false;
    };
    !text.is_empty()
        && text.chars().all(|character| {
            let cp = u32::from(character);
            class(cp) == TextClass::Allowed && combining_class(cp) == 0
        })
}

#[cfg(test)]
mod tests {
    use super::is_valid_text;

    #[test]
    fn img_4_plain_latin_and_cjk_are_kept_and_marks_and_controls_are_dropped() {
        assert!(is_valid_text("Müller 漢字".as_bytes()));
        assert!(!is_valid_text("e\u{0301}".as_bytes()), "a combining mark");
        assert!(!is_valid_text(b"a\x00b"), "a NUL");
        assert!(!is_valid_text("a\u{202E}b".as_bytes()), "an override");
        assert!(!is_valid_text(b""), "an empty text");
        assert!(!is_valid_text(&[0xED, 0xA0, 0x80]), "a surrogate in UTF-8");
        assert!(!is_valid_text(&[0xC0, 0x80]), "an overlong sequence");
    }
}
