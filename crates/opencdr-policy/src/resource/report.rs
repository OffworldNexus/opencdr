//! The budget of one PNG (RES-4, ADR-0003 decision 10): every figure the model gives for the input's size under a
//! policy, as typed data. Each figure is the worst case over the candidates the caller left open (the input layouts
//! and the interlacing), and the report says which candidates it took. A figure whose constant is not measured is
//! `Source::Unmeasured`, never a number. Rendering is the caller's.

use core::time::Duration;

use opencdr_core::Orientation;
use opencdr_ir::Layout;

use crate::limits::{
    INTERIM_DEFAULT_MAX_FUEL, INTERIM_DEFAULT_MAX_INPUT_BYTES, INTERIM_DEFAULT_MAX_IR_BYTES,
    INTERIM_DEFAULT_MAX_MEMORY, INTERIM_DEFAULT_MAX_OUTPUT_BYTES, INTERIM_DEFAULT_MAX_TIME,
};
use crate::{BitDepth, Channels, Code, Policy, Rejected, fit_page};

use super::basis::PngShape;
use super::calibration::{Calibration, LAYOUTS, LadderInfo};
use super::expr::{Env, ModelError};
use super::file_size::natural_file_bytes;
use super::png_measured;
use super::{Quantity, Term, evaluate, png_model};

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
    /// A constant the model needs has no measured value yet: the figure is not known.
    Unmeasured,
}

/// One figure of the budget: its value in its unit and its source. The value is zero when the source is
/// [`Source::Unmeasured`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figure {
    /// The value, in `unit`.
    pub value: u64,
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
    /// The wall-clock cap of each attempt.
    pub max_time: EffectiveLimit<Duration>,
}

