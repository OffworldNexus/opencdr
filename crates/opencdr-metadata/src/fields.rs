//! Typed conversions of the allow-listed fields (design §4.6). Each function returns the typed
//! value only when it meets the IR's rule for its field; otherwise the field is dropped. Nothing is
//! repaired: a reduced rational is the same number, and every other failure is a drop.

use core::ops::Range;

use opencdr_ir::{MetaField, MetaValue};

use crate::text::is_valid_text;

/// The byte cap of a text field of the IR table (design §4.6).
#[must_use]
pub const fn text_cap(field: MetaField) -> usize {
    match field {
        MetaField::Artist | MetaField::Copyright => 256,
        MetaField::Description => 1024,
        _ => 64,
    }
}

/// A text value, kept when it fits its cap and passes [`is_valid_text`].
#[must_use]
pub fn text(field: MetaField, bytes: Vec<u8>) -> Option<MetaValue> {
    let fits = bytes.len() <= text_cap(field) && is_valid_text(&bytes);
    fits.then_some(MetaValue::Text(bytes))
}

/// A capture time, `YYYY:MM:DD HH:MM:SS`, kept when every part is in range for the calendar.
#[must_use]
pub fn capture_time(bytes: &[u8]) -> Option<MetaValue> {
    if bytes.len() != 19 || bytes.get(4) != Some(&b':') || bytes.get(7) != Some(&b':') {
        return None;
    }
    if bytes.get(10) != Some(&b' ') || bytes.get(13) != Some(&b':') || bytes.get(16) != Some(&b':')
    {
        return None;
    }
    let year = number(bytes, 0..4)?;
    let month = number(bytes, 5..7)?;
    let day = number(bytes, 8..10)?;
    let hour = number(bytes, 11..13)?;
    let minute = number(bytes, 14..16)?;
    let second = number(bytes, 17..19)?;
    let calendar_ok = (1..=9_999).contains(&year)
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day);
    let clock_ok = hour <= 23 && minute <= 59 && second <= 59;
    if !(calendar_ok && clock_ok) {
        return None;
    }
    Some(MetaValue::DateTime {
        year: u16::try_from(year).ok()?,
        month: u8::try_from(month).ok()?,
        day: u8::try_from(day).ok()?,
        hour: u8::try_from(hour).ok()?,
        minute: u8::try_from(minute).ok()?,
        second: u8::try_from(second).ok()?,
    })
}

/// An offset from UTC, `+HH:MM` or `-HH:MM`, kept when it lies in `-720..=840` minutes and is a
/// multiple of 15.
#[must_use]
pub fn utc_offset(bytes: &[u8]) -> Option<MetaValue> {
    if bytes.len() != 6 || bytes.get(3) != Some(&b':') {
        return None;
    }
    let hours = number(bytes, 1..3)?;
    let minutes = number(bytes, 4..6)?;
    if minutes > 59 {
        return None;
    }
    let magnitude = i32::try_from(hours.checked_mul(60)?.checked_add(minutes)?).ok()?;
    let signed = match bytes.first() {
        Some(b'+') => magnitude,
        Some(b'-') => magnitude.checked_neg()?,
        _ => return None,
    };
    let in_range = (-720..=840).contains(&signed) && signed.checked_rem(15) == Some(0);
    if in_range {
        i16::try_from(signed).ok().map(MetaValue::UtcOffset)
    } else {
        None
    }
}

/// A rational number, kept reduced when both parts are at least one.
#[must_use]
pub fn rational(numerator: u32, denominator: u32) -> Option<MetaValue> {
    if numerator == 0 || denominator == 0 {
        return None;
    }
    let common = gcd(numerator, denominator);
    Some(MetaValue::Rational {
        numerator: numerator.checked_div(common)?,
        denominator: denominator.checked_div(common)?,
    })
}

/// An ISO speed, kept when it lies in `1..=16_777_215`.
#[must_use]
pub fn iso(value: u32) -> Option<MetaValue> {
    (1..=16_777_215)
        .contains(&value)
        .then_some(MetaValue::Count(value))
}

