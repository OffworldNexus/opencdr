//! IMG-1 on the real TIFF encoder module (ADR-0002 decision 7, trust gate TC8 and GO-1). The module is built for wasm32 and
//! pinned by its bytes. Three claims are checked on it: the host loads it under the pin its crate declares and refuses the
//! same pin on other bytes; every document it writes, through the host's encoder run (`Host::encode_ir`: the real imports,
//! limiter and classification), is the native writer's output byte for byte and reads back, with tifffile and the
//! independent reader, to the IR's samples; and a non-TIFF encoder's status `2` is `internal-error`, not an output cap.
//!
//! The encoder run skips the policy gate. The host releases no TIFF output (`Format::enabled`), so `Host::disarm` cannot run
//! one yet; `Host::encode_ir` runs the same module without the gate.

mod common;

use common::tiff::{identity_documents, native_encode, tiff_host};
use common::{
    TestResult, builder, decoder_writing, encoder_limits, encoder_module, frames_of,
    identify_bytes, import_fuel, png_head, verifier_bytes,
};
use opencdr_host::{
    ABI_VERSION, EncoderInfo, Host, HostConfig, ModulePin, ModulePins, ModuleSource, Role,
};
use opencdr_ir::{AnimFrame, EncoderOptions, Layout};
use opencdr_policy::{Code, Format, Kind};
use opencdr_testkit::{Guest, guest_bytes, ir_gen, tiff, tiff_oracle};

/// The identity a module is pinned under: the TIFF encoder's own, or a fixture's.
fn identity(module: &ModuleSource) -> EncoderInfo {
    match module {
        ModuleSource::Encoder(..) => EncoderInfo {
            name: opencdr_guest_tiff::ENCODER_PIN.0.to_owned(),
            version: opencdr_guest_tiff::ENCODER_PIN.1.to_owned(),
        },
        _ => EncoderInfo {
            name: "test-module".to_owned(),
            version: "0.0.0".to_owned(),
        },
    }
}

/// The pin of the TIFF encoder built from `bytes`, under the identity its crate declares.
fn tiff_pin(bytes: &[u8]) -> ModulePin {
    let module = ModuleSource::Encoder(Format::Tiff, bytes.to_vec());
    ModulePin::for_module(&module, ABI_VERSION, identity(&module))
}

#[test]
fn img_1_the_tiff_encoder_loads_under_the_pin_its_crate_declares() -> TestResult {
    let encoder = guest_bytes(Guest::TiffEncoder)?;
    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Encoder(Format::Tiff, encoder.clone()),
    ];
    let pins = modules
        .iter()
        .map(|module| ModulePin::for_module(module, ABI_VERSION, identity(module)))
        .collect();
    let host = Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|err| err.to_string())?;
    if host.encoder_formats() != [Format::Tiff] {
        return Err(format!(
            "the host loaded encoders {:?}, not the TIFF encoder",
            host.encoder_formats()
        ));
    }
    let loaded = host
        .load_report()
        .iter()
        .any(|report| report.role == Role::Encoder && report.format == Some(Format::Tiff));
    if loaded {
        Ok(())
    } else {
        Err("the load report does not name the TIFF encoder".into())
    }
}

#[test]
fn img_1_the_tiff_encoder_pin_refuses_other_bytes() -> TestResult {
    // The hostile path of the load check: the TIFF pin on the PNG encoder's bytes. Every mandatory module is pinned
    // correctly, so the encoder's hash is the only thing that differs.
    let tiff_bytes = guest_bytes(Guest::TiffEncoder)?;
    let png = guest_bytes(Guest::PngEncoder)?;
    let identify = ModuleSource::Identify(identify_bytes()?);
    let verifier = ModuleSource::Verifier(verifier_bytes()?);
    let pins = vec![
        ModulePin::for_module(&identify, ABI_VERSION, identity(&identify)),
        ModulePin::for_module(&verifier, ABI_VERSION, identity(&verifier)),
        tiff_pin(&tiff_bytes),
    ];
    let refused = Host::new(HostConfig {
        modules: vec![identify, verifier, ModuleSource::Encoder(Format::Tiff, png)],
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    });
    if refused.is_ok() {
        return Err("a module whose bytes differ from its pin was loaded".into());
    }
    Ok(())
}

#[test]
fn img_1_the_tiff_module_writes_the_native_writers_bytes_and_tifffile_reads_them() -> TestResult {
    let host = tiff_host()?;
    // The chained document's output is about 1 MiB; the multi-strip pages hold about 1.6 MiB raw.
    let limits = encoder_limits(64 << 20, 256 << 20);
    let mut cases = Vec::new();
    for (index, document) in identity_documents()?.iter().enumerate() {
        let stream = ir_gen::stream(document)?;
        let native = native_encode(&stream)?;
        let encoded = host
            .encode_ir(
                Format::Tiff,
                EncoderOptions::new(false, false),
                &stream,
                &limits,
            )
            .map_err(|rejected| {
                format!("document {index}: the encoder run was refused: {rejected:?}")
            })?;
        if encoded.bytes != native {
            return Err(format!(
                "document {index}: the module wrote {} bytes, the native writer {}, and they differ",
                encoded.bytes.len(),
                native.len()
            ));
        }
        tiff::assert_reads_back(&encoded.bytes, document)?;
        cases.push(tiff::oracle_case(encoded.bytes, document));
    }
    if cases.len() < 16 {
        return Err(format!("only {} documents were checked", cases.len()));
    }
    tiff_oracle::check("img_1_tiff_module", &cases)
}

#[test]
fn img_1_status_2_from_a_non_tiff_encoder_is_internal_error_not_an_output_cap() -> TestResult {
    // A PNG encoder that returns status 2, the TIFF writer's cap status. Only TIFF maps status 2 to
    // `output-bytes-exceeded`, so the PNG output must refuse it as an internal error.
    let stream = ir_gen::stream(&ir_gen::single(
        Layout::Gray8,
        2,
        2,
        vec![AnimFrame {
            delay_ms: 0,
            samples: vec![10, 20, 30, 40],
        }],
        0,
    ))?;
    let frames = frames_of(&stream)?;
    let host = common::host(
        &[(Format::Png, decoder_writing(&frames, 0))],
        &[(Format::Png, encoder_module("(i32.const 2)"))],
    )?;
    let policy = builder(Kind::Image).build().map_err(|e| format!("{e:?}"))?;
    match host.disarm(&png_head(), &policy) {
        Err(rejected) if rejected.code() == Code::InternalError => Ok(()),
        Err(rejected) => Err(format!("status 2 was refused as {:?}", rejected.code())),
        Ok(_) => Err("status 2 from a PNG encoder produced an output".into()),
    }
}
