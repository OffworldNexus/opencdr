//! The text predicate of `images-ir.md` §4.7 as hand-written vectors: one refused value and its accepted twin per rule,
//! through a camera-make frame (field 1, 64 bytes) and the other text caps. The verdicts are written from the spec, not
//! from either verifier; the generated text streams (`text_edges.rs`) carry no expectation.

use super::Vector;
use super::bytes::{keep_all, text_meta};
use super::meta_rules::{one_meta, verdict_label};

/// The text vectors: every rule of the predicate, its caps, and the malformed UTF-8 shapes.
#[must_use]
pub fn all() -> Vec<Vector> {
    let cases: Vec<(&str, Vec<u8>, bool)> = vec![
        ("length_zero", Vec::new(), false),
        ("length_cap_64", vec![b'a'; 64], true),
        ("length_cap_65", vec![b'a'; 65], false),
        ("plain_ascii", b"Canon".to_vec(), true),
        // `NFC_Quick_Check = Maybe` (U+0301): refused by both verifiers until the pair table admits non-composing marks
        // (issue #178, ir-proofs §3). Replace this case, not the expectation, when that table lands.
        (
            "nfc_maybe_mark_until_issue_178",
            "e\u{0301}".as_bytes().to_vec(),
            false,
        ),
        ("overlong_utf8", vec![0xC0, 0xAF], false),
        ("utf8_surrogate", vec![0xED, 0xA0, 0x80], false),
        (
            "utf8_above_unicode_maximum",
            vec![0xF4, 0x90, 0x80, 0x80],
            false,
        ),
        ("utf8_truncated_sequence", vec![0xE2, 0x80], false),
        ("nul_control", b"a\0b".to_vec(), false),
        ("c1_control_nel", vec![b'a', 0xC2, 0x85], false),
        ("bidi_override_rlo", "a\u{202E}b".as_bytes().to_vec(), false),
        ("lrm_mark", "a\u{200E}b".as_bytes().to_vec(), true),
        (
            "isolate_closed",
            "\u{2066}a\u{2069}".as_bytes().to_vec(),
            true,
        ),
        ("isolate_open", "\u{2066}a".as_bytes().to_vec(), false),
        ("stray_pdi", "a\u{2069}".as_bytes().to_vec(), false),
        ("isolate_depth_four", nested_isolates(4), true),
        ("isolate_depth_five", nested_isolates(5), false),
        (
            "zwj_after_virama",
            "\u{0915}\u{094D}\u{200D}\u{0937}".as_bytes().to_vec(),
            true,
        ),
        (
            "zwj_without_virama",
            "a\u{200D}b".as_bytes().to_vec(),
            false,
        ),
        (
            "zwnj_in_joining_context",
            "\u{06CC}\u{200C}\u{0647}".as_bytes().to_vec(),
            true,
        ),
        (
            "zwnj_without_joining",
            "a\u{200C}b".as_bytes().to_vec(),
            false,
        ),
        (
            "zwnj_joins_left_only",
            "\u{06CC}\u{200C}a".as_bytes().to_vec(),
            false,
        ),
        (
            "zwnj_joins_right_only",
            "a\u{200C}\u{0647}".as_bytes().to_vec(),
            false,
        ),
        (
            "emoji_selector_after_base",
            "\u{2764}\u{FE0F}".as_bytes().to_vec(),
            true,
        ),
        (
            "selector_after_non_base",
            "a\u{FE0F}".as_bytes().to_vec(),
            false,
        ),
        (
            "selector_vs1",
            "\u{2764}\u{FE00}".as_bytes().to_vec(),
            false,
        ),
        (
            "selector_supplementary",
            "\u{2764}\u{E0100}".as_bytes().to_vec(),
            false,
        ),
        (
            "canonical_order",
            "\u{0E01}\u{0E38}\u{0E48}".as_bytes().to_vec(),
            true,
        ),
        (
            "canonical_order_violated",
            "\u{0E01}\u{0E48}\u{0E38}".as_bytes().to_vec(),
            false,
        ),
        ("noncharacter", "\u{FFFE}".as_bytes().to_vec(), false),
        ("soft_hyphen", "\u{00AD}".as_bytes().to_vec(), false),
        ("zero_width_space", "a\u{200B}b".as_bytes().to_vec(), false),
        ("byte_order_mark", "\u{FEFF}a".as_bytes().to_vec(), false),
        (
            "unassigned_code_point",
            "a\u{0378}".as_bytes().to_vec(),
            false,
        ),
    ];
    let mut out: Vec<Vector> = cases
        .into_iter()
        .map(|(rule, bytes, accepted)| {
            one_meta(
                format!("img_4_text_{rule}_{}", verdict_label(accepted)),
                keep_all(),
                text_meta(1, &bytes),
                accepted,
            )
        })
        .collect();
    // The caps of the other text fields: artist 256 bytes, description 1024.
    let caps: [(&str, u16, usize, bool); 4] = [
        ("artist_cap_256", 4, 256, true),
        ("artist_cap_257", 4, 257, false),
        ("description_cap_1024", 6, 1024, true),
        ("description_cap_1025", 6, 1025, false),
    ];
    for (rule, field, length, accepted) in caps {
        out.push(one_meta(
            format!("img_4_text_{rule}_{}", verdict_label(accepted)),
            keep_all(),
            text_meta(field, &vec![b'a'; length]),
            accepted,
        ));
    }
    out
}

/// `depth` opening isolates, one letter, then `depth` closers.
fn nested_isolates(depth: usize) -> Vec<u8> {
    let mut out = String::new();
    for _ in 0..depth {
        out.push('\u{2066}');
    }
    out.push('a');
    for _ in 0..depth {
        out.push('\u{2069}');
    }
    out.into_bytes()
}
