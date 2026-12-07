//! The budget of one PNG (RES-4, ADR-0003 decision 10): every figure the model gives for the input's size under a
//! policy, as typed data. Each figure is the worst case over the candidates the caller left open (the input layouts
//! and the interlacing), and the report says which candidates it took. A figure whose constant is not measured has no
//! value (`None`) and `Source::Unmeasured`; a figure that does not fit a budget is named in `shortfalls`. Rendering is
//! the caller's. The types are in `report/types.rs`; this module computes them.

use opencdr_core::Orientation;
use opencdr_ir::Layout;

use crate::{BitDepth, Channels, Code, Policy, Rejected, fit_page};

use super::basis::PngShape;
use super::calibration::{Calibration, LAYOUTS};
use super::expr::{Env, ModelError};
use super::file_size::natural_file_bytes;
use super::png_measured;
use super::{Quantity, Term, evaluate, png_model};

mod types;

pub use types::{
    Assumption, BudgetReport, Dimensions, EffectiveLimit, EffectiveLimits, Figure, Fit, Origin,
    PngInput, Shortfall, Source, Unit, VmBudget,
};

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
    let limits = EffectiveLimits::of(policy, calibration);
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
    let decoder_memory_if_interlaced = match input.interlaced {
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
        value: shapes.iter().map(|shape| shape.file_bytes).max(),
        unit: Unit::Bytes,
        source: Source::Assumed,
    };
    let output_bytes = Figure {
        value: output_file_bytes(&shapes)?,
        unit: Unit::Bytes,
        source: Source::Assumed,
    };
    let ir_bytes = model.figure(Quantity::IrBytes, &shapes)?;
    let input_fits = Fit::of(input_bytes, limits.max_input_bytes.value);
    let shortfalls = shortfalls(
        [&decoder, &encoder, &verifier],
        [
            ("max_ir_bytes", ir_bytes, limits.max_ir_bytes.value),
            ("max_input_bytes", input_bytes, limits.max_input_bytes.value),
            (
                "max_output_bytes",
                output_bytes,
                limits.max_output_bytes.value,
            ),
        ],
    );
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
        decoder_memory_if_interlaced,
        verifier,
        encoder,
        host_buffer: model.figure(Quantity::HostBuffer, &shapes)?,
        host_result: model.figure(Quantity::HostResult, &shapes)?,
        ir_bytes,
        input_bytes,
        output_bytes,
        input_fits,
        limits,
        shortfalls,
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

/// The figure of `quantity` at `value`: its unit and source are the quantity's; an unmeasured value has no value.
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
            value: Some(value),
            unit,
            source,
        },
        None => Figure {
            value: None,
            unit,
            source: Source::Unmeasured,
        },
    }
}

/// A VM's budget from its memory and fuel figures and the policy's caps.
fn vm(memory: Figure, fuel: Figure, limits: &EffectiveLimits) -> VmBudget {
    VmBudget {
        fits_memory: Fit::of(memory, limits.max_memory.value),
        fits_fuel: Fit::of(fuel, limits.max_fuel.value),
        memory,
        fuel,
    }
}

/// Every VM figure and byte cap over its budget, in the order of the resource page: VM memory, VM fuel, then the byte
/// caps. An unmeasured figure is never a shortfall: its fit is unknown.
fn shortfalls(vms: [&VmBudget; 3], byte_caps: [(&'static str, Figure, u64); 3]) -> Vec<Shortfall> {
    let mut found = Vec::new();
    for vm_budget in vms {
        push_shortfall(
            &mut found,
            "max_memory",
            vm_budget.memory,
            vm_budget.fits_memory,
        );
    }
    for vm_budget in vms {
        push_shortfall(&mut found, "max_fuel", vm_budget.fuel, vm_budget.fits_fuel);
    }
    for (key, figure, limit) in byte_caps {
        push_shortfall(&mut found, key, figure, Fit::of(figure, limit));
    }
    found
}

/// Records `figure` as a shortfall of `key` when it does not fit.
fn push_shortfall(found: &mut Vec<Shortfall>, key: &'static str, figure: Figure, fit: Fit) {
    if let (Fit::DoesNotFit, Some(needed)) = (fit, figure.value) {
        found.push(Shortfall {
            key,
            needed,
            unit: figure.unit,
        });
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

/// The largest natural PNG file of the candidates' output layouts at their fitted size, written sequentially.
fn output_file_bytes(shapes: &[PngShape]) -> Result<Option<u64>, Box<Rejected>> {
    let mut largest: Option<u64> = None;
    for shape in shapes {
        let bytes = natural_file_bytes(shape.out_layout, shape.width, shape.height, false)
            .map_err(|_| model_fault())?;
        largest = Some(largest.map_or(bytes, |known| known.max(bytes)));
    }
    Ok(largest)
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
