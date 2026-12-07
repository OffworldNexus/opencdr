//! The text classes of the metadata text predicate (ADR-0002 decision 5, ADR-0004 decision 9): the one
//! public owner of the code-point classification that the position rules start from.
//!
//! The order is the spec's (`Text.lean`, `okAt` and `hardDeny`): the context set is dispatched first,
//! the hard-deny list and the surrogate, noncharacter and range rules come next, and the tables decide
//! the rest.

#[cfg(any(test, feature = "testkit"))]
use super::Joining;
use super::{lookup, v1};

/// What the spec says about one code point, before the position rules apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextClass {
    /// Allowed by `Tables.v1`: an assigned code point with `NFC_Quick_Check = Yes`, outside the denied sets.
    Allowed,
    /// `NFC_Quick_Check = Maybe` (#178): admitted only where the spec's `maybeOk` holds. The Rust reference decides
    /// that (`reference::text`); the honest decoder's filter keeps `Allowed` only, so it refuses this class.
    Maybe,
    /// Admitted or refused by its position (ZWJ, ZWNJ, bidi marks, isolates, PDI, variation selectors).
    Context,
    /// Refused whatever the tables say: the hard-deny list, surrogates, noncharacters and anything above U+10FFFF.
    HardDenied,
    /// Not allowed by the tables: unassigned, or outside every set above.
    Disallowed,
}

/// The context set of `okAt` (`Text.lean`): ZWNJ, ZWJ, LRM, RLM, ALM, LRI, RLI, FSI, PDI, VS15 and VS16.
pub(crate) const CONTEXT: [u32; 11] = [
    0x200C, 0x200D, 0x200E, 0x200F, 0x061C, 0x2066, 0x2067, 0x2068, 0x2069, 0xFE0E, 0xFE0F,
];

/// `hardDenyRanges` of `Text.lean`, copied once. The tests check it, with the context set, against the
/// generated invisible set (`v1::INVISIBLE`), and `proofs/OpenCDR/IR/AuditCases.lean` checks it in Lean.
#[rustfmt::skip]
pub(crate) const HARD_DENY: &[(u32, u32)] = &[
    (0x0000, 0x001F), (0x007F, 0x009F), (0x00AD, 0x00AD), (0x034F, 0x034F), (0x0600, 0x0605),
    (0x061C, 0x061C), (0x06DD, 0x06DD), (0x070F, 0x070F), (0x0890, 0x0891), (0x08E2, 0x08E2),
    (0x115F, 0x1160), (0x17B4, 0x17B5), (0x180B, 0x180F), (0x200B, 0x200F), (0x2028, 0x202E),
    (0x2060, 0x206F), (0x3164, 0x3164), (0xFE00, 0xFE0F), (0xFEFF, 0xFEFF), (0xFFA0, 0xFFA0),
    (0xFFF0, 0xFFFB), (0x110BD, 0x110BD), (0x110CD, 0x110CD), (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3), (0x1D173, 0x1D17A), (0xE0000, 0xE0FFF),
];

/// Classifies `cp`: the context set, then the hard deny, then the tables.
#[must_use]
pub fn class(cp: u32) -> TextClass {
    if CONTEXT.contains(&cp) {
        TextClass::Context
    } else if hard_denied(cp) {
        TextClass::HardDenied
    } else if lookup::contains(v1::ALLOWED, cp) {
        TextClass::Allowed
    } else if lookup::contains(v1::MAYBE, cp) {
        TextClass::Maybe
    } else {
        TextClass::Disallowed
    }
}

/// The canonical combining class of `cp` (`Tables.v1`'s `CCC`): `0` for a starter, which every code point the
/// table does not list is. An honest decoder keeps only starters, so no canonical reordering is ever needed.
#[must_use]
pub fn combining_class(cp: u32) -> u8 {
    lookup::value_of(v1::CCC, cp).unwrap_or(0)
}

/// The joining type of `cp` (`DerivedJoiningType.txt`): `U` when no row lists it. Read only by the Rust reference
/// verifier's ZWNJ rule (#133), so it exists in testkit and test builds only.
#[cfg(any(test, feature = "testkit"))]
pub(crate) fn joining(cp: u32) -> Joining {
    lookup::value_of(v1::JOINING, cp).unwrap_or(Joining::U)
}

/// Whether `cp` is an emoji base of a standardised text/emoji variation sequence (the 371 bases of
/// `emoji-variation-sequences.txt`): the only code points a U+FE0E or U+FE0F may follow. Read only by the reference
/// verifier, so testkit and test builds only.
#[cfg(any(test, feature = "testkit"))]
pub(crate) fn is_emoji_vs_base(cp: u32) -> bool {
    lookup::contains(v1::EMOJI_VS_BASES, cp)
}

/// Whether `a` directly followed by `b` composes under NFC (`Tables.composes` of `Text.lean`): Hangul arithmetic, or a
/// row of `COMPOSING`. Read only by the reference's `maybeOk` (#133, #178), so testkit and test builds only.
#[cfg(any(test, feature = "testkit"))]
pub(crate) fn composes(a: u32, b: u32) -> bool {
    hangul_composes(a, b) || lookup::contains_pair(v1::COMPOSING, a, b)
}

