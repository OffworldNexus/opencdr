//! The PNG size-ladder measurement (ADR-0003 decision 10; issue #33). Runs every row of `png_ladder()` through the real
//! PNG host. The first line is the contract (`TOLERANCE`) and the ladder's size. Then, without a flag, one JSON object per
//! row with every field of the measurement and the model's basis for the row's features (`png_basis`), which the fit
//! (`scripts/budgets_fit.py`) reads. With `--check`, no JSON: every row is evaluated against the committed constants
//! (`Calibration::png`), violations are printed, and a summary table closes the run. A row the host refuses, a row that
//! breaks the contract, or a run of zero rows is a failure. The output is deterministic: no clock is read, and the
//! pictures come from seeded generators. The text is written by hand (no serde).
//!
//! Run: `cargo run --release -p opencdr-host --features testkit --example measure_png [-- --check]`

use std::process::ExitCode;

use opencdr_host::testkit::ladder::{Measurement, channels_name, measure, png_host, png_ladder};
use opencdr_policy::resource::{
    BasisRow, Breach, Calibration, PngShape, Quantity, RATIO_SCALE, Reference, TOLERANCE, breach,
    png_basis, png_value, upper_bound,
};

/// The quantities a row's basis reports, with the names the output uses.
const BASIS: [(&str, Quantity); 8] = [
    ("decoder_memory", Quantity::DecoderMemory),
    ("encoder_memory", Quantity::EncoderMemory),
    ("verifier_memory", Quantity::VerifierMemory),
    ("host_buffer", Quantity::HostBuffer),
    ("ir_bytes", Quantity::IrBytes),
    ("verifier_fuel", Quantity::FuelVerify),
    ("decoder_fuel", Quantity::FuelDecode),
    ("encoder_fuel", Quantity::FuelEncode),
];

/// The quantities the check holds to their measurements, in the order of the summary table.
const CHECKED: [(&str, Quantity); 7] = [
    ("decoder_memory", Quantity::DecoderMemory),
    ("encoder_memory", Quantity::EncoderMemory),
    ("verifier_memory", Quantity::VerifierMemory),
    ("ir_bytes", Quantity::IrBytes),
    ("decoder_fuel", Quantity::FuelDecode),
    ("verifier_fuel", Quantity::FuelVerify),
    ("encoder_fuel", Quantity::FuelEncode),
];

/// The minimum and maximum model-to-measured ratio of one quantity over the rows of a run.
#[derive(Debug, Clone, Copy)]
struct Stats {
    /// Rows measured.
    rows: usize,
    /// Rows where the contract bounds the model from above.
    bounded: usize,
    /// The smallest ratio over every row.
    min_ratio: f64,
    /// The largest ratio over the bounded rows.
    max_ratio: f64,
}

impl Stats {
    const EMPTY: Self = Self {
        rows: 0,
        bounded: 0,
        min_ratio: f64::INFINITY,
        max_ratio: f64::NEG_INFINITY,
    };

