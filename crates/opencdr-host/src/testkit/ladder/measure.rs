//! Disarming one ladder row and reading its measurement from the run, and the real PNG host the ladder runs on. The
//! figures are the host's own diagnostics (`Host::last_run`), the output's IHDR and the verified stream's length;
//! nothing is decoded or timed here.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "the stream's sizes are products of small counts the row names"
)]

use opencdr_guest_png::{DECODER_PIN, ENCODER_PIN};
use opencdr_ir::{BAND_BYTES, Layout};
use opencdr_policy::Format;
use opencdr_testkit::{Guest, pngs};

use super::Case;
use crate::config::{
    ABI_VERSION, EncoderInfo, HostConfig, ModulePin, ModulePins, ModuleSource, Role,
};
use crate::host::{Host, VmUsage};
use crate::testkit::{identify_bytes, import_fuel, verifier_bytes};

/// What one row measured: its input, its fitted output, the stream's shape, and the usage of its three VMs, all read
/// from the real run.
#[derive(Debug, Clone)]
pub struct Measurement {
    /// The row measured.
    pub case: Case,
    /// The PNG file's length in bytes.
    pub input_bytes: u64,
    /// Whether the decoder fitted the page to its box.
    pub fitted: bool,
    /// The first page's fitted width.
    pub fitted_width: u32,
    /// The first page's fitted height.
    pub fitted_height: u32,
    /// The pages the output holds (always one in the ladder).
    pub pages: usize,
    /// The output's bytes per pixel `C`: channels times bytes per sample, from the output's IHDR.
    pub output_c: u8,
    /// The output's IR layout name: the channels and depth the encoder wrote (`rgba8`, `gray-alpha16`).
    pub out_layout: &'static str,
    /// The output's IR layout, the same as `out_layout` by value.
    pub out: Layout,
    /// The output file's length in bytes.
    pub output_bytes: u64,
    /// The verified IR stream's length in bytes.
    pub ir_bytes: u64,
    /// The band height of the IR stream: `max(1, floor(BAND_BYTES / (W × C)))` at the fitted width.
    pub band_rows: u64,
    /// The IR frame count: `Begin`, `ImageHeader`, `FrameStart`, one `Rows` per band, and `End` (`4 + Rows`).
    pub frames: u64,
    /// The decoder VM's usage.
    pub decoder: VmUsage,
    /// The verifier VM's usage.
    pub verifier: VmUsage,
    /// The encoder VM's usage.
    pub encoder: VmUsage,
}

/// Disarms one row through `host` and reads its measurement from the run.
///
/// # Errors
///
/// A message naming the row and the refusal's stable code when the host refuses the row, when the output is not a PNG
/// the measurement can read, or when the verified stream's length is not the one its frame count gives.
pub fn measure(host: &Host, case: &Case) -> Result<Measurement, String> {
    let png = case.png()?;
    let policy = case.policy()?;
    let disarmed = host
        .disarm(&png, &policy)
        .map_err(|rejected| format!("{}: rejected with {}", case.name, rejected.code().as_str()))?;
    if disarmed.pages.len() != 1 {
        return Err(format!(
            "{}: the output has {} pages, and the ladder's rows are single pages",
            case.name,
            disarmed.pages.len()
        ));
    }
    let first = disarmed
        .pages
        .first()
        .copied()
        .ok_or_else(|| format!("{}: the output has no page", case.name))?;
    let (colour, depth) =
        output_layout(&disarmed.bytes).map_err(|error| format!("{}: {error}", case.name))?;
    let channels = output_c(colour, depth).map_err(|error| format!("{}: {error}", case.name))?;
    let run = host.last_run();
    let (band_rows, frames) = stream_shape(
        u64::from(first.width),
        u64::from(first.height),
        u64::from(channels),
        run.verified_end,
    )
    .map_err(|error| format!("{}: {error}", case.name))?;
    Ok(Measurement {
        case: case.clone(),
        input_bytes: u64::try_from(png.len()).unwrap_or(u64::MAX),
        fitted: disarmed.fitted,
        fitted_width: first.width,
        fitted_height: first.height,
        pages: disarmed.pages.len(),
        output_c: channels,
        out_layout: layout_name(colour, depth)
            .map_err(|error| format!("{}: {error}", case.name))?,
        out: ir_layout(colour, depth).map_err(|error| format!("{}: {error}", case.name))?,
        output_bytes: u64::try_from(disarmed.bytes.len()).unwrap_or(u64::MAX),
        ir_bytes: run.verified_end,
        band_rows,
        frames,
        decoder: run.decoder,
        verifier: run.verifier,
        encoder: run.encoder,
    })
}

