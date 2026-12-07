//! The budget of one image size (RES-4): the rows a PNG of that size needs under a policy's budgets. Each row is a
//! figure the resource model computes, a ceiling the VM holds, or the reason no number is printed. The worst case
//! is fixed here: an interlaced PNG, 8 bytes per pixel (16-bit RGBA, the widest layout), and an input at its cap,
//! so a figure that changes with the input's size is said to depend on it instead of being guessed.

use core::fmt;

use opencdr_core::Orientation;

use super::{
    Calibration, Constant, DocFeatures, Env, ModelError, PageFeatures, Quantity, evaluate,
    png_model,
};
use crate::limit::LimitValue;
use crate::limits::Limits;

/// The bytes per pixel of the worst case: 16-bit RGBA.
const WORST_BYTES_PER_PIXEL: u64 = 8;

/// The rows of the budget, in the order of the resource page.
const ROWS: [(&str, Quantity); 9] = [
    ("decoder memory", Quantity::DecoderMemory),
    ("verifier memory", Quantity::VerifierMemory),
    ("encoder memory", Quantity::EncoderMemory),
    ("host frame buffer", Quantity::HostBuffer),
    ("host results", Quantity::HostResult),
    ("IR bytes", Quantity::IrBytes),
    ("fuel: decoder", Quantity::FuelDecode),
    ("fuel: verifier", Quantity::FuelVerify),
    ("fuel: encoder", Quantity::FuelEncode),
];

/// One figure of a budget row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    /// A byte count the model computes.
    Bytes(u64),
    /// A count of fuel units the model computes.
    Units(u64),
    /// A ceiling the VM holds, not a measurement.
    Ceiling(u64),
    /// A constant the model needs has no measured value yet.
    Unmeasured,
    /// The figure grows with the input's own size, which a budget does not know.
    DependsOnInput,
}

impl fmt::Display for Figure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Bytes(bytes) => write!(f, "{}", LimitValue::Bytes(bytes)),
            Self::Units(units) => write!(f, "{}", LimitValue::Fuel(units)),
            Self::Ceiling(bytes) => {
                write!(f, "ceiling {} (not measured)", LimitValue::Bytes(bytes))
            }
            Self::Unmeasured => f.write_str("unmeasured"),
            Self::DependsOnInput => f.write_str("depends on the input size"),
        }
    }
}

/// One row of the budget: what it counts and its figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// The row's name.
    pub label: &'static str,
    /// The row's figure.
    pub figure: Figure,
}

/// The budget of a PNG of `width × height` under `limits` (every budget of the policy, as [`crate::Policy::resolved_limits`]
/// gives them).
///
/// # Errors
///
/// A [`ModelError`] other than `Unmeasured`: a formula that overflows, which is a fault of the model. An unmeasured
/// constant is not an error: its row is [`Figure::Unmeasured`].
pub fn png_budget(limits: &Limits, (width, height): (u32, u32)) -> Result<Vec<Row>, ModelError> {
    let terms = png_model(true, Orientation::Normal);
    let calibration = Calibration::unmeasured();
    let worst_input = limits.max_input_bytes.unwrap_or(0);
    let at = |quantity: Quantity, input: u64| -> Result<Option<u64>, ModelError> {
        let doc = doc_features(width, height, input);
        let env = Env {
            doc: &doc,
            calibration: &calibration,
        };
        match evaluate(&terms, quantity, &env) {
            Ok(value) => Ok(Some(value)),
            Err(ModelError::Unmeasured(_)) => Ok(None),
            Err(error) => Err(error),
        }
    };
    let mut rows = Vec::with_capacity(ROWS.len());
    for (label, quantity) in ROWS {
        let figure = match (at(quantity, 0)?, at(quantity, worst_input)?) {
            (Some(_), Some(high)) if quantity == Quantity::VerifierMemory => Figure::Ceiling(high),
            (Some(low), Some(high)) if low == high => value(quantity, high),
            (Some(_), Some(_)) => Figure::DependsOnInput,
            _ => Figure::Unmeasured,
        };
        rows.push(Row { label, figure });
    }
    Ok(rows)
}

/// The most pixels a TIFF page of `width` may hold under the policy's `max_memory` (ADR-0003 decision 4, the pixel budget of a
/// whole-frame encoder): `(max_memory − c_te − k_te × C × W) / (k_z × C + 8 / W)`, with `C` the output's bytes per pixel.
/// It is computed as `(max_memory − c_te − k_te × C × W) × W / (k_z × C × W + 8)`, so every step stays an integer. The fixed
/// term is the encoder's own, the `8 / W` the strip records; a fixed term above `max_memory` leaves no pixels, a budget of
/// zero. `None` when the policy sets no `max_memory`. The constants come from `calibration`, as [`png_budget`]'s do.
///
/// # Errors
///
/// [`ModelError::Unmeasured`] for the first of `c_te`, `k_te` and `k_z` with no measured value, and
/// [`ModelError::Overflow`] when a product does not fit in 128 bits.
pub fn tiff_pixel_budget(
    limits: &Limits,
    bytes_per_pixel: u64,
    width: u32,
    calibration: &Calibration,
) -> Result<Option<u64>, ModelError> {
    let Some(max_memory) = limits.max_memory else {
        return Ok(None);
    };
    let constant = |constant: Constant| {
        calibration
            .value(constant)
            .ok_or(ModelError::Unmeasured(constant))
    };
    let w = u128::from(width);
    let band = u128::from(bytes_per_pixel)
        .checked_mul(w)
        .ok_or(ModelError::Overflow)?;
    let fixed = u128::from(constant(Constant::CTiffEncode)?)
        .checked_add(
            u128::from(constant(Constant::KTiffEncode)?)
                .checked_mul(band)
                .ok_or(ModelError::Overflow)?,
        )
        .ok_or(ModelError::Overflow)?;
    let per_pixel = u128::from(constant(Constant::KZ)?)
        .checked_mul(band)
        .ok_or(ModelError::Overflow)?
        .checked_add(8)
        .ok_or(ModelError::Overflow)?;
    let room = u128::from(max_memory).saturating_sub(fixed);
    let pixels = room
        .checked_mul(w)
        .ok_or(ModelError::Overflow)?
        .checked_div(per_pixel)
        .ok_or(ModelError::Overflow)?;
    u64::try_from(pixels)
        .map(Some)
        .map_err(|_| ModelError::Overflow)
}

/// A computed figure in its unit: fuel counts units, the rest bytes.
fn value(quantity: Quantity, figure: u64) -> Figure {
    match quantity {
        Quantity::FuelDecode | Quantity::FuelVerify | Quantity::FuelEncode => Figure::Units(figure),
        _ => Figure::Bytes(figure),
    }
}

/// The features of one page of `width × height`, with the input-derived features at `input` bytes.
fn doc_features(width: u32, height: u32, input: u64) -> DocFeatures {
    DocFeatures {
        input_bytes: input,
        metadata_bytes: input,
        control_bytes: input,
        in_bytes_per_pixel: WORST_BYTES_PER_PIXEL,
        bytes_per_pixel: WORST_BYTES_PER_PIXEL,
        pages: vec![PageFeatures {
            in_width: width,
            in_height: height,
            width,
            height,
            frames: 1,
        }],
    }
}