    fn record(&mut self, measured: u64, model: u64, bounded: bool) {
        self.rows = self.rows.saturating_add(1);
        if measured == 0 {
            return;
        }
        let ratio = model as f64 / measured as f64;
        self.min_ratio = self.min_ratio.min(ratio);
        if bounded {
            self.bounded = self.bounded.saturating_add(1);
            self.max_ratio = self.max_ratio.max(ratio);
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let check = match args.as_slice() {
        [] => false,
        [flag] if flag == "--check" => true,
        _ => {
            eprintln!("usage: measure_png [--check]");
            return ExitCode::from(2);
        }
    };
    let host = match png_host() {
        Ok(host) => host,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let ladder = png_ladder();
    println!("{}", meta_line(ladder.len()));
    let calibration = Calibration::png();
    let mut stats = [Stats::EMPTY; CHECKED.len()];
    let (mut measured_rows, mut refused, mut violations) = (0_usize, 0_usize, 0_usize);
    for case in &ladder {
        match measure(&host, case) {
            Ok(measurement) => {
                measured_rows = measured_rows.saturating_add(1);
                if check {
                    match check_row(&mut stats, &measurement, &calibration) {
                        Ok(found) => violations = violations.saturating_add(found),
                        Err(error) => {
                            refused = refused.saturating_add(1);
                            println!(
                                "{{\"case\":\"{}\",\"rejected\":\"{}\"}}",
                                case.name,
                                escape(&error)
                            );
                        }
                    }
                } else {
                    match json_line(&measurement) {
                        Ok(line) => println!("{line}"),
                        Err(error) => {
                            refused = refused.saturating_add(1);
                            println!(
                                "{{\"case\":\"{}\",\"rejected\":\"{}\"}}",
                                case.name,
                                escape(&error)
                            );
                        }
                    }
                }
            }
            Err(error) => {
                refused = refused.saturating_add(1);
                println!(
                    "{{\"case\":\"{}\",\"rejected\":\"{}\"}}",
                    case.name,
                    escape(&error)
                );
            }
        }
    }
    if check {
        print_summary(&stats);
        println!("rows {measured_rows}, refused {refused}, violations {violations}");
    }
    if refused == 0 && violations == 0 && measured_rows > 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The first line: the contract the fit and the check read, and the number of ladder rows.
fn meta_line(rows: usize) -> String {
    format!(
        "{{\"tolerance\":{{\"ratio_permille\":{},\"memory_slack_bytes\":{},\"fit_target_permille\":{}}},\"constant_scale\":{RATIO_SCALE},\"ladder\":{{\"rows\":{rows}}}}}",
        TOLERANCE.ratio_permille, TOLERANCE.memory_slack_bytes, TOLERANCE.fit_target_permille
    )
}

/// Evaluates one measured row against the committed constants: records its ratios and prints each breach. Returns the
/// number of breaches.
///
/// # Errors
///
/// A message when the model cannot evaluate the row's features (a fault of the model, never of the input).
fn check_row(
    stats: &mut [Stats; CHECKED.len()],
    m: &Measurement,
    calibration: &Calibration,
) -> Result<usize, String> {
    let shape = shape_of(m);
    let reference = Reference {
        decode: m.case.ref_decode(),
        encode: m.case.ref_encode(),
    };
    let measured = measured_of(m);
    let mut found = 0_usize;
    for (index, ((name, quantity), value)) in CHECKED.iter().zip(measured).enumerate() {
        let model = png_value(&shape, *quantity, calibration)
            .map_err(|error| format!("{}: {name}: {error}", m.case.name))?;
        let verdict = breach(*quantity, value, model, reference);
        if let Some(stat) = stats.get_mut(index) {
            stat.record(value, model, upper_bound(*quantity, reference).is_some());
        }
        if let Some(kind) = verdict {
            found = found.saturating_add(1);
            println!(
                "violation: {} {name} measured {value} model {model} ({})",
                m.case.name,
                breach_name(kind)
            );
        }
    }
    Ok(found)
}

fn breach_name(kind: Breach) -> &'static str {
    match kind {
        Breach::Unsound => "unsound: the model is below the measurement",
        Breach::Loose => "loose: the model is above its bound",
        Breach::Mismatch => "mismatch: IR bytes must equal the model, which has no constant",
    }
}

/// The measured value of each checked quantity, in the order of `CHECKED`.
fn measured_of(m: &Measurement) -> [u64; CHECKED.len()] {
    [
        m.decoder.memory_bytes,
        m.encoder.memory_bytes,
        m.verifier.memory_bytes,
        m.ir_bytes,
        m.decoder.fuel,
        m.verifier.fuel,
        m.encoder.fuel,
    ]
}

/// The summary table of a check run: each quantity's rows, the bounded ones, and its smallest and largest ratio.
fn print_summary(stats: &[Stats; CHECKED.len()]) {
    println!(
        "{:<18}{:>6}{:>9}{:>11}{:>11}",
        "quantity", "rows", "bounded", "min ratio", "max ratio"
    );
    for ((name, _), stat) in CHECKED.iter().zip(stats) {
        println!(
            "{:<18}{:>6}{:>9}{:>11}{:>11}",
            name,
            stat.rows,
            stat.bounded,
            ratio_text(stat.min_ratio),
            ratio_text(stat.max_ratio)
        );
    }
}

fn ratio_text(ratio: f64) -> String {
    if ratio.is_finite() {
        format!("{ratio:.4}")
    } else {
        "-".to_owned()
    }
}

/// Text made safe for a JSON string: quotes and backslashes escaped, control characters dropped.
fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .flat_map(|c| match c {
            '"' => vec!['\\', '"'],
            '\\' => vec!['\\', '\\'],
            other => vec![other],
        })
        .collect()
}

/// One measurement as a single-line JSON object: the row's parameters and references, the input, the fitted output,
/// the stream's shape, the three VMs' peak memory and fuel, and the basis of the model for the row's features.
///
/// # Errors
///
/// A message when the model cannot evaluate the row's features (a fault of the model, never of the input).
fn json_line(m: &Measurement) -> Result<String, String> {
    let case = &m.case;
    let name = &case.name;
    let layout = case.layout.name();
    let content = case.content.name();
    let writer = case.writer_name();
    let channels = channels_name(case.out_channels);
    let depth = case.out_depth.bits();
    let (width, height) = (case.width, case.height);
    let (interlaced, compressed) = (case.interlaced, case.compressed);
    let (ref_decode, ref_encode) = (case.ref_decode(), case.ref_encode());
    let (fitted, fitted_width, fitted_height, pages) =
        (m.fitted, m.fitted_width, m.fitted_height, m.pages);
    let (input_bytes, output_c, out_layout) = (m.input_bytes, m.output_c, m.out_layout);
    let (output_bytes, ir_bytes, band_rows, frames) =
        (m.output_bytes, m.ir_bytes, m.band_rows, m.frames);
    let (dec, ver, enc) = (m.decoder, m.verifier, m.encoder);
    let basis = basis_json(&png_basis(&shape_of(m)).map_err(|error| format!("{name}: {error}"))?)?;
    Ok(format!(
        "{{\"case\":\"{name}\",\"width\":{width},\"height\":{height},\"layout\":\"{layout}\",\"interlaced\":{interlaced},\"compressed\":{compressed},\"content\":\"{content}\",\"writer\":\"{writer}\",\"ref_decode\":{ref_decode},\"ref_encode\":{ref_encode},\"out_channels\":\"{channels}\",\"out_depth\":{depth},\"out_layout\":\"{out_layout}\",\"input_bytes\":{input_bytes},\"fitted\":{fitted},\"fitted_width\":{fitted_width},\"fitted_height\":{fitted_height},\"pages\":{pages},\"output_c\":{output_c},\"output_bytes\":{output_bytes},\"ir_bytes\":{ir_bytes},\"band_rows\":{band_rows},\"frames\":{frames},\"decoder_memory\":{},\"decoder_fuel\":{},\"verifier_memory\":{},\"verifier_fuel\":{},\"encoder_memory\":{},\"encoder_fuel\":{},{basis}}}",
        dec.memory_bytes, dec.fuel, ver.memory_bytes, ver.fuel, enc.memory_bytes, enc.fuel,
    ))
}

/// The model's shape of a measured row: its input and fitted sizes, its layouts, its interlacing and its file's length.
fn shape_of(m: &Measurement) -> PngShape {
    PngShape {
        in_width: m.case.width,
        in_height: m.case.height,
        width: m.fitted_width,
        height: m.fitted_height,
        in_layout: m.case.layout.ir_layout(),
        out_layout: m.out,
        interlaced: m.case.interlaced,
        file_bytes: m.input_bytes,
    }
}

/// The basis rows as one JSON member: per quantity, its `fixed` value and the non-zero `cols` by constant or cell.
///
/// # Errors
///
/// A message when a quantity has no basis row.
fn basis_json(rows: &[BasisRow]) -> Result<String, String> {
    let mut parts = Vec::with_capacity(BASIS.len());
    for (name, quantity) in BASIS {
        let row = rows
            .iter()
            .find(|row| row.quantity == quantity)
            .ok_or_else(|| format!("no basis row for {name}"))?;
        let columns: Vec<String> = row
            .columns
            .iter()
            .map(|(id, value)| format!("\"{id}\":{value}"))
            .collect();
        parts.push(format!(
            "\"{name}\":{{\"fixed\":{},\"cols\":{{{}}}}}",
            row.fixed,
            columns.join(",")
        ));
    }
    Ok(format!("\"basis\":{{{}}}", parts.join(",")))
}
