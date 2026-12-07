//! A limit with its unit (DX-2): `4 MiB`, `10 s`, `2048x2048`, rendered for people instead of as a
//! bare integer. The unit follows the key: a byte cap is bytes, `max_time` is a duration, and so on.

use core::fmt;

/// The value of a limit, with the unit its key measures in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitValue {
    /// A byte cap, such as `max_output_bytes`.
    Bytes(u64),
    /// A duration in milliseconds, such as `max_time`.
    Milliseconds(u64),
    /// A CPU cap in fuel units, such as `max_fuel`.
    Fuel(u64),
    /// A pixel count, such as `max_pixels`.
    Pixels(u64),
    /// A box, such as `max_dimensions`.
    Dimensions {
        /// The width.
        width: u32,
        /// The height.
        height: u32,
    },
}

const BINARY_UNITS: [(u64, &str); 3] = [(1_073_741_824, "GiB"), (1_048_576, "MiB"), (1_024, "KiB")];

impl fmt::Display for LimitValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Bytes(bytes) => write_bytes(f, bytes),
            Self::Milliseconds(millis) => {
                if millis >= 1_000 && millis.checked_rem(1_000) == Some(0) {
                    write!(f, "{} s", millis.checked_div(1_000).unwrap_or(0))
                } else {
                    write!(f, "{millis} ms")
                }
            }
            Self::Fuel(units) => write_fuel(f, units),
            Self::Pixels(pixels) => write!(f, "{pixels} pixels"),
            Self::Dimensions { width, height } => write!(f, "{width}x{height}"),
        }
    }
}

/// Fuel as `2^36 units (68,719,476,736)` when it is a power of two, else `N units` with the count grouped.
fn write_fuel(f: &mut fmt::Formatter<'_>, units: u64) -> fmt::Result {
    if units.is_power_of_two() {
        write!(f, "2^{} units ({})", units.trailing_zeros(), grouped(units))
    } else {
        write!(f, "{} units", grouped(units))
    }
}

/// A count with a comma between each group of three digits: `68,719,476,736`.
#[must_use]
pub fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    let len = digits.len();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && len.checked_sub(index).is_some_and(|left| left % 3 == 0) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Bytes in the largest binary unit they fill exactly, else as a plain count with its thousands grouped:
/// `524,296 bytes`, the same grouping every other count the CLI prints uses.
fn write_bytes(f: &mut fmt::Formatter<'_>, bytes: u64) -> fmt::Result {
    for (size, unit) in BINARY_UNITS {
        if bytes >= size && bytes.checked_rem(size) == Some(0) {
            return write!(f, "{} {unit}", bytes.checked_div(size).unwrap_or(0));
        }
    }
    write!(f, "{} bytes", grouped(bytes))
}
