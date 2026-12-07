//! The types of the PNG budget report (RES-4, ADR-0003 decision 10): what the caller leaves open, the figures with their
//! sources, the budgets the policy runs under with their origins, the fit, the shortfalls and the report itself. Plain
//! data, with the two small rules that belong to it (a fit of a figure, the policy's effective budgets). The computation
//! that fills them is in the parent module.

use opencdr_ir::Layout;

use crate::Policy;

use super::super::calibration::{Calibration, LadderInfo};
use super::super::defaults::defaults_from;
/// What the caller leaves open about a PNG: its size, and optionally its input layout, its interlacing and its
/// file's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PngInput {
    /// The input's width in pixels.
    pub width: u32,
    /// The input's height in pixels.
    pub height: u32,
    /// The layout the decoder reads the input as (sub-byte greys are `Gray8`). `None`: the worst case over the eight.
    pub input_layout: Option<Layout>,
    /// Whether the input is Adam7-interlaced. `None`: the worst case over both.
    pub interlaced: Option<bool>,
    /// The file's length in bytes. `None`: the natural worst size of a PNG of this layout and size.
    pub file_bytes: Option<u64>,
}

/// The unit a figure is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Bytes.
    Bytes,
    /// Fuel units.
    FuelUnits,
}

/// Where a figure comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A formula of the model, with its constants measured.
    MeasuredModel,
    /// An exact formula of the IR or of the host's own buffers, with no constant to measure.
    Fixed,
    /// A worst-case estimate of the file a caller will hand in or receive, such as the natural PNG size of a picture.
    Assumed,
    /// A constant the model needs has no measured value yet: the figure has no value.
    Unmeasured,
}

/// One figure of the budget: its value in its unit and its source. The value is `None` exactly when the source is
/// [`Source::Unmeasured`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figure {
    /// The value, in `unit`; `None` when unmeasured.
    pub value: Option<u64>,
    /// The unit of `value`.
    pub unit: Unit,
    /// Where the value comes from.
    pub source: Source,
}

/// Where a budget's value comes from: the policy's own, or the generated default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The policy names this budget.
    Policy,
    /// The policy names none: the default applies.
    Default,
}

/// One budget of the policy, with its origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveLimit<T> {
    /// The value the policy runs under.
    pub value: T,
    /// Whether the policy names it or the default supplies it.
    pub origin: Origin,
}

/// The six budgets the policy runs under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveLimits {
    /// The input's byte cap.
    pub max_input_bytes: EffectiveLimit<u64>,
    /// The IR stream's byte cap.
    pub max_ir_bytes: EffectiveLimit<u64>,
    /// The output's byte cap.
    pub max_output_bytes: EffectiveLimit<u64>,
    /// The memory cap of each VM.
    pub max_memory: EffectiveLimit<u64>,
    /// The fuel cap of each VM.
    pub max_fuel: EffectiveLimit<u64>,
    /// The wall-clock cap of each attempt, in milliseconds.
    pub max_time_ms: EffectiveLimit<u64>,
}

impl EffectiveLimits {
    /// The budgets of `policy`: each one it names, else its generated default under `calibration`.
    #[must_use]
    pub fn of(policy: &Policy, calibration: &Calibration) -> Self {
        let explicit = policy.limits();
        let generated = defaults_from(calibration);
        let time_ms = u64::try_from(generated.max_time.as_millis()).unwrap_or(u64::MAX);
        Self {
            max_input_bytes: effective(explicit.max_input_bytes, generated.max_input_bytes),
            max_ir_bytes: effective(explicit.max_ir_bytes, generated.max_ir_bytes),
            max_output_bytes: effective(explicit.max_output_bytes, generated.max_output_bytes),
            max_memory: effective(explicit.max_memory, generated.max_memory),
            max_fuel: effective(explicit.max_fuel, generated.max_fuel),
            max_time_ms: effective(
                explicit
                    .max_time
                    .map(|time| u64::try_from(time.as_millis()).unwrap_or(u64::MAX)),
                time_ms,
            ),
        }
    }
}

fn effective<T>(explicit: Option<T>, default: T) -> EffectiveLimit<T> {
    match explicit {
        Some(value) => EffectiveLimit {
            value,
            origin: Origin::Policy,
        },
        None => EffectiveLimit {
            value: default,
            origin: Origin::Default,
        },
    }
}

/// What a figure took from the candidates the caller left open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Assumption<T> {
    /// One value: the caller named it, or every candidate agrees.
    Exact(T),
    /// The worst case over these candidates.
    WorstOf(Vec<T>),
}

/// The width and height of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimensions {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
}

/// Whether a figure fits a budget: tri-state, because an unmeasured figure cannot be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The figure is within the budget.
    Fits,
    /// The figure is over the budget.
    DoesNotFit,
    /// The figure has no value, so whether it fits is not known.
    Unknown,
}

impl Fit {
    /// Whether `figure` fits a budget of `limit`.
    #[must_use]
    pub fn of(figure: Figure, limit: u64) -> Self {
        match figure.value {
            None => Self::Unknown,
            Some(value) if value <= limit => Self::Fits,
            Some(_) => Self::DoesNotFit,
        }
    }
}

/// A budget a figure does not fit, and the value the key must reach for it to fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortfall {
    /// The policy key to raise, in its snake spelling (`max_memory`).
    pub key: &'static str,
    /// The figure's value: the budget must be at least this.
    pub needed: u64,
    /// The unit of `needed`.
    pub unit: Unit,
}

/// One VM's budget: its memory and fuel, and whether each fits the policy's cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmBudget {
    /// The VM's memory.
    pub memory: Figure,
    /// The VM's fuel.
    pub fuel: Figure,
    /// Whether the memory fits `max_memory`.
    pub fits_memory: Fit,
    /// Whether the fuel fits `max_fuel`.
    pub fits_fuel: Fit,
}

/// The budget of one PNG under one policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetReport {
    /// The input's size.
    pub input: Dimensions,
    /// The fitted output's size.
    pub output: Dimensions,
    /// Whether the page is resized to its box.
    pub resized: bool,
    /// The input layouts the worst case took.
    pub input_layout: Assumption<Layout>,
    /// The interlacing the worst case took.
    pub interlaced: Assumption<bool>,
    /// The output layouts the worst case took.
    pub output_layout: Assumption<Layout>,
    /// The decoder VM.
    pub decoder: VmBudget,
    /// The decoder's memory over the interlaced candidates, when the caller left the interlacing open.
    pub decoder_memory_if_interlaced: Option<Figure>,
    /// The verifier VM.
    pub verifier: VmBudget,
    /// The encoder VM.
    pub encoder: VmBudget,
    /// The host's frame buffer.
    pub host_buffer: Figure,
    /// The host's per-page results.
    pub host_result: Figure,
    /// The verified IR stream's bytes.
    pub ir_bytes: Figure,
    /// The natural size of the input file, from its layout and size or as the caller gave it.
    pub input_bytes: Figure,
    /// The natural size of the output file, the largest over the candidates.
    pub output_bytes: Figure,
    /// Whether the input file's size fits `max_input_bytes`.
    pub input_fits: Fit,
    /// The budgets the policy runs under.
    pub limits: EffectiveLimits,
    /// Each VM figure or byte cap that does not fit its budget, and the value its key must reach.
    pub shortfalls: Vec<Shortfall>,
    /// The measurement the constants come from.
    pub ladder: LadderInfo,
}