impl EffectiveLimits {
    /// The budgets of `policy`: each one it names, else its default.
    #[must_use]
    pub fn of(policy: &Policy) -> Self {
        let explicit = policy.limits();
        Self {
            max_input_bytes: effective(explicit.max_input_bytes, INTERIM_DEFAULT_MAX_INPUT_BYTES),
            max_ir_bytes: effective(explicit.max_ir_bytes, INTERIM_DEFAULT_MAX_IR_BYTES),
            max_output_bytes: effective(
                explicit.max_output_bytes,
                INTERIM_DEFAULT_MAX_OUTPUT_BYTES,
            ),
            max_memory: effective(explicit.max_memory, INTERIM_DEFAULT_MAX_MEMORY),
            max_fuel: effective(explicit.max_fuel, INTERIM_DEFAULT_MAX_FUEL),
            max_time: effective(explicit.max_time, INTERIM_DEFAULT_MAX_TIME),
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

/// One VM's budget: its memory and fuel, and whether each fits the policy's cap. A fit is `None` when the figure is
/// unmeasured, since a fit is then unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VmBudget {
    /// The VM's memory.
    pub memory: Figure,
    /// The VM's fuel.
    pub fuel: Figure,
    /// Whether the memory fits `max_memory`.
    pub fits_memory: Option<bool>,
    /// Whether the fuel fits `max_fuel`.
    pub fits_fuel: Option<bool>,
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
    pub decoder_interlaced_memory: Option<Figure>,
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
    /// Whether the input file's size fits `max_input_bytes`.
    pub input_fits: bool,
    /// The budgets the policy runs under.
    pub limits: EffectiveLimits,
    /// The measurement the constants come from.
    pub ladder: LadderInfo,
}

/// The budget of a PNG under `policy`, with the constants the shipped measurement gives.
///
/// # Errors
///
/// The refusal the policy gives the size (`oversize = reject` over its box or pixel cap).
pub fn png_budget_report(policy: &Policy, input: &PngInput) -> Result<BudgetReport, Box<Rejected>> {
    png_budget_report_with(policy, input, &Calibration::png())
}

/// The budget of a PNG under `policy` with the constants of `calibration`. The shipped report is
/// [`png_budget_report`]; a calibration other than the shipped one only checks the shape of the figures.
///
/// # Errors
///
/// The refusal the policy gives the size (`oversize = reject` over its box or pixel cap).
pub fn png_budget_report_with(
    policy: &Policy,
    input: &PngInput,
    calibration: &Calibration,
) -> Result<BudgetReport, Box<Rejected>> {
    let fitted = fit_page(
        input.width,
        input.height,
        policy.page_caps(),
        policy.oversize(),
    )?;
    let shapes = candidates(policy, input, fitted.width, fitted.height)?;
    let model = Model {
        terms: png_model(Orientation::Normal),
        calibration,
    };
    let limits = EffectiveLimits::of(policy);
    let decoder = vm(
        model.figure(Quantity::DecoderMemory, &shapes)?,
        model.figure(Quantity::FuelDecode, &shapes)?,
        &limits,
    );
    let verifier = vm(
        model.figure(Quantity::VerifierMemory, &shapes)?,
        model.figure(Quantity::FuelVerify, &shapes)?,
        &limits,
    );
    let encoder = vm(
        model.figure(Quantity::EncoderMemory, &shapes)?,
        model.figure(Quantity::FuelEncode, &shapes)?,
        &limits,
    );
    let decoder_interlaced_memory = match input.interlaced {
        None => {
            let interlaced: Vec<PngShape> = shapes
                .iter()
                .copied()
                .filter(|shape| shape.interlaced)
                .collect();
            Some(model.figure(Quantity::DecoderMemory, &interlaced)?)
        }
        Some(_) => None,
    };
    let input_bytes = Figure {
        value: shapes
            .iter()
            .map(|shape| shape.file_bytes)
            .max()
            .unwrap_or(0),
        unit: Unit::Bytes,
        source: Source::Fixed,
    };
    Ok(BudgetReport {
        input: Dimensions {
            width: input.width,
            height: input.height,
        },
        output: Dimensions {
            width: fitted.width,
            height: fitted.height,
        },
        resized: fitted.fitted,
        input_layout: input_assumption(input.input_layout),
        interlaced: interlace_assumption(input.interlaced),
        output_layout: output_assumption(&shapes),
        decoder,
        decoder_interlaced_memory,
        verifier,
        encoder,
        host_buffer: model.figure(Quantity::HostBuffer, &shapes)?,
        host_result: model.figure(Quantity::HostResult, &shapes)?,
        ir_bytes: model.figure(Quantity::IrBytes, &shapes)?,
        input_fits: input_bytes.value <= limits.max_input_bytes.value,
        input_bytes,
        limits,
        ladder: png_measured::LADDER,
    })
}

/// The formulas and the constants one report evaluates.
struct Model<'a> {
    terms: Vec<Term>,
    calibration: &'a Calibration,
}

impl Model<'_> {
    /// The figure of `quantity`, its worst case over `shapes`.
    fn figure(&self, quantity: Quantity, shapes: &[PngShape]) -> Result<Figure, Box<Rejected>> {
        Ok(figure_of(quantity, self.worst(quantity, shapes)?))
    }

    /// The largest value of `quantity` over `shapes`; `None` when a constant it needs is unmeasured.
    fn worst(&self, quantity: Quantity, shapes: &[PngShape]) -> Result<Option<u64>, Box<Rejected>> {
        let mut largest = 0_u64;
        for shape in shapes {
            let doc = shape.doc();
            let env = Env {
                doc: &doc,
                calibration: self.calibration,
            };
            match evaluate(&self.terms, quantity, &env) {
                Ok(value) => largest = largest.max(value),
                Err(ModelError::Unmeasured(_) | ModelError::UnmeasuredTable(_)) => {
                    return Ok(None);
                }
                Err(_) => return Err(model_fault()),
            }
        }
        Ok(Some(largest))
    }
}

/// The figure of `quantity` at `value`: its unit and source are the quantity's, and an unmeasured value has none.
fn figure_of(quantity: Quantity, value: Option<u64>) -> Figure {
    let (unit, source) = match quantity {
        Quantity::FuelDecode | Quantity::FuelVerify | Quantity::FuelEncode => {
            (Unit::FuelUnits, Source::MeasuredModel)
        }
        Quantity::DecoderMemory | Quantity::VerifierMemory | Quantity::EncoderMemory => {
            (Unit::Bytes, Source::MeasuredModel)
        }
        Quantity::HostBuffer | Quantity::HostResult | Quantity::IrBytes => {
            (Unit::Bytes, Source::Fixed)
        }
    };
    match value {
        Some(value) => Figure {
            value,
            unit,
            source,
        },
        None => Figure {
            value: 0,
            unit,
            source: Source::Unmeasured,
        },
    }
}