/// The IR stream of a one-page still under ADR-0003 decision 3, from its band height and the sizes: `Begin` (16),
/// `ImageHeader` (36), `FrameStart` (12) and `End` (8) bytes, then one `Rows` frame per band of `BAND_BYTES / (W × C)`
/// rows (at least one) with an 8-byte header, then the samples. Returns the band height and the frame count. The host
/// keeps no copy of the stream, so the frame count is checked against the run's verified length: a length the count does
/// not give is an error.
fn stream_shape(
    width: u64,
    height: u64,
    channels: u64,
    verified: u64,
) -> Result<(u64, u64), String> {
    let band_rows = (BAND_BYTES / (width * channels)).max(1);
    let rows = height.div_ceil(band_rows);
    let expected = 72 + 8 * rows + channels * width * height;
    if expected != verified {
        return Err(format!(
            "the verified stream is {verified} bytes, but {rows} Rows frames give {expected}"
        ));
    }
    Ok((band_rows, rows + 4))
}

/// The colour type and bit depth of a PNG's first chunk, `IHDR`, read without decoding the picture.
fn output_layout(bytes: &[u8]) -> Result<(u8, u8), String> {
    if !bytes.starts_with(&pngs::SIGNATURE) {
        return Err("the output is not a PNG".to_owned());
    }
    match (bytes.get(24), bytes.get(25)) {
        (Some(&depth), Some(&colour)) => Ok((colour, depth)),
        _ => Err("the output has no IHDR".to_owned()),
    }
}

/// Bytes per pixel of a PNG colour type and bit depth.
fn output_c(colour: u8, depth: u8) -> Result<u8, String> {
    let channels: u8 = match colour {
        0 => 1,
        4 => 2,
        2 => 3,
        6 => 4,
        _ => {
            return Err(format!(
                "the output colour type {colour} is not one OpenCDR writes"
            ));
        }
    };
    let samples: u8 = match depth {
        8 => 1,
        16 => 2,
        _ => {
            return Err(format!(
                "the output depth {depth} is not one OpenCDR writes"
            ));
        }
    };
    Ok(channels * samples)
}

/// The IR layout of a PNG colour type and depth: the encoder writes the verified layout as the PNG's.
fn ir_layout(colour: u8, depth: u8) -> Result<Layout, String> {
    Ok(match (colour, depth) {
        (0, 8) => Layout::Gray8,
        (4, 8) => Layout::GrayAlpha8,
        (2, 8) => Layout::Rgb8,
        (6, 8) => Layout::Rgba8,
        (0, 16) => Layout::Gray16,
        (4, 16) => Layout::GrayAlpha16,
        (2, 16) => Layout::Rgb16,
        (6, 16) => Layout::Rgba16,
        _ => {
            return Err(format!(
                "the output layout ({colour}, {depth}) is not one OpenCDR writes"
            ));
        }
    })
}

/// The IR layout name of a PNG colour type and depth: the encoder writes the verified layout as the PNG's.
fn layout_name(colour: u8, depth: u8) -> Result<&'static str, String> {
    Ok(match (colour, depth) {
        (0, 8) => "gray8",
        (4, 8) => "gray-alpha8",
        (2, 8) => "rgb8",
        (6, 8) => "rgba8",
        (0, 16) => "gray16",
        (4, 16) => "gray-alpha16",
        (2, 16) => "rgb16",
        (6, 16) => "rgba16",
        _ => {
            return Err(format!(
                "the output layout ({colour}, {depth}) is not one OpenCDR writes"
            ));
        }
    })
}

/// The PNG host of the ladder: the real identify and verifier, the real PNG decoder and encoder, pinned under their own
/// names and versions. Each module is built from `dist/guests` and `dist/verifier` (`make rs-test` builds them).
///
/// # Errors
///
/// A message when an artefact is missing or the host refuses a module.
pub fn png_host() -> Result<Host, String> {
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(
            Format::Png,
            opencdr_testkit::guest_bytes(Guest::PngDecoder)?,
        ),
        ModuleSource::Encoder(
            Format::Png,
            opencdr_testkit::guest_bytes(Guest::PngEncoder)?,
        ),
    ];
    let pins = modules
        .iter()
        .map(|module| ModulePin::for_module(module, ABI_VERSION, pin_identity(module)))
        .collect();
    Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|error| error.to_string())
}

/// The identity a module is pinned under: the PNG modules' own, or a fixture name for the other two.
fn pin_identity(module: &ModuleSource) -> EncoderInfo {
    let (name, version) = match module.role() {
        Role::Decoder => DECODER_PIN,
        Role::Encoder => ENCODER_PIN,
        Role::Identify | Role::Verifier => ("test-module", "0.0.0"),
    };
    EncoderInfo {
        name: name.to_owned(),
        version: version.to_owned(),
    }
}
