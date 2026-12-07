//! The PNG size-ladder measurement (ADR-0003 decision 10; issue #33). Runs every row of `png_ladder()` through the real
//! PNG host and prints one JSON object per line, with every field of the measurement and the model's basis for the row's
//! features (`opencdr_policy::resource::png_basis`), so a fit reads the columns and never re-implements a formula. A row
//! the host refuses prints one line naming it and the refusal, and the run goes on; the exit status is then a failure.
//! The output is deterministic: no clock is read, and the pictures come from seeded generators. The text is written by
//! hand (no serde).
//!
//! Run: `cargo run --release -p opencdr-host --features testkit --example measure_png`

use std::process::ExitCode;

use opencdr_host::testkit::ladder::{Measurement, channels_name, measure, png_host, png_ladder};
use opencdr_policy::resource::{BasisRow, PngShape, Quantity, png_basis};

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

fn main() -> ExitCode {
    let host = match png_host() {
        Ok(host) => host,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let mut refused = 0_usize;
    for case in png_ladder() {
        match measure(&host, &case).and_then(|measurement| json_line(&measurement)) {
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
    if refused == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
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
