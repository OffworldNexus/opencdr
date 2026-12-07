//! The contract the measured model meets on every ladder row (ADR-0003 decision 10; #33). A model value is sound when it is
//! at least the measured value on every row. Where a row is a reference, or the quantity is bounded on every row, the
//! model is also bounded from above: `model ≤ ratio × measured + slack`, in integer arithmetic. The one exception is
//! IR bytes, which have no free constant: their model must equal the measurement. The fit script
//! (`scripts/budgets_fit.py`) reads these numbers from the first line `measure_png` prints, and re-verifies its rounded
//! constants with the same rules.

use super::Quantity;

/// The numbers of the contract. One copy, here: the fit, the check and the page all read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tolerance {
    /// The largest model-to-measured ratio, in thousandths (1250 is 1.25), on every bounded row.
    pub ratio_permille: u64,
    /// The slack added to the bound on a memory row, in bytes: five wasm pages, the allocator's granularity.
    pub memory_slack_bytes: u64,
    /// The ratio the fit aims below, in thousandths: a margin under `ratio_permille` for the integer rounding.
    pub fit_target_permille: u64,
}

/// The shipped contract.
pub const TOLERANCE: Tolerance = Tolerance {
    ratio_permille: 1250,
    memory_slack_bytes: 327_680,
    fit_target_permille: 1245,
};

/// Which ladder flags a row carries: the decode reference (worst content for the decoder) and the encode reference
/// (worst content for the encoder). A row without a flag is bounded from below only, where its quantity is
/// reference-bounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference {
    /// The row is the decode reference.
    pub decode: bool,
    /// The row is the encode reference.
    pub encode: bool,
}

/// An upper bound on the model: `model ≤ permille / 1000 × measured + slack`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    /// The ratio in thousandths.
    pub permille: u64,
    /// The slack in the quantity's unit.
    pub slack: u64,
}

/// How a model value breaks the contract on one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Breach {
    /// The model is below the measurement: unsound.
    Unsound,
    /// The model is above its bound on a bounded row.
    Loose,
    /// IR bytes are not their model: the one quantity with no free constant must match exactly.
    Mismatch,
}

/// The upper bound a quantity's measurement sets on `reference`'s row; `None` when only soundness holds there. Fuel
/// of a decoder and of an encoder is bounded on the reference rows only; every other quantity on every row.
#[must_use]
pub fn upper_bound(quantity: Quantity, reference: Reference) -> Option<Ratio> {
    let ratio = Ratio {
        permille: TOLERANCE.ratio_permille,
        slack: 0,
    };
    match quantity {
        Quantity::DecoderMemory | Quantity::EncoderMemory => Some(Ratio {
            permille: TOLERANCE.ratio_permille,
            slack: TOLERANCE.memory_slack_bytes,
        }),
        Quantity::FuelDecode => reference.decode.then_some(ratio),
        Quantity::FuelEncode => reference.encode.then_some(ratio),
        Quantity::VerifierMemory
        | Quantity::FuelVerify
        | Quantity::IrBytes
        | Quantity::HostBuffer
        | Quantity::HostResult => Some(ratio),
    }
}

/// The breach of the contract by `model` against `measured` on a row with `reference`, or `None` when it holds.
#[must_use]
pub fn breach(
    quantity: Quantity,
    measured: u64,
    model: u64,
    reference: Reference,
) -> Option<Breach> {
    if model < measured {
        return Some(Breach::Unsound);
    }
    if quantity == Quantity::IrBytes && model != measured {
        return Some(Breach::Mismatch);
    }
    let bound = upper_bound(quantity, reference)?;
    let allowed = u128::from(measured)
        .saturating_mul(u128::from(bound.permille))
        .saturating_add(u128::from(bound.slack).saturating_mul(1000));
    (u128::from(model).saturating_mul(1000) > allowed).then_some(Breach::Loose)
}
