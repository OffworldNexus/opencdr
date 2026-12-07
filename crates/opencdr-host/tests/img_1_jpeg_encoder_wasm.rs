//! IMG-1, IMG-6, WALL-4 and trust-gate C2 on the real JPEG encoder module (ADR-0002 decision 7, the `jpeg-encoder` row). The
//! module is built for wasm32 and pinned by its bytes. The claims checked on it: the host loads it under the pin its crate
//! declares and refuses the same pin on other bytes; every output, through the host's encoder run (`Host::encode_ir_at`: the
//! real imports, limiter and classification), is the native writer's output byte for byte at each quality, and decodes with
//! Pillow to the source; two runs write the same bytes; the artefact validates with the wasm32 feature set (no SIMD, no
//! atomics) and imports only the two ABI functions; and every hostile stream ends as the status the trust gate names, with
//! the allowed path beside it.
//!
//! The encoder run skips the policy gate: the host releases no JPEG output yet (`Format::enabled`), so `Host::disarm`
//! cannot run one.

mod common;

use common::jpeg::{display_p3, document, gradient, jpeg_host, native_jpeg, noise_document};
use common::{
    TestResult, encoder_limits, encoder_module, host, identify_bytes, import_fuel, verifier_bytes,
};
use opencdr_guest_jpeg::ENCODER_PIN;
use opencdr_host::{
    ABI_VERSION, EncoderInfo, Host, HostConfig, ModulePin, ModulePins, ModuleSource, Role,
};
use opencdr_ir::{EncoderOptions, Layout, MetaEntry, MetaField, MetaValue};
use opencdr_policy::{Code, Format, LimitValue};
use opencdr_testkit::{Guest, guest_bytes, ir_gen, jpeg, jpeg_oracle};

/// The identity the JPEG encoder is pinned under: its own name and version.
fn identity() -> EncoderInfo {
    EncoderInfo {
        name: ENCODER_PIN.0.to_owned(),
        version: ENCODER_PIN.1.to_owned(),
    }
}

/// A fixture's identity, for the modules a test does not pin by name.
fn fixture_identity() -> EncoderInfo {
    EncoderInfo {
        name: "test-module".to_owned(),
        version: "0.0.0".to_owned(),
    }
}

#[test]
fn img_1_the_jpeg_encoder_loads_under_the_pin_its_crate_declares() -> TestResult {
    let encoder = guest_bytes(Guest::JpegEncoder)?;
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Encoder(Format::Jpeg, encoder),
    ];
    let pins = modules
        .iter()
        .map(|module| {
            let info = match module {
                ModuleSource::Encoder(..) => identity(),
                _ => fixture_identity(),
            };
            ModulePin::for_module(module, ABI_VERSION, info)
        })
        .collect();
    let host = Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|err| err.to_string())?;
    if host.encoder_formats() != [Format::Jpeg] {
        return Err(format!(
            "the host loaded encoders {:?}, not the JPEG encoder",
            host.encoder_formats()
        ));
    }
    let loaded = host
        .load_report()
        .iter()
        .any(|report| report.role == Role::Encoder && report.format == Some(Format::Jpeg));
    if loaded {
        Ok(())
    } else {
        Err("the load report does not name the JPEG encoder".into())
    }
}

#[test]
fn img_1_the_jpeg_pin_refuses_other_bytes() -> TestResult {
    // The hostile path of the load check: the JPEG pin on the TIFF encoder's bytes.
    let other = guest_bytes(Guest::TiffEncoder)?;
    let identify = ModuleSource::Identify(identify_bytes()?);
    let verifier = ModuleSource::Verifier(verifier_bytes()?);
    let encoder = ModuleSource::Encoder(Format::Jpeg, guest_bytes(Guest::JpegEncoder)?);
    let pins = vec![
        ModulePin::for_module(&identify, ABI_VERSION, fixture_identity()),
        ModulePin::for_module(&verifier, ABI_VERSION, fixture_identity()),
        ModulePin::for_module(&encoder, ABI_VERSION, identity()),
    ];
    let refused = Host::new(HostConfig {
        modules: vec![
            identify,
            verifier,
            ModuleSource::Encoder(Format::Jpeg, other),
        ],
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    });
    if refused.is_ok() {
        return Err("a module whose bytes differ from its pin was loaded".into());
    }
    Ok(())
}