/// Whether `cp` is a starter with a canonical decomposition, or a Hangul syllable (`Tables.decomposable`). Read only by
/// the reference's `maybeOk`, so testkit and test builds only.
#[cfg(any(test, feature = "testkit"))]
pub(crate) fn decomposable(cp: u32) -> bool {
    lookup::contains(v1::DECOMPOSABLE, cp)
}

/// Hangul composition by arithmetic (`hangulComposes` of `Text.lean`): a leading consonant and a vowel make an LV
/// syllable, and an LV syllable and a trailing consonant make an LVT syllable.
#[cfg(any(test, feature = "testkit"))]
fn hangul_composes(a: u32, b: u32) -> bool {
    let leading = (0x1100..=0x1112).contains(&a) && (0x1161..=0x1175).contains(&b);
    let trailing = (0xAC00..=0xD7A3).contains(&a)
        && a.checked_sub(0xAC00).is_some_and(|offset| offset % 28 == 0)
        && (0x11A8..=0x11C2).contains(&b);
    leading || trailing
}

/// `hardDeny` of `Text.lean`: the list, surrogates, noncharacters and anything above U+10FFFF.
fn hard_denied(cp: u32) -> bool {
    cp >= 0x0011_0000
        || (0xD800..=0xDFFF).contains(&cp)
        || is_noncharacter(cp)
        || lookup::contains(HARD_DENY, cp)
}

/// `Noncharacter_Code_Point`: U+FDD0..U+FDEF and the last two code points of every plane.
fn is_noncharacter(cp: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&cp) || (cp & 0xFFFE) == 0xFFFE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn img_4_composes_follows_the_hangul_arithmetic_and_the_composing_rows() {
        assert!(composes(0x1100, 0x1161));
        assert!(composes(0xAC00, 0x11A8));
        assert!(!composes(0xAC01, 0x11A8));
        assert!(composes(0x09C7, 0x09BE));
        assert!(!composes(0x0995, 0x09BE));
        assert!(composes(0x0065, 0x0323));
        assert!(!composes(0x0071, 0x0301));
    }

    #[test]
    fn img_4_decomposable_starters_are_the_precomposed_letters_and_the_hangul_syllables() {
        assert!(decomposable(0x00E9));
        assert!(decomposable(0xAC00));
        assert!(decomposable(0xD7A3));
        assert!(!decomposable(0x0065));
        assert!(!decomposable(0x0995));
    }

    #[test]
    fn img_4_plain_letters_are_allowed() {
        assert_eq!(class(0x0041), TextClass::Allowed);
        assert_eq!(class(0x0020), TextClass::Allowed);
    }

    #[test]
    fn img_4_position_dependent_controls_are_context() {
        for cp in CONTEXT {
            assert_eq!(class(cp), TextClass::Context, "U+{cp:04X}");
        }
    }

    #[test]
    fn img_4_controls_format_characters_and_bidi_overrides_are_hard_denied() {
        for cp in [
            0x0000, 0x0085, 0x00AD, 0x202A, 0x202E, 0x2028, 0x2060, 0x3164, 0xFEFF, 0xE0001,
        ] {
            assert_eq!(class(cp), TextClass::HardDenied, "U+{cp:04X}");
        }
    }

    #[test]
    fn wall_1_surrogates_noncharacters_and_out_of_range_values_are_hard_denied() {
        for cp in [
            0xD800,
            0xDFFF,
            0xFDD0,
            0xFFFE,
            0xFFFF,
            0x0010_FFFE,
            0x0010_FFFF,
            0x0011_0000,
        ] {
            assert_eq!(class(cp), TextClass::HardDenied, "U+{cp:04X}");
        }
    }

    #[test]
    fn img_4_maybe_code_points_classify_as_maybe_and_never_as_allowed() {
        // `NFC_QC = Maybe` (#178): U+0301 (a combining acute) and U+09BE (a Bengali vowel sign) are Maybe; the
        // honest filter keeps only Allowed, so these are refused there. U+0995 is a plain letter: Allowed.
        assert_eq!(class(0x0301), TextClass::Maybe);
        assert_eq!(class(0x09BE), TextClass::Maybe);
        assert_eq!(class(0x0995), TextClass::Allowed);
        // U+0378 is unassigned: Disallowed, not Maybe.
        assert_eq!(class(0x0378), TextClass::Disallowed);
    }

    #[test]
    fn img_4_every_maybe_range_is_maybe_at_its_edges_and_never_allowed() {
        for &(lo, hi) in v1::MAYBE {
            for cp in [lo, hi] {
                assert_eq!(class(cp), TextClass::Maybe, "U+{cp:04X}");
            }
        }
    }

    #[test]
    fn img_4_hard_deny_list_is_sorted_so_the_search_is_valid() {
        for pair in HARD_DENY.windows(2) {
            let [(_, first_hi), (second_lo, _)] = pair else {
                panic!("windows(2) yields pairs");
            };
            assert!(
                first_hi < second_lo,
                "hard-deny ranges overlap or are out of order"
            );
        }
    }

    #[test]
    fn img_4_hard_deny_list_and_context_set_cover_exactly_the_generated_invisible_set() {
        for cp in 0..0x0011_0000_u32 {
            let spec = lookup::contains(HARD_DENY, cp) || CONTEXT.contains(&cp);
            let generated = lookup::contains(v1::INVISIBLE, cp);
            assert_eq!(spec, generated, "U+{cp:04X}: spec {spec}, UCD {generated}");
        }
    }
}
