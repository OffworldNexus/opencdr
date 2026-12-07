//! RES-3 (report): the budget of one PNG is typed and follows its inputs. The figures change with the size, the fit box,
//! the channels, the depth and the policy's memory cap; an oversize refusal is returned, not computed around; the
//! worst case and the exact case say which candidates they took; and an unmeasured constant is said to be unmeasured.
//! The memory figures use a unit calibration, a shape check and not a measurement; the shipped figures come from the
//! generated measurement only.

use opencdr_ir::Layout;
use opencdr_policy::resource::{
    Assumption, BudgetReport, Calibration, Constant, PngInput, RATIO_SCALE, Source,
    png_budget_report, png_budget_report_with,
};
use opencdr_policy::{BitDepth, Channels, Code, Format, Kind, Oversize, Policy};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn base() -> Result<Policy, String> {
    Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .build()
        .map_err(|error| format!("the policy is refused: {error:?}"))
}

fn input(width: u32, height: u32) -> PngInput {
    PngInput {
        width,
        height,
        input_layout: None,
        interlaced: None,
        file_bytes: None,
    }
}

fn unit_calibration() -> Calibration {
    let ones = [[RATIO_SCALE; 8]; 8];
    Constant::ALL
        .into_iter()
        .fold(Calibration::unmeasured(), |calibration, constant| {
            calibration.with(constant, RATIO_SCALE)
        })
        .with_table(opencdr_policy::resource::RateTable::Decode, ones)
        .with_table(opencdr_policy::resource::RateTable::Encode, ones)
}

fn report(policy: &Policy, input: &PngInput) -> Result<BudgetReport, String> {
    png_budget_report_with(policy, input, &unit_calibration()).map_err(|r| r.render())
}

#[test]
fn res_3_report_numbers_change_with_the_size() -> TestResult {
    let policy = base()?;
    let small = report(&policy, &input(200, 200))?;
    let big = report(&policy, &input(4_000, 4_000))?;
    assert!(big.decoder.memory.value > small.decoder.memory.value);
    assert!(big.ir_bytes.value > small.ir_bytes.value);
    assert!(big.input_bytes.value > small.input_bytes.value);
    Ok(())
}

#[test]
fn res_3_report_numbers_change_with_the_fit_box() -> TestResult {
    let unboxed = base()?;
    let boxed = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .max_dimensions(100, 100)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let page = input(200, 200);
    let free = report(&unboxed, &page)?;
    let fitted = report(&boxed, &page)?;
    assert!(!free.resized);
    assert!(fitted.resized);
    assert_eq!((fitted.output.width, fitted.output.height), (100, 100));
    assert!(fitted.ir_bytes.value < free.ir_bytes.value);
    Ok(())
}

#[test]
fn res_3_report_numbers_change_with_the_channels_and_the_depth() -> TestResult {
    let auto = base()?;
    let gray = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .channels(Channels::Gray)
        .bit_depth(BitDepth::Eight)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let page = input(256, 256);
    let worst = report(&auto, &page)?;
    let grey = report(&gray, &page)?;
    assert_eq!(grey.output_layout, Assumption::Exact(Layout::Gray8));
    assert!(grey.ir_bytes.value < worst.ir_bytes.value);
    Ok(())
}

#[test]
fn res_3_max_memory_flips_the_memory_fit() -> TestResult {
    let tight = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .max_memory(1_024)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    let page = input(1_024, 1_024);
    assert_eq!(report(&tight, &page)?.decoder.fits_memory, Some(false));
    assert_eq!(report(&base()?, &page)?.decoder.fits_memory, Some(true));
    Ok(())
}

#[test]
fn res_3_an_oversize_refusal_is_returned() -> TestResult {
    let reject = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .max_dimensions(100, 100)
        .oversize(Oversize::Reject)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    match png_budget_report(&reject, &input(200, 200)) {
        Err(rejected) => assert!(matches!(rejected.code(), Code::DimensionsExceeded)),
        Ok(_) => return Err("an oversize page under reject was reported as a budget".into()),
    }
    Ok(())
}

