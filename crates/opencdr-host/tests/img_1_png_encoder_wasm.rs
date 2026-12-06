//! IMG-1 and IMG-8 on the real PNG encoder module (ADR-0002 decisions 6 and 7): the encoder guest, built for wasm32
//! and pinned by its bytes, runs through `Host::disarm` with the real identify and verifier modules and a WAT decoder
//! that emits a 2 x 2 grey page. The output is a PNG that the independent reader decodes to the same pixels, and
//! `Disarmed.encoder` names the pin the encoder crate declares.

mod common;

use common::{
    TestResult, decoder_writing, frames_of, identify_bytes, import_fuel, png_head, verifier_bytes,
    wat,
};
use opencdr_host::{EncoderInfo, Host, HostConfig, ModulePin, ModulePins, ModuleSource};
use opencdr_ir::{AnimFrame, ColorSpace, Document, Layout, Page};
use opencdr_policy::{Format, Kind};

/// The pin of every module this test does not build from the encoder crate: a fixture identity.
fn fixture_identity() -> EncoderInfo {
    EncoderInfo {
        name: "test-module".to_owned(),
        version: "0.0.0".to_owned(),
    }
}

/// The identity a module is pinned under: the encoder's own (`opencdr_guest_png::PIN`), or the fixture's.
fn identity(module: &ModuleSource) -> EncoderInfo {
    match module {
        ModuleSource::Encoder(..) => EncoderInfo {
            name: opencdr_guest_png::PIN.0.to_owned(),
            version: opencdr_guest_png::PIN.1.to_owned(),
        },
        _ => fixture_identity(),
    }
}

#[test]
fn img_1_the_real_png_encoder_module_runs_through_the_host() -> TestResult {
    // The encoder module, built for wasm32 into the shared out-of-tree target (the nested build's rules).
    let encoder = opencdr_testkit::guest_wasm_bytes(
        "opencdr-guest-png",
        opencdr_testkit::PNG_ENCODER_FLAGS,
        &opencdr_testkit::default_wasm_target_dir(),
    )?;

    // A 2 x 2 grey page, as the IR the decoder replays.
    let document = Document {
        metadata: Vec::new(),
        pages: vec![Page {
            width: 2,
            height: 2,
            layout: Layout::Gray8,
            color_space: ColorSpace::Srgb,
            loop_count: 0,
            frames: vec![AnimFrame {
                delay_ms: 0,
                samples: vec![10, 20, 30, 40],
            }],
        }],
    };
    let stream = opencdr_ir::serialise(&document).map_err(|e| format!("{e:?}"))?;
    let frames = frames_of(&stream)?;

    let modules = vec![
        ModuleSource::Identify(identify_bytes()?),
        ModuleSource::Verifier(verifier_bytes()?),
        ModuleSource::Decoder(Format::Png, wat(&decoder_writing(&frames, 0))?),
        ModuleSource::Encoder(Format::Png, encoder),
    ];
    let pins = modules
        .iter()
        .map(|module| ModulePin::for_module(module, 1, identity(module)))
        .collect();
    let host = Host::new(HostConfig {
        modules,
        pins: ModulePins::new(pins),
        import_fuel: import_fuel(),
    })
    .map_err(|e| e.to_string())?;

    let policy = common::builder(Kind::Image)
        .build()
        .map_err(|e| format!("{e:?}"))?;
    let disarmed = host
        .disarm(&png_head(), &policy)
        .map_err(|rejected| format!("the run was rejected: {rejected:?}"))?;

    if disarmed.encoder.name != opencdr_guest_png::PIN.0 {
        return Err(format!("the encoder is named {:?}", disarmed.encoder.name));
    }
    let decoded = opencdr_testkit::oracle::decode(&disarmed.bytes)?;
    let pixels = decoded.frames.first().ok_or("no frame")?.pixels.clone();
    if pixels != [10, 20, 30, 40] {
        return Err(format!("the decoded pixels are {pixels:?}"));
    }
    Ok(())
}
