//! The value rules of the closed `MetaField` table (images-ir §4.6): ranges, reduced rationals, the text caps and
//! the text predicate. The kind of each value is already fixed by `MetaEntry::decode`, so a value always has its
//! field's type. The table of caps and ranges is the design's, not a copy of the verifier's.

use crate::{MetaEntry, MetaField, MetaValue};

use super::text;

/// Whether `entry`'s value satisfies its field's rule.
pub(super) fn value_ok(entry: &MetaEntry) -> bool {
    match (entry.field(), entry.value()) {
        (field, MetaValue::Text(bytes)) => text_cap(field)
            .is_some_and(|cap| (1..=cap).contains(&bytes.len()) && text::admits(bytes)),
        (
            _,
            MetaValue::DateTime {
                year,
                month,
                day,
                hour,
                minute,
                second,
            },
        ) => date_ok(*year, *month, *day, *hour, *minute, *second),
        (_, MetaValue::UtcOffset(minutes)) => (-720..=840).contains(minutes) && *minutes % 15 == 0,
        (
            _,
            MetaValue::Rational {
                numerator,
                denominator,
            },
        ) => *numerator >= 1 && *denominator >= 1 && gcd(*numerator, *denominator) == 1,
        (_, MetaValue::Count(count)) => (1..=16_777_215).contains(count),
        (_, MetaValue::Gps { lat_e7, lon_e7 }) => {
            (-900_000_000..=900_000_000).contains(lat_e7)
                && (-1_800_000_000..=1_800_000_000).contains(lon_e7)
        }
        (_, MetaValue::Altitude(mm)) => (-1_000_000_000..=1_000_000_000).contains(mm),
    }
}

/// The byte cap of a text field, or `None` for a field that is not text.
fn text_cap(field: MetaField) -> Option<usize> {
    match field {
        MetaField::CameraMake | MetaField::CameraModel | MetaField::LensModel => Some(64),
        MetaField::Artist | MetaField::Copyright => Some(256),
        MetaField::Description => Some(1024),
        _ => None,
    }
}

/// A local date and time: the year `1..=9999`, the day valid for its month, the clock within range.
fn date_ok(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> bool {
    (1..=9999).contains(&year)
        && (1..=12).contains(&month)
        && (1..=days_in(year, month)).contains(&day)
        && hour <= 23
        && minute <= 59
        && second <= 59
}

fn days_in(year: u16, month: u8) -> u8 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn leap(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

/// Euclid's algorithm on the numerator and denominator: a rational is reduced when this is `1`.
fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let rest = a.checked_rem(b).unwrap_or(0);
        a = b;
        b = rest;
    }
    a
}