/// A GPS position from the reference letters and the degree, minute and second rationals of each
/// axis, kept when both axes are in range. Latitude uses `N`/`S`, longitude `E`/`W`.
#[must_use]
pub fn gps_position(
    lat_ref: Option<&[u8]>,
    latitude: Option<Vec<(u32, u32)>>,
    lon_ref: Option<&[u8]>,
    longitude: Option<Vec<(u32, u32)>>,
) -> Option<MetaValue> {
    let lat_sign = hemisphere(lat_ref, b"N", b"S")?;
    let lon_sign = hemisphere(lon_ref, b"E", b"W")?;
    let lat = signed_e7(&latitude?, lat_sign)?;
    let lon = signed_e7(&longitude?, lon_sign)?;
    let lat_e7 = i32::try_from(lat).ok()?;
    let lon_e7 = i32::try_from(lon).ok()?;
    let lat_ok = lat_e7.unsigned_abs() <= 900_000_000;
    let lon_ok = lon_e7.unsigned_abs() <= 1_800_000_000;
    (lat_ok && lon_ok).then_some(MetaValue::Gps { lat_e7, lon_e7 })
}

/// An altitude in millimetres from its rational metres and the reference byte (`0` above sea
/// level, `1` below), kept when it lies in `±1_000_000_000`.
#[must_use]
pub fn altitude(reference: u8, metres: Option<(u32, u32)>) -> Option<MetaValue> {
    let (numerator, denominator) = metres?;
    if denominator == 0 {
        return None;
    }
    let millimetres = rounded_quotient(
        u64::from(numerator).checked_mul(1_000)?,
        u64::from(denominator),
    )?;
    let magnitude = i32::try_from(millimetres).ok()?;
    let signed = match reference {
        0 => magnitude,
        1 => magnitude.checked_neg()?,
        _ => return None,
    };
    (signed.unsigned_abs() <= 1_000_000_000).then_some(MetaValue::Altitude(signed))
}

fn hemisphere(reference: Option<&[u8]>, positive: &[u8], negative: &[u8]) -> Option<i64> {
    match reference? {
        letter if letter == positive => Some(1),
        letter if letter == negative => Some(-1),
        _ => None,
    }
}

/// The degrees, minutes and seconds of one axis as `1e-7` degrees, rounded half up.
fn signed_e7(parts: &[(u32, u32)], sign: i64) -> Option<i64> {
    const UNITS: [u64; 3] = [1, 60, 3_600];
    let [degrees, minutes, seconds] = parts else {
        return None;
    };
    let mut total: u64 = 0;
    for (&(numerator, denominator), unit) in [degrees, minutes, seconds].into_iter().zip(UNITS) {
        let scaled = u64::from(numerator).checked_mul(10_000_000)?;
        let divisor = u64::from(denominator).checked_mul(unit)?;
        total = total.checked_add(rounded_quotient(scaled, divisor)?)?;
    }
    i64::try_from(total).ok()?.checked_mul(sign)
}

/// `numerator / denominator` rounded half up, for a non-zero denominator.
fn rounded_quotient(numerator: u64, denominator: u64) -> Option<u64> {
    numerator
        .checked_add(denominator.checked_div(2)?)?
        .checked_div(denominator)
}

fn number(bytes: &[u8], range: Range<usize>) -> Option<u32> {
    let part = bytes.get(range)?;
    if part.is_empty() || !part.iter().all(u8::is_ascii_digit) {
        return None;
    }
    core::str::from_utf8(part).ok()?.parse().ok()
}

fn is_leap(year: u32) -> bool {
    (year.checked_rem(4) == Some(0) && year.checked_rem(100) != Some(0))
        || year.checked_rem(400) == Some(0)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn gcd(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left.checked_rem(right).unwrap_or(0);
        left = right;
        right = remainder;
    }
    left
}
