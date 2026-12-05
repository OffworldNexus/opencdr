//! The text filter of an honest decoder (design §4.7, IMG-4).
//!
//! The verifier's predicate (NFC, bidi containment, the Unicode tables) is the real rule, and it
//! refuses a whole stream whose field fails. This filter runs before a value is emitted and drops
//! on doubt: a field it cannot vouch for is dropped, never rewritten. It is deliberately narrower
//! than the verifier's predicate, so every text it keeps is one the verifier also accepts.

/// Whether `bytes` is a metadata text this build keeps: valid UTF-8, not empty, and every
/// character is printable ASCII or a Latin letter of the Latin-1 and Latin Extended blocks (no
/// combining marks, no controls, no bidi or format characters, no other scripts).
#[must_use]
pub fn is_valid_text(bytes: &[u8]) -> bool {
    let Ok(text) = core::str::from_utf8(bytes) else {
        return false;
    };
    !text.is_empty() && text.chars().all(allowed_character)
}

fn allowed_character(character: char) -> bool {
    match character {
        ' '..='~' => true,
        '\u{00C0}'..='\u{00FF}' => character != '\u{00D7}' && character != '\u{00F7}',
        '\u{0100}'..='\u{024F}' => true,
        _ => false,
    }
}
