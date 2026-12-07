//! The metadata text predicate (images-ir §4.7, ADR-0004 decision 9), written from `Text.lean`: `okAt` decides
//! each code point from its neighbours, `canonicallyOrdered` and `isolatesBalanced` the whole string. The length
//! cap is the caller's (`meta.rs`), checked before this runs.

use crate::tables::Joining;
use crate::tables::text::{self, TextClass};

const LRM: u32 = 0x200E;
const RLM: u32 = 0x200F;
const ALM: u32 = 0x061C;
const LRI: u32 = 0x2066;
const RLI: u32 = 0x2067;
const FSI: u32 = 0x2068;
const PDI: u32 = 0x2069;
const ZWNJ: u32 = 0x200C;
const ZWJ: u32 = 0x200D;
const VS15: u32 = 0xFE0E;
const VS16: u32 = 0xFE0F;

/// The canonical combining class of a virama (`VIRAMA_CCC` in `Text.lean`).
const VIRAMA: u8 = 9;
/// The deepest isolate nesting one field may carry (`MAX_ISOLATE_DEPTH`).
const MAX_ISOLATE_DEPTH: usize = 4;

/// The text predicate on a field's bytes: well-formed UTF-8 (`from_utf8` accepts exactly the sequences of
/// Table 3-7, the spec's `utf8Decode`), then the code-point rules.
pub(super) fn admits(bytes: &[u8]) -> bool {
    let Ok(text) = core::str::from_utf8(bytes) else {
        return false;
    };
    let mut cps: Vec<u32> = Vec::new();
    if cps.try_reserve_exact(bytes.len()).is_err() {
        return false;
    }
    cps.extend(text.chars().map(u32::from));
    positions_ok(&cps) && canonically_ordered(&cps) && isolates_balanced(&cps)
}

/// `allOkAt` of `Text.lean`: every code point is admitted at its position.
fn positions_ok(cps: &[u32]) -> bool {
    cps.iter()
        .enumerate()
        .all(|(index, &cp)| ok_at(cps, index, cp))
}

/// `okAt`: whether `cp`, at `index`, may stand between its neighbours.
fn ok_at(cps: &[u32], index: usize, cp: u32) -> bool {
    let before = index
        .checked_sub(1)
        .and_then(|previous| cps.get(previous).copied());
    match cp {
        ZWJ => virama_before(before),
        ZWNJ => virama_before(before) || (joins_left(cps, index) && joins_right(cps, index)),
        VS15 | VS16 => before.is_some_and(text::is_emoji_vs_base),
        LRM | RLM | ALM | LRI | RLI | FSI | PDI => true,
        _ => text::class(cp) == TextClass::Allowed,
    }
}

fn virama_before(before: Option<u32>) -> bool {
    before.is_some_and(|cp| text::combining_class(cp) == VIRAMA)
}

/// RFC 5892 A.1, left: skipping transparent code points backwards, the nearest one is `L` or `D`.
fn joins_left(cps: &[u32], index: usize) -> bool {
    let Some(before) = cps.get(..index) else {
        return false;
    };
    before
        .iter()
        .rev()
        .find(|&&cp| text::joining(cp) != Joining::T)
        .is_some_and(|&cp| matches!(text::joining(cp), Joining::L | Joining::D))
}

/// RFC 5892 A.1, right: skipping transparent code points forwards, the nearest one is `R` or `D`.
fn joins_right(cps: &[u32], index: usize) -> bool {
    let Some(after) = index.checked_add(1).and_then(|start| cps.get(start..)) else {
        return false;
    };
    after
        .iter()
        .find(|&&cp| text::joining(cp) != Joining::T)
        .is_some_and(|&cp| matches!(text::joining(cp), Joining::R | Joining::D))
}

/// `canonicallyOrdered`: a non-starter never follows a code point of a higher combining class.
fn canonically_ordered(cps: &[u32]) -> bool {
    let mut previous = 0_u8;
    cps.iter().all(|&cp| {
        let class = text::combining_class(cp);
        let ordered = class == 0 || previous <= class;
        previous = class;
        ordered
    })
}

/// `isolatesBalanced`: every opening isolate is closed later, every closer closes one, depth stays `<= 4`.
fn isolates_balanced(cps: &[u32]) -> bool {
    let mut depth: usize = 0;
    for &cp in cps {
        match cp {
            LRI | RLI | FSI => match depth.checked_add(1) {
                Some(next) if next <= MAX_ISOLATE_DEPTH => depth = next,
                _ => return false,
            },
            PDI => match depth.checked_sub(1) {
                Some(next) => depth = next,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0
}
