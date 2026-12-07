//! RES-4 (defaults, ADR-0003 decision 10): a policy that names no budget runs under budgets the model generates. Each
//! generated cap is a power of two, at least the figure it bounds on the reference workload, and less than twice the
//! largest such figure: the rounding is the only slack. The one named constant is `max_time`, which no model generates.
//! The figures are the shipped measurement's; no test here types a number of the model.

use opencdr_ir::Layout;
use opencdr_policy::resource::{
    BudgetReport, DEFAULT_MAX_TIME, Figure, Fit, PngInput, REFERENCE_WORKLOAD, Source,
    generated_defaults, png_budget_report,
};
use opencdr_policy::{Format, Kind, Policy};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn default_policy() -> Result<Policy, String> {
    Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .build()
        .map_err(|error| format!("{error:?}"))
}

fn reference(input_layout: Option<Layout>) -> PngInput {
    PngInput {
        width: REFERENCE_WORKLOAD.width,
        height: REFERENCE_WORKLOAD.height,
        input_layout,
        interlaced: None,
        file_bytes: None,
    }
}

fn report(input: &PngInput) -> Result<BudgetReport, String> {
    png_budget_report(&default_policy()?, input).map_err(|rejected| rejected.render())
}

/// The value of a figure that must have one: a figure without a value fails the test by name.
fn known(figure: Figure) -> Result<u64, String> {
    figure
        .value
        .ok_or_else(|| format!("{figure:?} has no value"))
}

#[test]
fn res_4_every_generated_cap_is_a_power_of_two_and_the_time_is_the_named_constant() -> TestResult {
    let limits = generated_defaults();
    for (name, value) in [
        ("max_input_bytes", limits.max_input_bytes),
        ("max_ir_bytes", limits.max_ir_bytes),
        ("max_output_bytes", limits.max_output_bytes),
        ("max_memory", limits.max_memory),
        ("max_fuel", limits.max_fuel),
    ] {
        let value = value.ok_or_else(|| format!("{name} is not generated"))?;
        assert!(
            value.is_power_of_two(),
            "{name} = {value} is not a power of two"
        );
    }
    assert_eq!(limits.max_time, Some(DEFAULT_MAX_TIME));
    Ok(())
}

#[test]
fn res_4_the_caps_bound_the_reference_workload_and_round_it_up_once() -> TestResult {
    let limits = generated_defaults();
    let worst = report(&reference(None))?;

    let memory = [
        known(worst.decoder.memory)?,
        known(worst.encoder.memory)?,
        known(worst.verifier.memory)?,
    ];
    let largest_memory = memory.into_iter().max().unwrap_or(0);
    let memory_cap = limits.max_memory.ok_or("max_memory is not generated")?;
    assert!(memory_cap >= largest_memory, "the memory cap is below a VM");
    assert!(
        memory_cap / 2 < largest_memory,
        "the memory cap is more than a rounding above"
    );

    let fuel = [
        known(worst.decoder.fuel)?,
        known(worst.encoder.fuel)?,
        known(worst.verifier.fuel)?,
    ];
    let largest_fuel = fuel.into_iter().max().unwrap_or(0);
    let fuel_cap = limits.max_fuel.ok_or("max_fuel is not generated")?;
    assert!(fuel_cap >= largest_fuel, "the fuel cap is below a VM");
    assert!(
        fuel_cap / 2 < largest_fuel,
        "the fuel cap is more than a rounding above"
    );

    let input_file = known(worst.input_bytes)?;
    let input_cap = limits
        .max_input_bytes
        .ok_or("max_input_bytes is not generated")?;
    assert!(
        input_cap >= input_file,
        "the input cap is below the largest file"
    );
    assert!(
        input_cap / 2 < input_file,
        "the input cap is more than a rounding above"
    );

    let ir_cap = limits.max_ir_bytes.ok_or("max_ir_bytes is not generated")?;
    assert!(
        ir_cap >= known(worst.ir_bytes)?,
        "the IR cap is below the auto-output IR bytes"
    );
    let output_cap = limits
        .max_output_bytes
        .ok_or("max_output_bytes is not generated")?;
    assert!(
        output_cap >= input_file,
        "the output cap is below a PNG of the workload"
    );
    Ok(())
}

#[test]
fn res_4_a_4096_square_rgba8_png_fits_the_generated_defaults() -> TestResult {
    // The incompressible case the defaults must admit: every VM and the input file, under no named budget.
    let rgba8 = report(&reference(Some(Layout::Rgba8)))?;
    for (name, fit) in [
        ("decoder memory", rgba8.decoder.fits_memory),
        ("verifier memory", rgba8.verifier.fits_memory),
        ("encoder memory", rgba8.encoder.fits_memory),
        ("decoder fuel", rgba8.decoder.fits_fuel),
        ("verifier fuel", rgba8.verifier.fits_fuel),
        ("encoder fuel", rgba8.encoder.fits_fuel),
    ] {
        assert_eq!(fit, Fit::Fits, "{name} does not fit the generated default");
    }
    assert_eq!(
        rgba8.input_fits,
        Fit::Fits,
        "the input file does not fit the generated input cap"
    );
    assert_ne!(rgba8.decoder.memory.source, Source::Unmeasured);
    Ok(())
}

#[test]
fn res_4_a_named_budget_stays_and_the_others_come_from_the_model() -> TestResult {
    let named = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .max_memory(1 << 20)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let resolved = named.resolved_limits();
    let generated = generated_defaults();
    assert_eq!(
        resolved.max_memory,
        Some(1 << 20),
        "the policy's memory is kept"
    );
    assert_eq!(
        resolved.max_fuel, generated.max_fuel,
        "an unnamed fuel is the generated one"
    );
    assert_eq!(
        resolved.max_time, generated.max_time,
        "an unnamed time is the named constant"
    );
    Ok(())
}
