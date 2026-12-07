//! Binary-search lookups over sorted, non-overlapping inclusive ranges (the generated tables in `v1`).

use core::cmp::Ordering;

/// Where `cp` falls against the inclusive range `lo..=hi`.
fn band(lo: u32, hi: u32, cp: u32) -> Ordering {
    if hi < cp {
        Ordering::Less
    } else if lo > cp {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

/// Whether `cp` lies in one of the sorted, non-overlapping inclusive `ranges`.
#[must_use]
pub(super) fn contains(ranges: &[(u32, u32)], cp: u32) -> bool {
    ranges
        .binary_search_by(|&(lo, hi)| band(lo, hi, cp))
        .is_ok()
}

/// Whether the composition rows `(b, lo, hi)` hold the pair `(a, b)`: `a` in `lo..=hi` on the row of `b`. The rows are
/// sorted by `(b, lo)` and disjoint within one `b`, so the search compares `b` first and then `a` against the range.
#[cfg(any(test, feature = "testkit"))]
#[must_use]
pub(super) fn contains_pair(rows: &[(u32, u32, u32)], a: u32, b: u32) -> bool {
    rows.binary_search_by(|&(row_b, lo, hi)| match row_b.cmp(&b) {
        Ordering::Equal => band(lo, hi, a),
        other => other,
    })
    .is_ok()
}

/// The value of the sorted, non-overlapping range that holds `cp`, if one does. The generated value tables are read
/// through this by the cross-checks and by the honest decoder's combining class ([`super::text::combining_class`]).
#[must_use]
pub(super) fn value_of<T: Copy>(ranges: &[(u32, u32, T)], cp: u32) -> Option<T> {
    let at = ranges
        .binary_search_by(|&(lo, hi, _)| band(lo, hi, cp))
        .ok()?;
    ranges.get(at).map(|&(_, _, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::v1;

    fn linear_contains(ranges: &[(u32, u32)], cp: u32) -> bool {
        ranges.iter().any(|&(lo, hi)| lo <= cp && cp <= hi)
    }

    fn linear_pair(rows: &[(u32, u32, u32)], a: u32, b: u32) -> bool {
        rows.iter()
            .any(|&(row_b, lo, hi)| row_b == b && lo <= a && a <= hi)
    }

    fn linear_value<T: Copy>(ranges: &[(u32, u32, T)], cp: u32) -> Option<T> {
        ranges
            .iter()
            .find(|&&(lo, hi, _)| lo <= cp && cp <= hi)
            .map(|&(_, _, value)| value)
    }

    /// The probes of one range: the point before it, its first and last points, and the point after it.
    fn edge_probes(lo: u32, hi: u32) -> [u32; 4] {
        [lo.saturating_sub(1), lo, hi, hi.saturating_add(1)]
    }

    fn assert_sorted(name: &str, ranges: impl Iterator<Item = (u32, u32)>) {
        let ranges: Vec<(u32, u32)> = ranges.collect();
        assert!(!ranges.is_empty(), "{name}: the table is empty");
        for &(lo, hi) in &ranges {
            assert!(lo <= hi, "{name}: a range starts after it ends");
            assert!(hi <= 0x0010_FFFF, "{name}: a range leaves Unicode");
        }
        for pair in ranges.windows(2) {
            if let [(_, end), (next_lo, _)] = pair {
                assert!(end < next_lo, "{name}: ranges overlap or are out of order");
            }
        }
    }

    #[test]
    fn img_4_lookup_agrees_with_a_linear_scan_at_every_range_edge() {
        for &(lo, hi) in v1::ALLOWED {
            for cp in edge_probes(lo, hi) {
                assert_eq!(
                    contains(v1::ALLOWED, cp),
                    linear_contains(v1::ALLOWED, cp),
                    "allowed at {cp:#x}"
                );
            }
        }
        for &(lo, hi) in v1::INVISIBLE {
            for cp in edge_probes(lo, hi) {
                assert_eq!(
                    contains(v1::INVISIBLE, cp),
                    linear_contains(v1::INVISIBLE, cp),
                    "invisible at {cp:#x}"
                );
            }
        }
        for &(lo, hi) in v1::EMOJI_VS_BASES {
            for cp in edge_probes(lo, hi) {
                assert_eq!(
                    contains(v1::EMOJI_VS_BASES, cp),
                    linear_contains(v1::EMOJI_VS_BASES, cp),
                    "emoji base at {cp:#x}"
                );
            }
        }
        for &(lo, hi, value) in v1::CCC {
            for cp in edge_probes(lo, hi) {
                assert_eq!(
                    value_of(v1::CCC, cp),
                    linear_value(v1::CCC, cp),
                    "ccc at {cp:#x} (range value {value})"
                );
            }
        }
        for &(lo, hi, value) in v1::JOINING {
            for cp in edge_probes(lo, hi) {
                assert_eq!(
                    value_of(v1::JOINING, cp),
                    linear_value(v1::JOINING, cp),
                    "joining at {cp:#x} (range value {value:?})"
                );
            }
        }
    }

    #[test]
    fn img_4_pair_lookup_agrees_with_a_linear_scan_at_every_composing_row_edge() {
        for &(b, lo, hi) in v1::COMPOSING {
            for a in edge_probes(lo, hi) {
                for second in [b.saturating_sub(1), b, b.saturating_add(1)] {
                    assert_eq!(
                        contains_pair(v1::COMPOSING, a, second),
                        linear_pair(v1::COMPOSING, a, second),
                        "pair ({a:#x}, {second:#x})"
                    );
                }
            }
        }
    }

    #[test]
    fn img_4_the_generated_tables_are_sorted_and_disjoint() {
        assert_sorted("allowed", v1::ALLOWED.iter().copied());
        assert_sorted("ccc", v1::CCC.iter().map(|&(lo, hi, _)| (lo, hi)));
        assert_sorted("joining", v1::JOINING.iter().map(|&(lo, hi, _)| (lo, hi)));
        assert_sorted("emojiVsBases", v1::EMOJI_VS_BASES.iter().copied());
        assert_sorted("invisible", v1::INVISIBLE.iter().copied());
        assert_sorted("decomposable", v1::DECOMPOSABLE.iter().copied());
        assert_composing_sorted(v1::COMPOSING);
    }

    /// The composition rows are sorted by `(b, aLo)`, each `aLo <= aHi`, and within one `b` the ranges are disjoint.
    fn assert_composing_sorted(rows: &[(u32, u32, u32)]) {
        assert!(!rows.is_empty(), "composing: the table is empty");
        for &(b, lo, hi) in rows {
            assert!(lo <= hi, "composing: a row starts after it ends");
            assert!(
                b <= 0x0010_FFFF && hi <= 0x0010_FFFF,
                "composing: a code point leaves Unicode"
            );
        }
        for pair in rows.windows(2) {
            if let [(b1, lo1, hi1), (b2, lo2, _)] = pair {
                assert!((b1, lo1) < (b2, lo2), "composing: rows out of order");
                assert!(
                    b1 != b2 || hi1 < lo2,
                    "composing: ranges overlap within one second code point"
                );
            }
        }
    }

    #[test]
    fn img_4_the_maybe_table_is_sorted_disjoint_and_not_allowed() {
        // `maybe` is sorted and disjoint from `allowed` (`maybeOk` is the only way in; #178): every one of its code
        // points (132 of them) is checked, not only the edges. The decomposition tables are read by `maybeOk` in the
        // reference (`tables::text`), by the Lean proofs and by `tools/tests/tables_exhaustive.py`.
        assert_sorted("maybe", v1::MAYBE.iter().copied());
        for &(lo, hi) in v1::MAYBE {
            for cp in lo..=hi {
                assert!(
                    !contains(v1::ALLOWED, cp),
                    "maybe U+{cp:04X} is also allowed"
                );
            }
        }
    }
}