#[test]
fn res_3_worst_case_and_exact_say_which_candidates_they_took() -> TestResult {
    let policy = base()?;
    let open = png_budget_report_with(&policy, &input(256, 256), &unit_calibration())
        .map_err(|r| r.render())?;
    assert_eq!(open.input_layout, Assumption::WorstOf(LAYOUTS_ALL.to_vec()));
    assert_eq!(
        open.interlaced,
        Assumption::WorstOf(vec![false, true]),
        "an open interlacing is both"
    );
    assert!(
        open.decoder_interlaced_memory.is_some(),
        "an open interlacing reports the interlaced decoder"
    );
    let closed = PngInput {
        input_layout: Some(Layout::Rgb8),
        interlaced: Some(false),
        ..input(256, 256)
    };
    let exact = report(&policy, &closed)?;
    assert_eq!(exact.input_layout, Assumption::Exact(Layout::Rgb8));
    assert_eq!(exact.interlaced, Assumption::Exact(false));
    assert_eq!(exact.output_layout, Assumption::Exact(Layout::Rgb8));
    assert!(exact.decoder_interlaced_memory.is_none());
    assert!(open.decoder.memory.value >= exact.decoder.memory.value);
    Ok(())
}

#[test]
fn res_3_interlacing_adds_the_adam7_term() -> TestResult {
    let policy = base()?;
    let flat = PngInput {
        input_layout: Some(Layout::Rgba8),
        interlaced: Some(false),
        ..input(512, 512)
    };
    let adam = PngInput {
        interlaced: Some(true),
        ..flat
    };
    let plain = report(&policy, &flat)?.decoder.memory.value;
    let interlaced = report(&policy, &adam)?.decoder.memory.value;
    assert!(
        interlaced > plain,
        "an Adam7 picture holds its input's pixels"
    );
    Ok(())
}

#[test]
fn res_3_the_shipped_report_has_no_unmeasured_figure_and_follows_the_size() -> TestResult {
    // The shipped calibration is the measurement (`png_measured.rs`): every PNG figure is a number, not "unmeasured".
    let policy = base()?;
    let small = png_budget_report(&policy, &input(200, 200)).map_err(|r| r.render())?;
    let big = png_budget_report(&policy, &input(4_000, 4_000)).map_err(|r| r.render())?;
    for report in [&small, &big] {
        for figure in [
            report.decoder.memory,
            report.decoder.fuel,
            report.verifier.memory,
            report.verifier.fuel,
            report.encoder.memory,
            report.encoder.fuel,
            report.host_buffer,
            report.host_result,
            report.ir_bytes,
            report.input_bytes,
        ] {
            assert_ne!(figure.source, Source::Unmeasured, "{figure:?}");
        }
        assert!(
            report.decoder.fits_memory.is_some(),
            "the memory fit is known"
        );
    }
    assert!(big.decoder.memory.value > small.decoder.memory.value);
    assert!(big.decoder.fuel.value > small.decoder.fuel.value);
    assert!(big.ir_bytes.value > small.ir_bytes.value);
    assert_eq!(big.host_buffer.value, 524_296);
    Ok(())
}

#[test]
fn res_3_the_input_file_is_checked_against_its_cap() -> TestResult {
    let small_cap = Policy::builder()
        .kind(Kind::Image)
        .output_format(Format::Png)
        .max_input_bytes(10)
        .build()
        .map_err(|error| format!("{error:?}"))?;
    assert!(!report(&small_cap, &input(200, 200))?.input_fits);
    assert!(report(&base()?, &input(200, 200))?.input_fits);
    Ok(())
}

const LAYOUTS_ALL: [Layout; 8] = [
    Layout::Rgb8,
    Layout::Rgba8,
    Layout::Gray8,
    Layout::GrayAlpha8,
    Layout::Rgb16,
    Layout::Rgba16,
    Layout::Gray16,
    Layout::GrayAlpha16,
];
