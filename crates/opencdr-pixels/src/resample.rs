//! The streaming area-average resampler (ADR-0002 decision 3, design §4.5): one integer pass over the input,
//! one row at a time, exact rational coverage, alpha-weighted, rounded half up. A page is never decoded whole
//! and then resized: an output row is finished as soon as the input rows it covers have gone by, and at most
//! two output rows are open at once, because the output is never larger than the input.
//!
//! Coverage. Input pixel `x` covers `[x × out_w, (x + 1) × out_w)` and output column `i` covers
//! `[i × in_w, (i + 1) × in_w)`, both in units of `1 / out_w`, so every overlap is an exact integer and the
//! overlaps of one output column sum to `in_w`. Rows are treated the same way with `out_h` and `in_h`. An output
//! sample is therefore the exact mean of the input samples under it, weighted by coverage, and the weights of
//! one output pixel sum to `in_w × in_h`.
//!
//! Alpha. With an alpha channel each colour sample is weighted by its alpha, `Σ w·a·v / Σ w·a`, and the output
//! alpha is `Σ w·a / (in_w × in_h)`. A cell with no alpha has colour `0`. Without alpha, the colour is
//! `Σ w·v / (in_w × in_h)`.
//!
//! Bounds. Every sum is at most `in_w × in_h × 65 535²`, so the input area is limited to `2³² − 1` pixels
//! (`TooLarge` above), which keeps every sum inside `u64`. Checked arithmetic reports any step that would
//! overflow as `Overflow`, so no input can wrap a sum.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

/// The largest input area the exact `u64` sums cover: `2³² − 1` pixels.
pub const MAX_AREA: u64 = u32::MAX as u64;

/// Why the resampler refuses an input or a call. Carries no sample values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleError {
    /// A zero side, or no samples per pixel.
    Empty,
    /// Alpha was requested with fewer than two samples per pixel.
    Layout,
    /// The output is larger than the input, which the resampler never does.
    Enlarges,
    /// The input area is above [`MAX_AREA`].
    TooLarge,
    /// A row is pushed out of order, has the wrong length, or a finish comes before every row.
    Sequence,
    /// An arithmetic step would not fit: unreachable inside [`MAX_AREA`], kept as a typed refusal.
    Overflow,
    /// A buffer could not be reserved.
    Reserve,
}

/// One output row being accumulated: its index and its sums, `out_w × samples` values.
struct Open {
    row: u64,
    sums: Vec<u64>,
}

/// The area-average resampler of one page. Input rows go in with [`AreaResampler::push_row`]; finished output
/// rows come out of [`AreaResampler::pop_ready`] in order.
pub struct AreaResampler {
    in_w: u64,
    in_h: u64,
    out_w: u64,
    out_h: u64,
    samples: usize,
    alpha: bool,
    rows_in: u64,
    rows_out: u64,
    horizontal: Vec<u64>,
    open: VecDeque<Open>,
    ready: VecDeque<Vec<u32>>,
    spare: Vec<Vec<u64>>,
}

impl AreaResampler {
    /// A resampler from `input` to `output` sides, for pixels of `samples` values each. When `alpha` is set,
    /// the last value of each pixel is its alpha.
    ///
    /// # Errors
    ///
    /// [`ResampleError::Empty`] for a zero side or no samples; [`ResampleError::Layout`] for alpha with one
    /// sample; [`ResampleError::Enlarges`] when the output is larger than the input; [`ResampleError::TooLarge`]
    /// above [`MAX_AREA`]; [`ResampleError::Reserve`] when the row buffers cannot be reserved.
    pub fn new(
        input: (u32, u32),
        output: (u32, u32),
        samples: usize,
        alpha: bool,
    ) -> Result<Self, ResampleError> {
        let (in_w, in_h) = (u64::from(input.0), u64::from(input.1));
        let (out_w, out_h) = (u64::from(output.0), u64::from(output.1));
        if in_w == 0 || in_h == 0 || out_w == 0 || out_h == 0 || samples == 0 {
            return Err(ResampleError::Empty);
        }
        if alpha && samples < 2 {
            return Err(ResampleError::Layout);
        }
        if out_w > in_w || out_h > in_h {
            return Err(ResampleError::Enlarges);
        }
        if in_w.saturating_mul(in_h) > MAX_AREA {
            return Err(ResampleError::TooLarge);
        }
        let row_len = usize::try_from(out_w)
            .ok()
            .and_then(|w| w.checked_mul(samples))
            .ok_or(ResampleError::Overflow)?;
        Ok(Self {
            in_w,
            in_h,
            out_w,
            out_h,
            samples,
            alpha,
            rows_in: 0,
            rows_out: 0,
            horizontal: zeroed(row_len)?,
            open: VecDeque::new(),
            ready: VecDeque::new(),
            spare: Vec::new(),
        })
    }