/// A VM's budget from its memory and fuel figures and the policy's caps.
fn vm(memory: Figure, fuel: Figure, limits: &EffectiveLimits) -> VmBudget {
    VmBudget {
        fits_memory: fits(&memory, limits.max_memory.value),
        fits_fuel: fits(&fuel, limits.max_fuel.value),
        memory,
        fuel,
    }
}

/// Whether a figure is within `limit`, or `None` when it is unmeasured.
fn fits(figure: &Figure, limit: u64) -> Option<bool> {
    match figure.source {
        Source::Unmeasured => None,
        Source::MeasuredModel | Source::Fixed => Some(figure.value <= limit),
    }
}

/// The candidate shapes the caller left open: every input layout and interlacing the input allows, each with its
/// output layout and its file's length.
fn candidates(
    policy: &Policy,
    input: &PngInput,
    width: u32,
    height: u32,
) -> Result<Vec<PngShape>, Box<Rejected>> {
    let inputs = input
        .input_layout
        .map_or_else(|| LAYOUTS.to_vec(), |layout| vec![layout]);
    let interlacing = input
        .interlaced
        .map_or_else(|| vec![false, true], |flag| vec![flag]);
    let mut shapes = Vec::with_capacity(inputs.len().saturating_mul(interlacing.len()));
    for &in_layout in &inputs {
        for &interlaced in &interlacing {
            let file_bytes = match input.file_bytes {
                Some(bytes) => bytes,
                None => natural_file_bytes(in_layout, input.width, input.height, interlaced)
                    .map_err(|_| model_fault())?,
            };
            shapes.push(PngShape {
                in_width: input.width,
                in_height: input.height,
                width,
                height,
                in_layout,
                out_layout: output_layout(policy.channels(), policy.bit_depth(), in_layout),
                interlaced,
                file_bytes,
            });
        }
    }
    Ok(shapes)
}

/// The output layout of an input layout under the policy's channels and depth. `auto` keeps the alpha twin of RGB
/// when the input has alpha, else RGB; greys stay RGB, as the decoder writes them.
#[must_use]
pub fn output_layout(channels: Channels, depth: BitDepth, input: Layout) -> Layout {
    if let Some(layout) = channels.layout(depth) {
        return layout;
    }
    let alpha = matches!(
        input,
        Layout::Rgba8 | Layout::GrayAlpha8 | Layout::Rgba16 | Layout::GrayAlpha16
    );
    match (alpha, depth) {
        (true, BitDepth::Eight) => Layout::Rgba8,
        (true, BitDepth::Sixteen) => Layout::Rgba16,
        (false, BitDepth::Eight) => Layout::Rgb8,
        (false, BitDepth::Sixteen) => Layout::Rgb16,
    }
}

fn input_assumption(layout: Option<Layout>) -> Assumption<Layout> {
    match layout {
        Some(layout) => Assumption::Exact(layout),
        None => Assumption::WorstOf(LAYOUTS.to_vec()),
    }
}

fn interlace_assumption(interlaced: Option<bool>) -> Assumption<bool> {
    match interlaced {
        Some(flag) => Assumption::Exact(flag),
        None => Assumption::WorstOf(vec![false, true]),
    }
}

/// The distinct output layouts of `shapes`: one is exact, several are the worst case over them.
fn output_assumption(shapes: &[PngShape]) -> Assumption<Layout> {
    let mut outputs: Vec<Layout> = Vec::new();
    for shape in shapes {
        if !outputs.contains(&shape.out_layout) {
            outputs.push(shape.out_layout);
        }
    }
    match outputs.as_slice() {
        [only] => Assumption::Exact(*only),
        _ => Assumption::WorstOf(outputs),
    }
}

/// The error a model formula raises on a size the policy admitted: a fault of the model, reported as internal.
fn model_fault() -> Box<Rejected> {
    Box::new(Rejected::new(Code::InternalError))
}