#[test]
fn img_1_the_jpeg_module_writes_the_native_writers_bytes_and_pillow_reads_them() -> TestResult {
    let host = jpeg_host()?;
    let limits = encoder_limits(64 << 20, 256 << 20);
    let options = EncoderOptions::new(false, false);
    let mut cases = Vec::new();
    for (layout, width, height) in [
        (Layout::Gray8, 17_u32, 9_u32),
        (Layout::Rgb8, 33, 17),
        (Layout::Rgb8, 16, 16),
        (Layout::Gray8, 1, 1),
        (Layout::Rgb8, 4096, 2),
    ] {
        for quality in [1_i32, 75, 100] {
            let samples = gradient(layout, width, height);
            let stream = ir_gen::stream(&document(layout, width, height, samples.clone()))?;
            let native = native_jpeg(&stream, quality, options)?;
            let encoded = host
                .encode_ir_at(Format::Jpeg, quality, options, &stream, &limits)
                .map_err(|rejected| {
                    format!("{layout:?} {width}x{height} q{quality}: refused: {rejected:?}")
                })?;
            if encoded.bytes != native {
                return Err(format!(
                    "{layout:?} {width}x{height} q{quality}: the module wrote {} bytes, the native writer {}, and they differ",
                    encoded.bytes.len(),
                    native.len()
                ));
            }
            jpeg::check_allow_list(&encoded.bytes)?;
            let channels = if layout == Layout::Gray8 { 1 } else { 3 };
            // Quality 1 is a deliberately coarse file: it is checked for size, mode and a decode, not for fidelity.
            let (psnr_floor, edge_limit) = if quality == 1 {
                (0.0, 255.0)
            } else {
                (24.0, 16.0)
            };
            cases.push(jpeg_oracle::Case {
                jpeg: encoded.bytes,
                raw: samples,
                width,
                height,
                channels,
                psnr_floor,
                edge_limit,
            });
        }
    }
    jpeg_oracle::check("img_1_jpeg_module", &cases)
}

#[test]
fn wall_4_the_jpeg_module_writes_the_same_bytes_on_two_runs() -> TestResult {
    let host = jpeg_host()?;
    let limits = encoder_limits(64 << 20, 256 << 20);
    let options = EncoderOptions::new(false, false);
    let stream = ir_gen::stream(&noise_document(Layout::Rgb8, 37, 21, 0xD1CE)?)?;
    let first = host
        .encode_ir_at(Format::Jpeg, 80, options, &stream, &limits)
        .map_err(|rejected| format!("the first run was refused: {rejected:?}"))?;
    let second = host
        .encode_ir_at(Format::Jpeg, 80, options, &stream, &limits)
        .map_err(|rejected| format!("the second run was refused: {rejected:?}"))?;
    if first.bytes == second.bytes {
        Ok(())
    } else {
        Err("two runs of the module wrote different bytes".into())
    }
}