    /// Takes the next input row: `in_w × samples` values, the last of each pixel its alpha when there is one.
    /// Each output row that this row completes becomes ready.
    ///
    /// # Errors
    ///
    /// [`ResampleError::Sequence`] for a row past the input height or of the wrong length; the arithmetic
    /// and reservation errors of [`ResampleError`].
    pub fn push_row(&mut self, row: &[u32]) -> Result<(), ResampleError> {
        if self.rows_in >= self.in_h {
            return Err(ResampleError::Sequence);
        }
        let expected = usize::try_from(self.in_w)
            .ok()
            .and_then(|w| w.checked_mul(self.samples))
            .ok_or(ResampleError::Overflow)?;
        if row.len() != expected {
            return Err(ResampleError::Sequence);
        }
        self.spread(row)?;
        let y = self.rows_in;
        let first = div(mul(y, self.out_h)?, self.in_h)?;
        let last = div(
            mul(y.saturating_add(1), self.out_h)?.saturating_sub(1),
            self.in_h,
        )?;
        for j in first..=last.min(self.out_h.saturating_sub(1)) {
            self.add_to_row(j, y)?;
        }
        self.rows_in = y.saturating_add(1);
        self.complete_rows(y)
    }

    /// The next finished output row, `out_w × samples` values in order (colour, then alpha for each pixel).
    /// `None` when no row is ready.
    pub fn pop_ready(&mut self) -> Option<Vec<u32>> {
        self.ready.pop_front()
    }

    /// Checks that every input row and every output row has gone through.
    ///
    /// # Errors
    ///
    /// [`ResampleError::Sequence`] when a row is missing.
    pub fn finish(&mut self) -> Result<(), ResampleError> {
        if self.rows_in == self.in_h && self.rows_out == self.out_h && self.open.is_empty() {
            Ok(())
        } else {
            Err(ResampleError::Sequence)
        }
    }

    /// Spreads one input row's samples over the output columns they cover, into `horizontal`.
    fn spread(&mut self, row: &[u32]) -> Result<(), ResampleError> {
        self.horizontal.fill(0);
        let samples = self.samples;
        let colour = if self.alpha {
            samples.saturating_sub(1)
        } else {
            samples
        };
        for (x, pixel) in row.chunks_exact(samples).enumerate() {
            let x = u64::try_from(x).map_err(|_| ResampleError::Overflow)?;
            let start = mul(x, self.out_w)?;
            let end = mul(x.saturating_add(1), self.out_w)?;
            let alpha_weight = if self.alpha {
                u64::from(pixel.last().copied().unwrap_or(0))
            } else {
                1
            };
            let first = div(start, self.in_w)?;
            let last = div(end.saturating_sub(1), self.in_w)?;
            for i in first..=last.min(self.out_w.saturating_sub(1)) {
                let lo = start.max(mul(i, self.in_w)?);
                let hi = end.min(mul(i.saturating_add(1), self.in_w)?);
                let weight = mul(hi.saturating_sub(lo), alpha_weight)?;
                let base = usize::try_from(i)
                    .ok()
                    .and_then(|i| i.checked_mul(samples))
                    .ok_or(ResampleError::Overflow)?;
                let cell = self
                    .horizontal
                    .get_mut(base..base.saturating_add(samples))
                    .ok_or(ResampleError::Sequence)?;
                for (sum, &value) in cell.iter_mut().zip(pixel.iter().take(colour)) {
                    *sum = add(*sum, mul(weight, u64::from(value))?)?;
                }
                if self.alpha
                    && let Some(sum) = cell.last_mut()
                {
                    *sum = add(*sum, weight)?;
                }
            }
        }
        Ok(())
    }

