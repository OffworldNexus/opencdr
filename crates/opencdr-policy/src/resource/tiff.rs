//! The TIFF encoder's pixel budget (ADR-0003 decision 4): the most pixels a page of `width` may hold under the policy's
//! `max_memory`, for a whole-frame encoder. The quotient is `(max_memory − c_te − k_te × C × W) × W / (k_z × C × W + 8)`,
//! with `C` the output's bytes per pixel. The fixed term is the encoder's own; the `8` is the strip record bytes per row.
//!
//! The arithmetic runs at [`RATIO_SCALE`], the scale every constant is stored at: each stored constant is its real value
//! times the scale, and the bytes that are not constants (`max_memory`, the strip record) are scaled to match. The
//! quotient is then exact up to its final floor, so no constant is rounded to a whole unit.

use super::calibration::{Calibration, Constant, RATIO_SCALE};
use super::expr::ModelError;
use crate::limits::Limits;

/// The most pixels a TIFF page of `width` may hold under `limits.max_memory`, for an output of `bytes_per_pixel` bytes
/// per pixel. `None` when the policy sets no `max_memory`. A fixed term above `max_memory` leaves no pixels: a budget
/// of zero. The constants come from `calibration`, as the PNG figures' do.
///
/// # Errors
///
/// [`ModelError::Unmeasured`] for the first of `c_te`, `k_te` and `k_z` with no measured value, and
/// [`ModelError::Overflow`] when a product leaves 128 bits.
pub fn tiff_pixel_budget(
    limits: &Limits,
    bytes_per_pixel: u64,
    width: u32,
    calibration: &Calibration,
) -> Result<Option<u64>, ModelError> {
    let Some(max_memory) = limits.max_memory else {
        return Ok(None);
    };
    let stored = |constant: Constant| {
        calibration
            .value(constant)
            .map(u128::from)
            .ok_or(ModelError::Unmeasured(constant))
    };
    let scale = u128::from(RATIO_SCALE);
    let c_te = stored(Constant::CTiffEncode)?;
    let k_te = stored(Constant::KTiffEncode)?;
    let k_z = stored(Constant::KZ)?;
    let w = u128::from(width);
    let band = u128::from(bytes_per_pixel)
        .checked_mul(w)
        .ok_or(ModelError::Overflow)?;
    let fixed = c_te
        .checked_add(k_te.checked_mul(band).ok_or(ModelError::Overflow)?)
        .ok_or(ModelError::Overflow)?;
    let room = u128::from(max_memory)
        .checked_mul(scale)
        .ok_or(ModelError::Overflow)?
        .saturating_sub(fixed);
    let per_pixel = k_z
        .checked_mul(band)
        .ok_or(ModelError::Overflow)?
        .checked_add(8_u128.checked_mul(scale).ok_or(ModelError::Overflow)?)
        .ok_or(ModelError::Overflow)?;
    let pixels = room
        .checked_mul(w)
        .ok_or(ModelError::Overflow)?
        .checked_div(per_pixel)
        .ok_or(ModelError::DivideByZero)?;
    u64::try_from(pixels)
        .map(Some)
        .map_err(|_| ModelError::Overflow)
}