#[test]
fn img_1_the_jpeg_artefact_imports_only_read_and_write_and_validates_without_simd_or_atomics()
-> TestResult {
    let bytes = guest_bytes(Guest::JpegEncoder)?;
    // The wasm32 default feature set: bulk memory and the MVP extensions, and no SIMD and no threads. A SIMD or atomic
    // instruction does not validate under it.
    let features = wasmparser::WasmFeatures::BULK_MEMORY
        | wasmparser::WasmFeatures::MUTABLE_GLOBAL
        | wasmparser::WasmFeatures::SIGN_EXTENSION
        | wasmparser::WasmFeatures::REFERENCE_TYPES
        | wasmparser::WasmFeatures::MULTI_VALUE
        | wasmparser::WasmFeatures::SATURATING_FLOAT_TO_INT;
    wasmparser::Validator::new_with_features(features)
        .validate_all(&bytes)
        .map_err(|error| {
            format!("the artefact does not validate without SIMD or atomics: {error}")
        })?;
    let mut imports = Vec::new();
    let mut features_text = Vec::new();
    for payload in wasmparser::Parser::new(0).parse_all(&bytes) {
        match payload.map_err(|error| error.to_string())? {
            wasmparser::Payload::ImportSection(reader) => {
                for group in reader {
                    match group.map_err(|error| error.to_string())? {
                        wasmparser::Imports::Single(_, import) => {
                            imports.push(format!("{}.{}", import.module, import.name));
                        }
                        wasmparser::Imports::Compact1 { module, items } => {
                            for item in items {
                                let item = item.map_err(|error| error.to_string())?;
                                imports.push(format!("{module}.{}", item.name));
                            }
                        }
                        wasmparser::Imports::Compact2 { module, names, .. } => {
                            for name in names {
                                let name = name.map_err(|error| error.to_string())?;
                                imports.push(format!("{module}.{name}"));
                            }
                        }
                    }
                }
            }
            wasmparser::Payload::CustomSection(section) if section.name() == "target_features" => {
                features_text.extend_from_slice(section.data());
            }
            _ => {}
        }
    }
    imports.sort();
    if imports != ["opencdr.read", "opencdr.write"] {
        return Err(format!(
            "the artefact imports {imports:?}, not read and write only"
        ));
    }
    for banned in [b"simd128".as_slice(), b"atomics".as_slice()] {
        if features_text
            .windows(banned.len())
            .any(|window| window == banned)
        {
            return Err(format!(
                "the target features name {}",
                String::from_utf8_lossy(banned)
            ));
        }
    }
    Ok(())
}

/// The code a refusal carries when the host runs `stream` at `quality` with `options`.
fn refusal_code(
    host: &Host,
    options: EncoderOptions,
    quality: i32,
    stream: &[u8],
) -> Result<Code, String> {
    let limits = encoder_limits(64 << 20, 256 << 20);
    match host.encode_ir_at(Format::Jpeg, quality, options, stream, &limits) {
        Err(rejected) => Ok(rejected.code()),
        Ok(_) => Err("the stream was written, not refused".into()),
    }
}