    /// Adds the horizontal sums of input row `y` to output row `j`, weighted by their vertical overlap.
    fn add_to_row(&mut self, j: u64, y: u64) -> Result<(), ResampleError> {
        let lo = mul(y, self.out_h)?.max(mul(j, self.in_h)?);
        let hi = mul(y.saturating_add(1), self.out_h)?.min(mul(j.saturating_add(1), self.in_h)?);
        let weight = hi.saturating_sub(lo);
        let index = match self.open.iter().position(|open| open.row == j) {
            Some(index) => index,
            None => {
                let sums = match self.spare.pop() {
                    Some(mut sums) => {
                        sums.fill(0);
                        sums
                    }
                    None => zeroed(self.horizontal.len())?,
                };
                self.open.push_back(Open { row: j, sums });
                self.open.len().saturating_sub(1)
            }
        };
        let Some(open) = self.open.get_mut(index) else {
            return Err(ResampleError::Sequence);
        };
        for (sum, &part) in open.sums.iter_mut().zip(self.horizontal.iter()) {
            *sum = add(*sum, mul(weight, part)?)?;
        }
        Ok(())
    }

    /// Finishes every open output row that no later input row can touch, in order.
    fn complete_rows(&mut self, y: u64) -> Result<(), ResampleError> {
        let reached = mul(y.saturating_add(1), self.out_h)?;
        while let Some(front) = self.open.front() {
            let closes = mul(front.row.saturating_add(1), self.in_h)? <= reached;
            if !closes {
                break;
            }
            let Some(done) = self.open.pop_front() else {
                break;
            };
            let total = mul(self.in_w, self.in_h)?;
            let row = finish_row(&done.sums, total, self.samples, self.alpha)?;
            self.ready.push_back(row);
            self.spare.push(done.sums);
            self.rows_out = self.rows_out.saturating_add(1);
        }
        Ok(())
    }
}

/// The output values of one finished row: each pixel's colour samples, then its alpha when there is one.
fn finish_row(
    sums: &[u64],
    total: u64,
    samples: usize,
    alpha: bool,
) -> Result<Vec<u32>, ResampleError> {
    let mut out = Vec::new();
    out.try_reserve_exact(sums.len())
        .map_err(|_| ResampleError::Reserve)?;
    for pixel in sums.chunks_exact(samples) {
        if alpha {
            let Some((&alpha_sum, colour)) = pixel.split_last() else {
                return Err(ResampleError::Sequence);
            };
            for &sum in colour {
                out.push(average(sum, alpha_sum)?);
            }
            out.push(average(alpha_sum, total)?);
        } else {
            for &sum in pixel {
                out.push(average(sum, total)?);
            }
        }
    }
    Ok(out)
}

/// `n / d`, rounded half up; `0` when `d` is zero (a fully transparent cell).
fn average(n: u64, d: u64) -> Result<u32, ResampleError> {
    if d == 0 {
        return Ok(0);
    }
    let quotient = div(n, d)?;
    let remainder = n.checked_rem(d).ok_or(ResampleError::Overflow)?;
    let rounded = if remainder >= d.saturating_sub(remainder) {
        add(quotient, 1)?
    } else {
        quotient
    };
    u32::try_from(rounded).map_err(|_| ResampleError::Overflow)
}

/// A zeroed buffer of `len` sums, reserved fallibly.
fn zeroed(len: usize) -> Result<Vec<u64>, ResampleError> {
    let mut sums = Vec::new();
    sums.try_reserve_exact(len)
        .map_err(|_| ResampleError::Reserve)?;
    sums.resize(len, 0);
    Ok(sums)
}

