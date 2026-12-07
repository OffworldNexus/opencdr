//! The default budgets, generated from the model (ADR-0003 decision 10). A policy that names no budget runs under these:
//! each is the model's worst case for the reference workload, rounded up to a power of two, so a default is never a typed
//! number. The one exception is `max_time`: time is a non-deterministic backstop (ADR-0003 decision 7) that no model
//! generates, so it is the named constant [`DEFAULT_MAX_TIME`].
//!
//! The model is read directly (no policy is consulted), so the defaults never depend on the budgets they supply. If the
//! shipped calibration has no measurement, the generated defaults are zero: a run under them is refused, never
//! admitted under an invented number. The defaults are tested to be non-zero for the shipped measurement.

use core::time::Duration;

use opencdr_ir::Layout;

use super::Quantity;
use super::basis::{PngShape, png_value};
use super::calibration::{Calibration, LAYOUTS};
use super::expr::ModelError;
use super::file_size::natural_file_bytes;
use super::report::output_layout;
use crate::limits::Limits;
use crate::value::{BitDepth, Channels};

/// The workload the defaults are the worst case of: a square PNG of any layout, interlaced or not, that is not resized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReferenceWorkload {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// What the workload is, in words.
    pub description: &'static str,
}

/// The reference workload: 4096 × 4096, 16.8 megapixels, the largest square a default policy is meant to admit.
pub const REFERENCE_WORKLOAD: ReferenceWorkload = ReferenceWorkload {
    width: 4096,
    height: 4096,
    description: "a 16.8 megapixel PNG of any layout, interlaced or not, no resize",
};

/// The wall-clock backstop of one attempt when a policy names none: 30 seconds. Time is not deterministic and no model
/// generates it (ADR-0003 decision 7): the epoch ticker enforces it, and it is a documented constant, not a measurement.
pub const DEFAULT_MAX_TIME: Duration = Duration::from_secs(30);

/// The bytes a generated output cap adds to the widest output's file, for the metadata a `keep` policy writes (an ICC
/// profile, EXIF): one mebibyte.
const OUTPUT_MARGIN_BYTES: u64 = 1 << 20;

/// The widest output layout: 16-bit RGBA, 8 bytes per pixel. Its IR bytes and file bound the output caps.
const WIDEST_LAYOUT: Layout = Layout::Rgba16;

/// The generated budgets, one value each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Defaults {
    /// The input file's byte cap.
    pub(crate) max_input_bytes: u64,
    /// The IR stream's byte cap.
    pub(crate) max_ir_bytes: u64,
    /// The output file's byte cap.
    pub(crate) max_output_bytes: u64,
    /// The memory cap of each VM.
    pub(crate) max_memory: u64,
    /// The fuel cap of each VM.
    pub(crate) max_fuel: u64,
    /// The wall-clock cap of each attempt.
    pub(crate) max_time: Duration,
}

impl Defaults {
    /// Every generated budget zero: the fail-closed defaults of an unmeasured calibration.
    const ZERO: Self = Self {
        max_input_bytes: 0,
        max_ir_bytes: 0,
        max_output_bytes: 0,
        max_memory: 0,
        max_fuel: 0,
        max_time: DEFAULT_MAX_TIME,
    };
}

/// The defaults of `calibration`: the model's worst case for [`REFERENCE_WORKLOAD`], rounded up to powers of two.
/// Zero for every model-generated budget when `calibration` does not measure the model.
pub(crate) fn defaults_from(calibration: &Calibration) -> Defaults {
    model_defaults(calibration).unwrap_or(Defaults::ZERO)
}

/// The default budgets of a policy that names none, as a [`Limits`] with every field set.
///
/// Each value is the model's worst case for [`REFERENCE_WORKLOAD`] over the input layouts and over interlaced and
/// sequential files, with the policy's default output (`auto` channels at 8 bits), rounded up to a power of two:
///
/// - `max_memory`: the largest of the three VMs' memory (decoder, verifier, encoder).
/// - `max_fuel`: the largest of the three VMs' fuel.
/// - `max_input_bytes`: the largest natural PNG file of the workload (incompressible).
/// - `max_ir_bytes`: the IR bytes of the workload at the widest output layout (16-bit RGBA).
/// - `max_output_bytes`: the natural PNG file of the widest output, plus one mebibyte of metadata.
/// - `max_time`: [`DEFAULT_MAX_TIME`].
#[must_use]
pub fn generated_defaults() -> Limits {
    let defaults = defaults_from(&Calibration::png());
    Limits {
        max_input_bytes: Some(defaults.max_input_bytes),
        max_ir_bytes: Some(defaults.max_ir_bytes),
        max_output_bytes: Some(defaults.max_output_bytes),
        max_memory: Some(defaults.max_memory),
        max_fuel: Some(defaults.max_fuel),
        max_time: Some(defaults.max_time),
    }
}

fn model_defaults(calibration: &Calibration) -> Result<Defaults, ModelError> {
    let (width, height) = (REFERENCE_WORKLOAD.width, REFERENCE_WORKLOAD.height);
    let mut max_input_bytes: u64 = 0;
    let mut max_memory: u64 = 0;
    let mut max_fuel: u64 = 0;
    for in_layout in LAYOUTS {
        for interlaced in [false, true] {
            let file_bytes = natural_file_bytes(in_layout, width, height, interlaced)?;
            let shape = PngShape {
                in_width: width,
                in_height: height,
                width,
                height,
                in_layout,
                out_layout: output_layout(Channels::Auto, BitDepth::Eight, in_layout),
                interlaced,
                file_bytes,
            };
            max_input_bytes = max_input_bytes.max(file_bytes);
            for quantity in [
                Quantity::DecoderMemory,
                Quantity::EncoderMemory,
                Quantity::VerifierMemory,
            ] {
                max_memory = max_memory.max(png_value(&shape, quantity, calibration)?);
            }
            for quantity in [
                Quantity::FuelDecode,
                Quantity::FuelEncode,
                Quantity::FuelVerify,
            ] {
                max_fuel = max_fuel.max(png_value(&shape, quantity, calibration)?);
            }
        }
    }
    let widest = PngShape {
        in_width: width,
        in_height: height,
        width,
        height,
        in_layout: Layout::Rgb8,
        out_layout: WIDEST_LAYOUT,
        interlaced: false,
        file_bytes: 0,
    };
    let ir_bytes = png_value(&widest, Quantity::IrBytes, calibration)?;
    let output_file = natural_file_bytes(WIDEST_LAYOUT, width, height, false)?;
    let max_output_bytes = output_file
        .checked_add(OUTPUT_MARGIN_BYTES)
        .ok_or(ModelError::Overflow)?;
    Ok(Defaults {
        max_input_bytes: power_of_two_at_least(max_input_bytes),
        max_ir_bytes: power_of_two_at_least(ir_bytes),
        max_output_bytes: power_of_two_at_least(max_output_bytes),
        max_memory: power_of_two_at_least(max_memory),
        max_fuel: power_of_two_at_least(max_fuel),
        max_time: DEFAULT_MAX_TIME,
    })
}

/// The smallest power of two that is at least `value`; `u64::MAX` when none fits.
fn power_of_two_at_least(value: u64) -> u64 {
    value.checked_next_power_of_two().unwrap_or(u64::MAX)
}
