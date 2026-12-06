//! PNG's five row filters (PNG 1.2, section 9), and the adaptive choice the PNG specification recommends: per row,
//! the filter whose residuals have the smallest sum of absolute values (each residual read as a signed byte).
//!
//! Every filter is an iterator over one row, with the row above (`prev`) and the pixel size (`bpp`): no row is
//! copied, and nothing here indexes. The residual of byte `i` uses `a` (the byte `bpp` to its left), `b` (the
//! byte above) and `c` (the byte above and to the left), each zero outside the row.

use core::iter::repeat_n;

/// One row filter, with the byte PNG writes before the row to name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// Filter type 0: the bytes as they are.
    None,
    /// Filter type 1: each byte minus the byte to its left.
    Sub,
    /// Filter type 2: each byte minus the byte above.
    Up,
    /// Filter type 3: each byte minus the rounded-down mean of the bytes to its left and above.
    Average,
    /// Filter type 4: each byte minus the Paeth predictor of its left, above and upper-left neighbours.
    Paeth,
}

/// Every filter, in the order PNG numbers them. A tie in the cost keeps the earlier one.
const ALL: [Filter; 5] = [
    Filter::None,
    Filter::Sub,
    Filter::Up,
    Filter::Average,
    Filter::Paeth,
];

impl Filter {
    /// The filter-type byte that precedes the row.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Sub => 1,
            Self::Up => 2,
            Self::Average => 3,
            Self::Paeth => 4,
        }
    }
}

/// The residual of one byte `x` given its neighbours `a` (left), `b` (above) and `c` (upper left).
#[must_use]
pub fn residual(filter: Filter, x: u8, a: u8, b: u8, c: u8) -> u8 {
    let predicted = match filter {
        Filter::None => 0,
        Filter::Sub => a,
        Filter::Up => b,
        Filter::Average => average(a, b),
        Filter::Paeth => paeth(a, b, c),
    };
    x.wrapping_sub(predicted)
}

/// The rounded-down mean of two bytes, computed in 16 bits.
fn average(a: u8, b: u8) -> u8 {
    let sum = u16::from(a).wrapping_add(u16::from(b)) >> 1;
    u8::try_from(sum).unwrap_or(0)
}

/// The Paeth predictor (PNG 1.2, section 9.4): the neighbour nearest to `a + b - c`, ties to `a`, then `b`.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (i32::from(a), i32::from(b), i32::from(c));
    let estimate = a.wrapping_add(b).wrapping_sub(c);
    let pa = estimate.wrapping_sub(a).abs();
    let pb = estimate.wrapping_sub(b).abs();
    let pc = estimate.wrapping_sub(c).abs();
    let nearest = if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    };
    u8::try_from(nearest).unwrap_or(0)
}

/// The residual bytes of `cur` under `filter`, given the previous row `prev` (of the same length) and `bpp`.
pub fn residuals<'a>(
    filter: Filter,
    cur: &'a [u8],
    prev: &'a [u8],
    bpp: usize,
) -> impl Iterator<Item = u8> + 'a {
    let left = repeat_n(0_u8, bpp).chain(cur.iter().copied());
    let above = prev.iter().copied();
    let upper_left = repeat_n(0_u8, bpp).chain(prev.iter().copied());
    cur.iter()
        .copied()
        .zip(left)
        .zip(above)
        .zip(upper_left)
        .map(move |(((x, a), b), c)| residual(filter, x, a, b, c))
}

/// The filter with the smallest sum of absolute residuals for this row (the first of equal cost).
#[must_use]
pub fn choose(cur: &[u8], prev: &[u8], bpp: usize) -> Filter {
    ALL.into_iter()
        .min_by_key(|filter| {
            residuals(*filter, cur, prev, bpp)
                .map(|r| u64::from(i8::from_ne_bytes([r]).unsigned_abs()))
                .fold(0_u64, u64::saturating_add)
        })
        .unwrap_or(Filter::None)
}