/// Checked multiplication as a typed error.
fn mul(a: u64, b: u64) -> Result<u64, ResampleError> {
    a.checked_mul(b).ok_or(ResampleError::Overflow)
}

/// Checked addition as a typed error.
fn add(a: u64, b: u64) -> Result<u64, ResampleError> {
    a.checked_add(b).ok_or(ResampleError::Overflow)
}

/// Checked division as a typed error: every divisor here is a side or a total fixed non-zero at construction, so
/// the error is unreachable and kept as a refusal, never a panic.
fn div(a: u64, b: u64) -> Result<u64, ResampleError> {
    a.checked_div(b).ok_or(ResampleError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Runs `rows` through a resampler and collects its output rows.
    fn run(
        input: (u32, u32),
        output: (u32, u32),
        samples: usize,
        alpha: bool,
        rows: &[Vec<u32>],
    ) -> Result<Vec<Vec<u32>>, ResampleError> {
        let mut resampler = AreaResampler::new(input, output, samples, alpha)?;
        let mut out = Vec::new();
        for row in rows {
            resampler.push_row(row)?;
            while let Some(done) = resampler.pop_ready() {
                out.push(done);
            }
        }
        resampler.finish()?;
        Ok(out)
    }

    #[test]
    fn an_identity_size_keeps_every_sample() {
        let rows = vec![vec![1_u32, 2, 3], vec![4, 5, 6]];
        let out = run((3, 2), (3, 2), 1, false, &rows).expect("identity");
        assert_eq!(out, vec![vec![1, 2, 3], vec![4, 5, 6]]);
    }

    #[test]
    fn a_two_by_two_block_averages_with_rounding() {
        // 0, 1, 2, 4 average to 7/4 = 1.75, which rounds to 2.
        let rows = vec![vec![0_u32, 1], vec![2, 4]];
        let out = run((2, 2), (1, 1), 1, false, &rows).expect("one cell");
        assert_eq!(out, vec![vec![2]]);
    }

    #[test]
    fn half_rounds_up() {
        // 1 and 2 average to 1.5, which rounds to 2.
        let rows = vec![vec![1_u32, 2]];
        let out = run((2, 1), (1, 1), 1, false, &rows).expect("half");
        assert_eq!(out, vec![vec![2]]);
    }

    #[test]
    fn alpha_weights_the_colour_and_averages_the_alpha() {
        // Two pixels, colour 100 with alpha 65 535 and colour 0 with alpha 0: the colour is 100 (only the
        // opaque pixel counts) and the alpha is 65 535 / 2 = 32 767.5, which rounds to 32 768.
        let rows = vec![vec![100_u32, 65_535, 0, 0]];
        let out = run((2, 1), (1, 1), 2, true, &rows).expect("alpha");
        assert_eq!(out, vec![vec![100, 32_768]]);
    }

    #[test]
    fn a_fully_transparent_cell_has_no_colour() {
        let rows = vec![vec![500_u32, 0, 900, 0]];
        let out = run((2, 1), (1, 1), 2, true, &rows).expect("transparent");
        assert_eq!(out, vec![vec![0, 0]]);
    }

    #[test]
    fn refuses_an_enlargement_and_a_bad_row() {
        assert_eq!(
            AreaResampler::new((2, 2), (3, 2), 1, false).err(),
            Some(ResampleError::Enlarges)
        );
        let mut resampler = AreaResampler::new((2, 1), (1, 1), 1, false).expect("resampler");
        assert_eq!(
            resampler.push_row(&[1]),
            Err(ResampleError::Sequence),
            "a row of the wrong length"
        );
    }

    #[test]
    fn refuses_an_area_beyond_the_exact_range() {
        assert_eq!(
            AreaResampler::new((65_536, 65_537), (1, 1), 1, false).err(),
            Some(ResampleError::TooLarge)
        );
    }
}