#[test]
fn img_6_hostile_streams_through_the_module_end_as_the_status_the_gate_names() -> TestResult {
    let host = jpeg_host()?;
    let options = EncoderOptions::new(false, false);
    let limits = encoder_limits(64 << 20, 256 << 20);

    // The allowed path first: the same host writes a valid stream.
    let good = ir_gen::stream(&document(
        Layout::Gray8,
        9,
        9,
        gradient(Layout::Gray8, 9, 9),
    ))?;
    host.encode_ir_at(Format::Jpeg, 75, options, &good, &limits)
        .map_err(|rejected| format!("the allowed path was refused: {rejected:?}"))?;

    // Quality outside 1..=100 is internal: the policy's quality never is.
    for quality in [0_i32, 101] {
        let code = refusal_code(&host, options, quality, &good)?;
        if code != Code::InternalError {
            return Err(format!(
                "quality {quality}: {code:?}, expected internal-error"
            ));
        }
    }
    // An alpha layout and a 16-bit layout are guard failures (C3).
    for layout in [Layout::Rgba8, Layout::Gray16] {
        let bytes = usize::try_from(layout.bytes_per_pixel() * 4 * 4).map_err(|e| e.to_string())?;
        let stream = ir_gen::stream(&document(layout, 4, 4, vec![9_u8; bytes]))?;
        let code = refusal_code(&host, options, 75, &stream)?;
        if code != Code::InternalError {
            return Err(format!("{layout:?}: {code:?}, expected internal-error"));
        }
    }
    // Display P3 is refused by name: its generated profile is not written yet.
    let p3 = ir_gen::stream(&display_p3(document(
        Layout::Rgb8,
        8,
        8,
        gradient(Layout::Rgb8, 8, 8),
    )))?;
    let code = refusal_code(&host, options, 75, &p3)?;
    if code != Code::OutputNotAvailable {
        return Err(format!(
            "Display P3: {code:?}, expected output-not-available"
        ));
    }
    // Metadata the stream carries is refused when the write bit asks for it, and dropped when it does not.
    let entry = MetaEntry::new(MetaField::CameraMake, MetaValue::Text("Acme".into()))
        .map_err(|error| format!("{error:?}"))?;
    let mut with_meta = document(Layout::Gray8, 8, 8, gradient(Layout::Gray8, 8, 8));
    with_meta.metadata = vec![entry];
    let meta_stream = ir_gen::stream(&with_meta)?;
    let code = refusal_code(&host, EncoderOptions::new(false, true), 75, &meta_stream)?;
    if code != Code::OutputNotAvailable {
        return Err(format!(
            "metadata written: {code:?}, expected output-not-available"
        ));
    }
    host.encode_ir_at(Format::Jpeg, 75, options, &meta_stream, &limits)
        .map_err(|rejected| format!("the metadata-dropped path was refused: {rejected:?}"))?;
    // A stream cut short ends as internal, never as a trap.
    let cut = good.get(..good.len().saturating_sub(12)).ok_or("no cut")?;
    let code = refusal_code(&host, options, 75, cut)?;
    if code != Code::InternalError {
        return Err(format!("a cut stream: {code:?}, expected internal-error"));
    }
    Ok(())
}

#[test]
fn img_6_the_output_cap_ends_the_module_as_output_bytes_exceeded_at_the_applied_limit() -> TestResult
{
    let host = jpeg_host()?;
    let options = EncoderOptions::new(false, false);
    let stream = ir_gen::stream(&noise_document(Layout::Rgb8, 200, 200, 7)?)?;
    host.encode_ir_at(
        Format::Jpeg,
        75,
        options,
        &stream,
        &encoder_limits(64 << 20, 256 << 20),
    )
    .map_err(|rejected| format!("the allowed path was refused: {rejected:?}"))?;
    match host.encode_ir_at(
        Format::Jpeg,
        75,
        options,
        &stream,
        &encoder_limits(1000, 256 << 20),
    ) {
        Err(rejected)
            if rejected.code() == Code::OutputBytesExceeded
                && rejected.key() == Some("max_output_bytes")
                && rejected.limit() == Some(LimitValue::Bytes(1000)) =>
        {
            Ok(())
        }
        other => Err(format!(
            "a JPEG past max_output_bytes 1000 was not output-bytes-exceeded at 1000: {other:?}"
        )),
    }
}

#[test]
fn img_6_a_status_2_from_a_jpeg_encoder_is_internal_error_not_an_output_cap() -> TestResult {
    // A JPEG encoder that returns status 2 (the TIFF writer's cap status). Only TIFF maps status 2 to
    // output-bytes-exceeded, so the JPEG output must refuse it as an internal error.
    let stream = ir_gen::stream(&document(Layout::Gray8, 2, 2, vec![10, 20, 30, 40]))?;
    let fixture = host(&[], &[(Format::Jpeg, encoder_module("(i32.const 2)"))])?;
    match fixture.encode_ir_at(
        Format::Jpeg,
        75,
        EncoderOptions::new(false, false),
        &stream,
        &encoder_limits(64 << 20, 256 << 20),
    ) {
        Err(rejected) if rejected.code() == Code::InternalError => Ok(()),
        Err(rejected) => Err(format!("status 2 was refused as {:?}", rejected.code())),
        Ok(_) => Err("status 2 from a JPEG encoder produced an output".into()),
    }
}
